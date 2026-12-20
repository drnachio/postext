use super::{
    Output,
    file::{Num, Ref, refs, string},
    path,
};
use crate::{
    Brush, Command, Error, Group, Inline, Letters, Owner, PlacedLine, Rect, Result, Transform, Winding,
    publication::book::external,
};
use std::fmt::Write;

#[derive(Default, Clone, Copy)]
struct Context<'a> {
    map: Transform,
    item: Option<usize>,
    tag: Option<usize>,
    line: Option<&'a PlacedLine>,
    nested: bool,
    widget: bool,
    marks: bool,
}
struct Link {
    node: Option<usize>,
    span: usize,
    item: usize,
    rect: Rect,
    target: String,
    text: String,
    row: usize,
}
struct Page<'a> {
    id: Ref,
    index: usize,
    height: f64,
    state: Context<'a>,
    stack: Vec<Context<'a>>,
    data: String,
    annots: Vec<Ref>,
    links: Vec<Link>,
    units: Vec<u16>,
    row: usize,
    // Use one marked content reference for adjacent runs belonging
    // to the same semantic node, including a hyperlink across words.
    open_tag: Option<Option<usize>>,
    negative: Option<Rect>,
}
impl Page<'_> {
    fn close_text(&mut self, tagged: bool) {
        if self.open_tag.take().is_some() {
            self.end(tagged)
        }
    }
    fn end(&mut self, tagged: bool) {
        if tagged {
            self.data.push_str("EMC\n")
        }
    }
}

impl<'a> Output<'a> {
    pub(super) fn page(&mut self, index: usize, parent: Ref, resources: Ref) -> Result<()> {
        let view = self.book.view;
        let sheet = view.page(index).ok_or(Error::InvalidPosition)?;
        let height = sheet.bounds.height;
        let width = sheet.bounds.width;
        let mut p = Page {
            id: self.pages[index],
            index,
            height,
            state: Context::default(),
            stack: vec![],
            data: String::new(),
            annots: vec![],
            links: vec![],
            units: vec![],
            row: 0,
            open_tag: None,
            negative: self.target.negative.then_some(sheet.bleed),
        };
        let scale = self.scale;
        if self.options.paper.a > 0 {
            self.tags.begin(&mut p.data, None, index, p.id)?;
            p.data.push_str("q\n");
            self.inks.set(&mut p.data, self.options.paper, false, true)?;
            writeln!(p.data, "0 0 {} {} re f Q", Num(width * scale), Num(height * scale))?;
            p.end(self.target.tagged);
        }
        writeln!(p.data, "q {} 0 0 {} 0 {} cm", Num(scale), Num(-scale), Num(height * scale))?;
        view.paint(index, None, |cmd| self.draw(&mut p, cmd))?;
        p.close_text(self.target.tagged);
        if !p.stack.is_empty() {
            return Err(Error::Export("unbalanced PDF paint stream".into()));
        }
        p.data.push_str("Q\n");
        // Draw the proof in physical points, bounded by the bleed. The
        // marks begin outside this box. A second multiplication of a
        // rounded DPI matrix can leave a one-pixel seam at the bottom.
        self.invert(&mut p)?;
        let body = self.file.stream("", p.data.as_bytes(), true)?;
        let bounds = format!("[0 0 {} {}]", Num(width * scale), Num(height * scale));
        let mut page =
            format!("<< /Type /Page /Parent {parent} /MediaBox {bounds} /Resources {resources} /Contents {body}");
        if self.target.negative || self.target.press == Some("PDF/X-4") {
            write!(
                page,
                " /Group << /Type /Group /S /Transparency /CS /{} /I false /K false >>",
                self.target.space.device()
            )?;
        }
        if self.target.press.is_some() || sheet.cut_lines.is_some() {
            write!(
                page,
                " /TrimBox {} /BleedBox {}",
                path::bounds(sheet.trim, scale, height),
                path::bounds(sheet.bleed, scale, height)
            )?
        }
        if self.target.tagged {
            write!(page, " /StructParents {index}")?;
            // PDF/UA-1 checks the annotation tab order even on a
            // combined PDF/A-1 target with a PDF 1.4 header.
            page.push_str(" /Tabs /S");
        }
        for link in p.links.into_iter().filter(|_| self.target.press.is_none()) {
            let area = path::bounds(link.rect, scale, height);
            let id = self.file.reserve();
            let key = self.tags.object(link.node, p.id, id);
            let description = string(link.text.trim());
            let mut annotation = format!(
                "<< /Type /Annot /Subtype /Link /P {} /Rect {area} /Border [0 0 0] /F 4 /Contents {description}{} {key}",
                p.id, link.target
            );
            if self.target.part == 1 {
                annotation.push_str(" /C [0 0 0]")
            }
            annotation.push_str(" >>");
            self.file.write(id, &annotation)?;
            p.annots.push(id);
        }
        if !p.annots.is_empty() {
            write!(page, " /Annots {}", refs(&p.annots))?
        }
        page.push_str(" >>");
        self.file.write(p.id, &page)
    }
    fn push(&mut self, p: &mut Page<'a>, g: Group<'a>) -> Result<()> {
        if g.blend != crate::paint::Blend::Normal || g.opacity != 1. {
            return Err(Error::Unsupported("PDF isolated group blending".into()));
        }
        p.stack.push(p.state);
        p.state.map = g.transform.then(p.state.map);
        p.data.push_str("q\n");
        path::transform(&mut p.data, g.transform)?;
        if let Some(r) = g.clip {
            path::rect(&mut p.data, r)?;
            p.data.push_str("W n\n");
        }
        match g.owner {
            Owner::Fragment(_, location) => {
                let f = self.book.view.fragment(location).ok_or(Error::InvalidPosition)?;
                p.state.item = self.book.locate(f, location);
                p.state.tag = p.state.item.and_then(|i| self.tags.item(i));
                if self.target.press.is_none()
                    && let Some(i) = p.state.item
                    && let Some(target) = self.book.contents_target(i)
                {
                    // One rectangle for this physical occurrence, including
                    // its marker, wrapped title, leader, folio and subtitle.
                    // A continuation reuses the logical Link.
                    let read = self.book.items[i].read;
                    let text = read.text.map_or("", |t| &*t.value).split_whitespace().collect::<Vec<_>>().join(" ");
                    p.links.push(Link {
                        node: p.state.tag,
                        span: usize::MAX,
                        item: i,
                        rect: p.state.map.bounds(f.bounds),
                        target: self.destination(target),
                        text,
                        row: p.row,
                    });
                }
            }
            Owner::Line(_, line) => {
                p.row += 1;
                p.state.line = Some(line);
                p.units.clear();
                p.units.extend(line.text().encode_utf16());
                if !p.state.nested {
                    p.state.tag = p.state.item.and_then(|i| self.tags.line(i, line.role))
                }
                if let Some(task) = line.line.task {
                    // Paint both paths as one selectable character in the Lbl.
                    self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                    // Some readers use the text fill and others inherit the
                    // stroking colour when replaying the stencil's paths.
                    self.inks.set(&mut p.data, line.line.base_color, false, false)?;
                    self.inks.paint(&mut p.data, line.line.base_color, true, false)?;
                    self.fonts.task(&mut p.data, task)?;
                    p.end(self.target.tagged);
                }
            }
            Owner::CellImage(row, column) => {
                p.state.tag = p.state.item.and_then(|i| self.tags.cell_image(i, row, column));
            }
            Owner::Decoration => {
                p.state.item = None;
                p.state.tag = None;
            }
            Owner::Chip(chip, run) => {
                p.state.nested = true;
                if let (Some(field), Some(_), Some(span)) = (chip.field.as_ref(), p.state.item, run.span)
                    && self.target.press.is_none()
                {
                    let node = self.tags.inline(p.state.tag, span as usize, "Form");
                    let area = p.state.map.bounds(chip.bounds());
                    let rect = path::bounds(area, self.scale, p.height);
                    let widget = self.field(field, chip, run, rect, node, p.id)?;
                    p.annots.push(widget);
                    p.state.widget = true;
                    p.state.tag = None;
                }
            }
            Owner::Registration => p.state.marks = true,
            Owner::Page(_) | Owner::Bleed | Owner::ImageCrop => (),
        }
        Ok(())
    }
    fn invert(&mut self, p: &mut Page<'a>) -> Result<()> {
        if let Some(area) = p.negative.take() {
            self.tags.begin(&mut p.data, None, p.index, p.id)?;
            p.data.push_str("q /Invert gs\n");
            self.inks.set(&mut p.data, crate::Color::WHITE, false, false)?;
            let s = self.scale;
            path::rect(
                &mut p.data,
                Rect::new(area.x * s, (p.height - area.bottom()) * s, area.width * s, area.height * s),
            )?;
            p.data.push_str("f Q\n");
            p.end(self.target.tagged);
        }
        Ok(())
    }
    fn draw(&mut self, p: &mut Page<'a>, cmd: Command<'a>) -> Result<()> {
        self.cancel.check()?;
        if p.data.len() > self.options.max_bytes.saturating_mul(64).max(64 << 10) {
            return Err(Error::Limit("PDF page stream"));
        }
        if !matches!(cmd, Command::Glyphs(_)) {
            p.close_text(self.target.tagged);
        }
        match cmd {
            Command::Push(g) => self.push(p, g)?,
            Command::Pop => {
                let prev = p.stack.pop().ok_or_else(|| Error::Export("unbalanced PDF group".into()))?;
                if p.state.nested
                    && !prev.nested
                    && let Some(l) = prev.line
                {
                    p.units.clear();
                    p.units.extend(l.text().encode_utf16());
                }
                p.state = prev;
                p.data.push_str("Q\n")
            }
            Command::Path(shape, brush) => {
                if p.state.line.is_some_and(|l| l.line.task.is_some()) {
                    // The Type 3 glyph already painted the same paths.
                    return Ok(());
                }
                self.tags.begin(&mut p.data, None, p.index, p.id)?;
                p.data.push_str("q\n");
                let op = match brush {
                    Brush::Fill(color, winding) => {
                        let large = matches!(shape,crate::Path::Rect(r) if r.width.min(r.height)>=self.inks.policy.rich_black_min);
                        self.inks.set(&mut p.data, color, false, large)?;
                        if winding == Winding::EvenOdd { "f*" } else { "f" }
                    }
                    Brush::Stroke(_, width) if p.state.marks => {
                        writeln!(p.data, "/Register CS 1 SCN {} w", Num(width.max(0.01 / self.scale)))?;
                        "S"
                    }
                    Brush::Stroke(color, width) | Brush::RoundStroke(color, width) => {
                        self.inks.set(&mut p.data, color, true, false)?;
                        if matches!(brush, Brush::RoundStroke(..)) {
                            p.data.push_str("1 J 1 j\n");
                        }
                        writeln!(p.data, "{} w", Num(width))?;
                        "S"
                    }
                };
                if let (crate::Path::Rect(r), Brush::Stroke(..)) = (shape, brush)
                    && !p.state.nested
                    && p.state
                        .item
                        .is_some_and(|i| matches!(self.book.items[i].read.first.role, crate::vdt::Role::Table))
                {
                    path::cell(&mut p.data, r)?
                } else {
                    path::path(&mut p.data, shape)?;
                }
                writeln!(p.data, "{op}\nQ")?;
                p.end(self.target.tagged);
            }
            Command::Glyphs(r) => self.letters(p, r)?,
            Command::Equation(ink) => {
                let tag = self.tags.equation(p.state.tag, &ink.equation.formula)?;
                self.tags.begin(&mut p.data, tag, p.index, p.id)?;
                p.data.push_str("q\n");
                path::transform(&mut p.data, ink.transform)?;
                let mut last = None;
                ink.visit(|color, part| -> Result<()> {
                    self.cancel.check()?;
                    if last != Some(color) {
                        self.inks.set(&mut p.data, color, false, false)?;
                        last = Some(color);
                    }
                    match part {
                        crate::paint::EquationPart::Contours(contours) => {
                            path::contours(&mut p.data, contours.iter().copied())?;
                            p.data.push_str("f\n");
                        }
                        crate::paint::EquationPart::Glyph(g) => {
                            let face = self.book.view.fonts().get(g.face).ok_or(crate::Error::InvalidPosition)?;
                            let font = self.fonts.select(&mut self.file, g.face, face)?;
                            let mut units = [0; 2];
                            let units = g.scalar.encode_utf16(&mut units);
                            let replacement = !font.matches_mapping(g.id, units);
                            let cid = font.cid(g.id, units);
                            let [a, _, _, _, x, y] = g.transform.0;
                            let size = a * f64::from(face.metrics().units_per_em);
                            if replacement {
                                writeln!(p.data, "/Span << /ActualText {} >> BDC", string(&g.scalar.to_string()))?
                            }
                            writeln!(
                                p.data,
                                "BT /F{} {} Tf 1 0 0 -1 {} {} Tm <{cid:04X}> Tj ET",
                                g.face.index(),
                                Num(size),
                                Num(x),
                                Num(y)
                            )?;
                            if replacement {
                                p.data.push_str("EMC\n")
                            }
                        }
                    }
                    if p.data.len() > self.options.max_bytes {
                        return Err(Error::Limit("publication bytes"));
                    }
                    Ok(())
                })?;
                p.data.push_str("Q\n");
                p.end(self.target.tagged);
            }
            Command::Image(image) => {
                self.tags.place(p.state.tag, p.id, p.state.map.bounds(image.destination()), self.scale, p.height);
                self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                self.image(&mut p.data, image)?;
                p.end(self.target.tagged);
            }
            Command::Vector(bounds, svg, _) => {
                self.tags.place(p.state.tag, p.id, p.state.map.bounds(bounds), self.scale, p.height);
                self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                self.vector(&mut p.data, bounds, svg)?;
                p.end(self.target.tagged);
            }
        }
        Ok(())
    }
    fn link(&self, i: usize, role: crate::vdt::LineRole, k: usize) -> Option<String> {
        let read = self.book.items[i].read;
        let span = read.line_text(role)?.spans.get(k)?;
        let url = |href: &str| {
            if href.starts_with('#') {
                self.book.target(href).map(|p| self.destination(p))
            } else {
                external(href).then(|| format!(" /A << /Type /Action /S /URI /URI {} >>", string(href)))
            }
        };
        match &span.role {
            Inline::Link(href) => url(href),
            Inline::Mark(_) => span.attrs.get("href").and_then(|href| url(href)),
            Inline::Reference(key) => self.book.target(key).map(|p| self.destination(p)),
            Inline::Footnote(key) => self.book.note(read.id.chapter, key).map(|p| self.destination(p)),
            _ => None,
        }
    }
    pub(super) fn destination(&self, item: usize) -> String {
        self.goto(item, false)
    }
    pub(super) fn goto(&self, item: usize, outline: bool) -> String {
        let r = self.book.items[item].read;
        let page = r.location.page;
        let h = self.book.view.page(page).unwrap().bounds.height;
        let rect = r.first.transform.bounds(r.first.bounds);
        let left = if outline { "null".into() } else { Num(rect.x * self.scale).to_string() };
        let dest = format!("/XYZ {left} {} null", Num((h - rect.y) * self.scale));
        if let Some(node) = self.tags.destination(item) {
            format!(" /A << /Type /Action /S /GoTo /D [{} {dest}] /SD [{node} {dest}] >>", self.pages[page])
        } else {
            format!(" /Dest [{} {dest}]", self.pages[page])
        }
    }
    fn letters(&mut self, p: &mut Page<'a>, r: Letters<'a>) -> Result<()> {
        if p.state.widget || r.glyphs.is_empty() {
            return Ok(());
        }
        let line = p.state.line.ok_or_else(|| Error::Export("glyphs outside a line".into()))?;
        let mut node = p.state.tag;
        if !p.state.nested
            && let (Some(i), Some(k)) = (p.state.item, r.run.hyperlink_span().or(r.run.span))
            && let Some(target) = self.link(i, line.role, k as usize)
        {
            let span = k as usize;
            node = self.tags.inline(node, span, "Link");
            let start = r.run.start;
            let rect = if line.line.writing.vertical() {
                Rect::new(r.origin.x, r.origin.y + start, line.line.height, r.run.advance)
            } else {
                Rect::new(r.origin.x + start, r.origin.y, r.run.advance, line.line.height)
            };
            let rect = p.state.map.bounds(rect);
            if let Some(last) = p.links.last_mut().filter(|l| l.row == p.row && l.item == i && l.span == span) {
                last.rect = last.rect.union(rect);
                last.text.push_str(r.text)
            } else {
                p.links.push(Link { node, span, item: i, rect, target, text: r.text.to_string(), row: p.row })
            }
        }
        if p.open_tag != Some(node) {
            p.close_text(self.target.tagged);
            self.tags.begin(&mut p.data, node, p.index, p.id)?;
            p.open_tag = Some(node);
        }
        self.paint_glyphs(&mut p.data, &p.units, r)?;
        Ok(())
    }
}

impl<'a> Output<'a> {
    /// Share the positioned text path between page content and the
    /// replaceable appearance of an editable form widget.
    pub(super) fn paint_glyphs(&mut self, data: &mut String, units: &[u16], r: Letters<'_>) -> Result<Ref> {
        let face = self.book.view.fonts().get(r.run.font).ok_or_else(|| Error::InvalidFont("PDF run face".into()))?;
        let font = self.fonts.select(&mut self.file, r.run.font, face)?;
        let text = |g: &crate::Glyph| {
            units
                .get(g.cluster as usize..g.cluster_end as usize)
                .ok_or_else(|| Error::Export("invalid glyph cluster in PDF".into()))
        };
        let mut replacement = r.run.rtl() || r.glyphs.windows(2).any(|g| g[0].cluster == g[1].cluster);
        let start = data.len();
        data.push_str("q\n");
        self.inks.set(data, r.run.color, false, false)?;
        writeln!(data, "BT /F{} {} Tf", r.run.font.index(), Num(r.run.size))?;
        let em = f64::from(r.face.metrics().units_per_em);
        // Keep the VDT positions authoritative. Relative PDF offsets can
        // encode horizontal spacing, including kerning and justification.
        // Leave raised marks and rotations on independent text matrices.
        let mut glyphs = r.glyphs;
        while let Some(first) = glyphs.first() {
            let [a, b, c, d, x, y] = r.placement(first).0;
            let [a, b, c, d] = [a, b, c, d].map(|v| Num(v * em / r.run.size));
            write!(data, "{a} {b} {c} {d} {} {} Tm ", Num(x), Num(y))?;
            let n = if r.run.rotation == 0 && a.0 > 0. {
                glyphs.iter().take_while(|g| g.origin.y == first.origin.y).count()
            } else {
                1
            };
            let (row, rest) = glyphs.split_at(n);
            glyphs = rest;
            data.push_str(if n > 1 { "[<" } else { "<" });
            for (i, glyph) in row.iter().enumerate() {
                let logical = text(glyph)?;
                replacement |= !font.matches_mapping(glyph.id, logical);
                let cid = font.cid(glyph.id, logical);
                write!(data, "{cid:04X}")?;
                if let Some(next) = row.get(i + 1) {
                    let actual = (next.origin.x - glyph.origin.x) * 1000. / (a.0 * r.run.size);
                    let adjustment = font.width(glyph.id) - actual;
                    if adjustment.abs() > 0.000000005 {
                        write!(data, "> {} <", Num(adjustment))?;
                    }
                }
            }
            data.push_str(if n > 1 { ">] TJ\n" } else { "> Tj\n" });
        }
        // The same GID may represent several source sequences (for
        // example a compatibility ligature and the letters it encodes).
        // Supply actual text only where the font's ToUnicode is ambiguous.
        if replacement {
            data.insert_str(start, &format!("/Span << /ActualText {} >> BDC\n", string(r.text)));
        }
        data.push_str("ET\nQ\n");
        if replacement {
            data.push_str("EMC\n")
        }
        Ok(font.id)
    }
}
