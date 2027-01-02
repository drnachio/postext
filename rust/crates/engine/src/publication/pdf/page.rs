mod layers;
mod letters;
mod opening;
mod tongues;
use super::{
    Output,
    file::{Num, Ref, refs, string},
    navigation::contents_target,
    path, shading,
};
use crate::{
    Brush, Command, Error, Group, Inline, Owner, PlacedLine, Rect, Result, Transform, Winding,
    publication::book::Destination,
};
use std::fmt::Write;

#[derive(Default, Clone, Copy)]
struct Context<'a> {
    map: Transform,
    // How much the groups around the ink let through.
    veil: f64,
    item: Option<usize>,
    // The rows of a cut table that are being painted.
    part: Option<&'a crate::vdt::Table>,
    tag: Option<usize>,
    line: Option<&'a PlacedLine>,
    lettering: Option<(&'a crate::comics::lettering::LetterPaint, usize)>,
    panel: Option<Rect>,
    // Words on a picture, and the rows painted before them.
    label: Option<(&'a crate::PictureLabel, usize)>,
    annotation: bool,
    vertical: bool,
    // One logical reading across the different baselines of a curved name.
    curved: bool,
    nested: bool,
    // A swatch, a note code or a video illustration shares one marked-content scope.
    grouped_ink: bool,
    widget: bool,
    marks: bool,
}
/// Where the spans of a painted line are.
enum Words<'a> {
    Label(&'a crate::PictureLabel),
    Line(crate::vdt::LineRole),
}
impl<'a> Context<'a> {
    fn words(&self, role: crate::vdt::LineRole) -> Words<'a> {
        self.label.map_or(Words::Line(role), |l| Words::Label(l.0))
    }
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
    halos: Option<crate::GlyphCache>,
    data: String,
    annots: Vec<Ref>,
    links: Vec<Link>,
    units: Vec<u16>,
    // Scratch scoped to one line. The reading can have many more
    // clusters than its base, and uses an unrelated local character map.
    label: Vec<u16>,
    ruby: Vec<(Option<usize>, Option<usize>)>,
    tongues: tongues::Tongues,
    row: usize,
    // Use one marked content reference for adjacent runs belonging
    // to the same semantic node, including a hyperlink across words.
    open_tag: Option<Option<usize>>,
    // Stream offset and reading, valid only within one marked sequence.
    title: Option<(usize, &'a str)>,
    negative: Option<Rect>,
}
impl Page<'_> {
    fn close_text(&mut self, tagged: bool) {
        self.title = None;
        if self.open_tag.take().is_some() {
            self.end(tagged)
        }
    }
    /// One area for the part of a link on a line, whatever its runs.
    fn area(&mut self, link: Link) {
        let same = |l: &&mut Link| l.row == link.row && l.item == link.item && l.span == link.span;
        if let Some(last) = self.links.last_mut().filter(same) {
            last.rect = last.rect.union(link.rect);
            last.text.push_str(&link.text)
        } else {
            self.links.push(link)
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
            halos: None,
            data: String::new(),
            annots: vec![],
            links: vec![],
            units: vec![],
            label: vec![],
            ruby: vec![],
            tongues: Default::default(),
            row: 0,
            open_tag: None,
            title: None,
            negative: self.target.negative.then_some(sheet.bleed),
        };
        let scale = self.scale;
        self.inks.sheet();
        if self.options.paper.a > 0 {
            self.tags.begin(&mut p.data, None, index, p.id)?;
            p.data.push_str("q\n");
            self.inks.set(&mut p.data, self.options.paper, false, true)?;
            writeln!(p.data, "0 0 {} {} re f Q", Num(width * scale), Num(height * scale))?;
            p.end(self.target.tagged);
        }
        // Emit physical points. Rounding both a pixel em and the page
        // matrix can push a size just below the renderer's next step.
        writeln!(p.data, "q 1 0 0 -1 0 {} cm", Num(height * scale))?;
        view.paint_for(crate::Medium::Pdf, index, None, |cmd| self.draw(&mut p, cmd))?;
        p.close_text(self.target.tagged);
        if !p.stack.is_empty() {
            return Err(Error::Export("unbalanced PDF paint stream".into()));
        }
        p.data.push_str("Q\n");
        if self.inks.is_cut() {
            self.layers(&mut p)?;
        }
        // Draw the proof in physical points, bounded by the bleed. The
        // marks begin outside this box. A second multiplication of a
        // rounded DPI matrix can leave a one-pixel seam at the bottom.
        self.invert(&mut p)?;
        self.dies.draw(&mut p.data, sheet, scale, self.target.tagged)?;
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
    /// Opacity, blend mode and mask of a group, for each of its marks. Two
    /// marks of one element seldom lie on each other, and a separate form
    /// would take its text out of the structure of the page.
    fn mixing(&mut self, p: &mut Page<'a>, g: &Group<'a>) -> Result<()> {
        let plain = g.opacity == 1. && g.blend == crate::paint::Blend::Normal && g.mask().is_none();
        if plain {
            return Ok(());
        }
        if self.target.classic() {
            return self.flattened();
        }
        let mut entries = String::new();
        if g.opacity != 1. {
            let a = Num(g.opacity * (1. - p.state.veil));
            write!(entries, "/ca {a} /CA {a}")?;
            p.state.veil = 1. - (1. - p.state.veil) * g.opacity;
            self.inks.opacity = 1. - p.state.veil;
        }
        if let Some(mode) = shading::mode(g.blend).filter(|m| *m != "Normal") {
            write!(entries, " /BM /{mode}")?;
        }
        if !entries.is_empty() {
            self.shadings.state(&mut p.data, entries)?;
        }
        if let Some(mask) = g.mask() {
            self.shadings.mask(&mut self.file, &mut p.data, mask, self.scale)?;
        }
        Ok(())
    }
    /// The target has no transparency: the element stays opaque.
    fn flattened(&mut self) -> Result<()> {
        if self.target.strict {
            return Err(Error::Export("transparency in an opaque PDF target".into()));
        }
        if !self.log.iter().any(|d| d.code == "pdfaTransparency") {
            self.log
                .push(crate::Diagnostic::warning("pdfaTransparency", "drew mixed elements without their transparency"));
        }
        Ok(())
    }
    fn shape(&mut self, p: &mut Page<'a>, shape: &crate::paint::Shape) -> Result<()> {
        use crate::paint::{Cap, Ink, Join};
        let contours = crate::Path::Contours(&shape.path);
        let even = shape.winding == Winding::EvenOdd;
        match shape.fill.as_ref().filter(|ink| !ink.is_clear()) {
            Some(Ink::Solid(color)) if self.inks.hides(*color) => (),
            Some(Ink::Gradient(_)) if self.inks.replay => (),
            Some(Ink::Solid(color)) => {
                p.data.push_str("q\n");
                self.inks.set(&mut p.data, *color, false, false)?;
                path::path(&mut p.data, contours, self.scale)?;
                p.data.push_str(if even { "f*\nQ\n" } else { "f\nQ\n" });
            }
            Some(Ink::Gradient(g)) => {
                p.data.push_str("q\n");
                path::path(&mut p.data, contours, self.scale)?;
                p.data.push_str(if even { "W* n\n" } else { "W n\n" });
                self.shadings.fill(&mut self.file, &mut self.inks, &mut p.data, g, self.scale)?;
                p.data.push_str("Q\n");
            }
            None => (),
        }
        if let Some(pen) = shape.line().filter(|pen| !self.inks.hides(pen.color)) {
            p.data.push_str("q\n");
            self.inks.set(&mut p.data, pen.color, true, false)?;
            let cap = match pen.cap {
                Cap::Butt => 0,
                Cap::Round => 1,
                Cap::Square => 2,
            };
            let join = match pen.join {
                Join::Miter => 0,
                Join::Round => 1,
                Join::Bevel => 2,
            };
            write!(p.data, "{} w {cap} J {join} j [", Num(pen.width * self.scale))?;
            for len in pen.dash.iter() {
                write!(p.data, "{} ", Num(len * self.scale))?;
            }
            p.data.push_str("] 0 d\n");
            path::path(&mut p.data, contours, self.scale)?;
            p.data.push_str("S\nQ\n");
        }
        Ok(())
    }
    /// Take the coordinates, the opacity and the clips of a group.
    fn enter(&mut self, p: &mut Page<'a>, g: &Group<'a>) -> Result<()> {
        let parent = p.state.map;
        p.stack.push(p.state);
        p.state.map = g.transform.then(parent);
        p.data.push_str("q\n");
        // Conjugating a group by a uniform unit conversion preserves
        // its linear part. The translation and clip are physical lengths.
        let mut matrix = g.transform;
        matrix.0[4] *= self.scale;
        matrix.0[5] *= self.scale;
        if parent == Transform::IDENTITY && matrix.0[5] != 0. {
            // Anchor local drawings in the same bottom-left point space
            // as annotations. The page reflection is its own inverse.
            // Undo it within this group, then write the absolute origin
            // directly. Deferring the subtraction to a reader can put
            // a thin field border on the other side of a pixel boundary.
            let page = Transform([1., 0., 0., -1., 0., p.height * self.scale]);
            path::transform(&mut p.data, page)?;
            matrix = matrix.then(page);
        }
        path::transform(&mut p.data, matrix)?;
        self.mixing(p, g)?;
        if let Some(r) = g.clip {
            path::rect(&mut p.data, path::points(r, self.scale))?;
            p.data.push_str("W n\n");
        }
        if let Some((contours, rule)) = g.contour_clip() {
            path::path(&mut p.data, crate::Path::Contours(contours), self.scale)?;
            p.data.push_str(if rule == Winding::EvenOdd { "W* n\n" } else { "W n\n" });
        }
        Ok(())
    }
    fn push(&mut self, p: &mut Page<'a>, g: Group<'a>) -> Result<()> {
        if g.blend == crate::paint::Blend::DestinationIn {
            return Err(Error::Unsupported("PDF destination-in group".into()));
        }
        self.enter(p, &g)?;
        match g.owner {
            Owner::Fragment(_, location) => {
                let f = self.book.view.fragment(location).ok_or(Error::InvalidPosition)?;
                // A continued frame can paint its title again. Only the
                // first occurrence belongs to the logical paragraph.
                p.state.item =
                    if f.callout.is_some() && f.first_line != 0 { None } else { self.book.locate(f, location) };
                p.state.part = match f.object.as_deref() {
                    Some(crate::vdt::Object::Table(t)) if t.part.is_some() => Some(t),
                    _ => None,
                };
                p.state.tag = p.state.item.and_then(|i| self.tags.item(i));
                if let (Some(i), Some(root), Some(cap)) =
                    (p.state.item, p.state.tag, f.opening.as_deref().and_then(|o| o.initial.as_ref()))
                {
                    self.plan_opening(i, root, cap)?;
                }
                if self.target.press.is_none()
                    && let Some(i) = p.state.item
                    && let Some(target) = contents_target(&self.book, i)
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
                if line.line.is_on_path() && !p.state.curved && !p.state.widget {
                    writeln!(p.data, "/Span << /ActualText {} >> BDC", string(line.text()))?;
                    p.state.curved = true;
                }
                // The words of a chip stand on the line around it.
                p.row += usize::from(!p.state.nested);
                p.state.line = Some(line);
                p.state.vertical = line.line.writing.vertical();
                p.units.clear();
                if line.line.tabs().is_empty() {
                    p.units.extend(line.text().encode_utf16());
                } else {
                    // A field separator has the space glyph. Mapping its CID
                    // to a control would also change later ordinary spaces.
                    p.units.extend(line.text().encode_utf16().map(|u| if u == 9 { 32 } else { u }));
                }
                if !p.state.nested {
                    p.ruby.clear();
                    p.ruby.resize(line.line.readings().len(), (None, None));
                    if let Some(i) = p.state.item {
                        // What a later part says again, and the line that
                        // sends on to it, are not read a second time.
                        let again = p.state.part.is_some_and(|t| match line.role {
                            crate::vdt::LineRole::Cell(row, _) => t.is_repeated(row),
                            crate::vdt::LineRole::Caption => t.is_continuation(),
                            crate::vdt::LineRole::Generated => true,
                            _ => false,
                        });
                        p.state.tag = match p.state.label {
                            Some((label, before)) => self.tags.picture_label(i, label, p.row - before - 1),
                            None if again => None,
                            None => self.tags.line(i, line.role),
                        };
                    }
                    self.tongues(p, line);
                }
                if let Some(task) = line.line.task {
                    // Paint both paths as one selectable character in the Lbl.
                    self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                    // Some readers use the text fill and others inherit the
                    // stroking colour when replaying the stencil's paths.
                    self.inks.set(&mut p.data, line.line.base_color, false, false)?;
                    self.inks.paint(&mut p.data, line.line.base_color, true)?;
                    self.fonts.task(&mut p.data, task, self.scale)?;
                    p.end(self.target.tagged);
                }
            }
            Owner::Reading(i, _, part) => {
                p.state.annotation = true;
                p.state.vertical = part.line.writing.vertical();
                p.state.tag = if p.state.nested { None } else { p.ruby.get(i).and_then(|pair| pair.1) };
                p.label.clear();
                p.label.extend(part.line.text.encode_utf16());
            }
            Owner::CellImage(row, column) => {
                p.state.tag = p
                    .state
                    .item
                    .filter(|_| !p.state.part.is_some_and(|t| t.is_repeated(row)))
                    .and_then(|i| self.tags.cell_image(i, row, column));
            }
            Owner::HeadingElement(el, index) => self.heading_element(p, el, index),
            Owner::SectionElement(e, index) => {
                p.state.item = None;
                let content = self.tags.section(p.index, e.decorations.start);
                p.state.tag = content;
                let press = self.target.press.is_some();
                if let Some(action) = self.book.running_action(e).filter(|_| !press && index == e.decorations.start) {
                    let page = self.book.view.page(p.index).ok_or(Error::InvalidPosition)?;
                    // The words of a running head are no part of the text.
                    // Its link is, so that every address can be reached.
                    let link = Link {
                        node: self.tags.page_link(content),
                        span: usize::MAX,
                        item: usize::MAX,
                        rect: p.state.map.bounds(e.bounds),
                        target: self.action(action),
                        text: self.book.running_label(page, e),
                        row: p.row,
                    };
                    p.links.push(link);
                }
            }
            Owner::ContourClip(_) | Owner::Effect(_) => (),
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
                } else if self.target.press.is_none()
                    && let (Some(item), Some(line), Some(span)) = (p.state.item, p.state.line, run.hyperlink_span())
                    && let Some(target) = self.link(item, p.state.words(line.role), span as usize)
                {
                    // The run itself has no text glyphs. The nested label
                    // has its own local spans, unrelated to the outer link.
                    let span = self.link_start(item, p.state.words(line.role), span as usize);
                    p.state.tag = self.tags.inline(p.state.tag, span, "Link");
                    p.area(Link {
                        node: p.state.tag,
                        span,
                        item,
                        rect: p.state.map.bounds(chip.bounds()),
                        target,
                        text: chip.accessible_name().into_owned(),
                        row: p.row,
                    });
                }
                if chip.alt.as_deref() == Some("") {
                    // A symbol without a description is an ornament.
                    p.state.tag = None;
                } else if chip.kind != crate::InlineBoxKind::Label && p.state.tag.is_some() {
                    let rect = path::bounds(p.state.map.bounds(chip.bounds()), self.scale, p.height);
                    p.state.tag = self.tags.swatch(p.state.tag, p.id, &rect, &chip.accessible_name())?;
                    p.state.grouped_ink = true;
                    self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                }
            }
            Owner::Printed(text, area) => {
                p.state.nested = true;
                let rect = path::bounds(p.state.map.bounds(area), self.scale, p.height);
                p.state.tag = self.tags.swatch(p.state.tag, p.id, &rect, text)?;
                p.state.grouped_ink = true;
                self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
            }
            Owner::Registration => p.state.marks = true,
            Owner::Video(img) => {
                let rect = p.state.map.bounds(img.bounds);
                self.tags.place(p.state.tag, p.id, rect, self.scale, p.height);
                if self.target.press.is_none()
                    && let Some(item) = p.state.item
                    && let Some(url) = img.video_link()
                {
                    let alt = self.book.alternative(img);
                    p.links.push(Link {
                        node: self.tags.enclosing_link(p.state.tag),
                        item,
                        rect,
                        span: usize::MAX,
                        text: if alt.trim().is_empty() { url } else { alt }.into(),
                        target: format!(" /A << /Type /Action /S /URI /URI {} >>", string(url)),
                        row: p.row,
                    });
                }
                p.state.grouped_ink = true;
                self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
            }
            Owner::ComicPanel(panel) | Owner::ComicOverlay(panel) => {
                p.state.tag = p.state.item.and_then(|i| self.tags.panel(i, panel.index));
                p.state.panel = Some(p.state.map.bounds(panel.bounds));
            }
            Owner::Balloon(paint) => {
                let placed = paint.placed();
                let ink = paint.letters;
                p.state.tag = p.state.item.and_then(|i| self.tags.balloon(i, placed.panel.index(), placed.index));
                p.state.lettering = Some((ink, 0));
            }
            Owner::PictureLabel(_, label) => p.state.label = Some((label, p.row)),
            Owner::Page(_) | Owner::Bleed | Owner::TextCut | Owner::ImageCrop | Owner::VideoOverlay => (),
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
    /// Fill or stroke a path.
    fn mark(&mut self, p: &mut Page<'a>, shape: crate::Path<'_>, brush: Brush) -> Result<()> {
        p.data.push_str("q\n");
        let op = match brush {
            Brush::Fill(color, winding) => {
                let large =
                    matches!(shape,crate::Path::Rect(r) if r.width.min(r.height)>=self.inks.policy.rich_black_min);
                self.inks.set(&mut p.data, color, false, large)?;
                if winding == Winding::EvenOdd { "f*" } else { "f" }
            }
            Brush::Stroke(_, width) if p.state.marks => {
                writeln!(p.data, "/Register CS 1 SCN {} w", Num((width * self.scale).max(0.01)))?;
                "S"
            }
            Brush::Stroke(color, width) | Brush::RoundStroke(color, width) => {
                self.inks.set(&mut p.data, color, true, false)?;
                if matches!(brush, Brush::RoundStroke(..)) {
                    p.data.push_str("1 J 1 j\n");
                }
                writeln!(p.data, "{} w", Num(width * self.scale))?;
                "S"
            }
        };
        if let (crate::Path::Rect(r), Brush::Stroke(..)) = (shape, brush)
            && !p.state.nested
            && p.state.item.is_some_and(|i| matches!(self.book.items[i].read.first.role, crate::vdt::Role::Table))
        {
            path::cell(&mut p.data, path::points(r, self.scale))?
        } else {
            path::path(&mut p.data, shape, self.scale)?;
        }
        writeln!(p.data, "{op}\nQ")?;
        Ok(())
    }
    fn dashed(&mut self, p: &mut Page<'a>, d: crate::paint::Dashed<'_>) -> Result<()> {
        p.data.push_str("q\n0 J 1 j\n");
        self.inks.set(&mut p.data, d.color, true, false)?;
        write!(p.data, "{} w [", Num(d.width * self.scale))?;
        for len in d.lengths() {
            write!(p.data, "{} ", Num(len * self.scale))?;
        }
        p.data.push_str("] 0 d\n");
        path::path(&mut p.data, crate::Path::Contours(d.path), self.scale)?;
        p.data.push_str("S\nQ\n");
        Ok(())
    }
    fn halo(&mut self, p: &mut Page<'a>, letters: crate::Letters<'_>, ink: crate::Color, width: f64) -> Result<()> {
        if !letters.face.embedding().outlines {
            return Err(Error::Export(format!(
                "outline embedding restricted for {}",
                letters.face.descriptor().family
            )));
        }
        let data = &mut p.data;
        data.push_str("q\n1 j\n");
        self.inks.set(data, ink, true, false)?;
        self.inks.set(data, ink, false, false)?;
        writeln!(data, "{} w", Num(letters.outline_width(width)))?;
        self.outlines(p, letters, "B")?;
        p.data.push_str("Q\n");
        Ok(())
    }

    fn outlines(&mut self, p: &mut Page<'a>, letters: crate::Letters<'_>, operator: &str) -> Result<()> {
        let data = &mut p.data;
        let cache = p.halos.get_or_insert_with(|| crate::GlyphCache::new(self.book.view.fonts(), 1 << 20));
        for glyph in letters.glyphs {
            self.cancel.check()?;
            let vertices = cache.outline(letters.run.font, glyph.id)?;
            if vertices.is_empty() {
                continue;
            }
            data.push_str("q\n");
            path::transform(data, letters.placement(glyph).then(Transform::scale(self.scale, self.scale)))?;
            path::contours(data, vertices.iter().copied())?;
            writeln!(data, "{operator}\nQ")?;
        }
        Ok(())
    }
    fn equation(&mut self, p: &mut Page<'a>, ink: &crate::paint::EquationInk<'_>) -> Result<()> {
        p.data.push_str("q\n");
        // Math uses local coordinates for its glyphs and contours.
        // Convert both through its existing placement exactly once.
        path::transform(&mut p.data, ink.transform.then(crate::Transform::scale(self.scale, self.scale)))?;
        let mut last = None;
        ink.visit(|color, part| -> Result<()> {
            self.cancel.check()?;
            if self.inks.hides(color) {
                return Ok(());
            }
            if last.is_none() {
                self.inks.set(&mut p.data, color, false, false)?;
            } else if last != Some(color) {
                self.inks.change(&mut p.data, color, false)?;
            }
            last = Some(color);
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
            Command::Path(_, Brush::Fill(ink, _) | Brush::Stroke(ink, _) | Brush::RoundStroke(ink, _))
            | Command::Halo(_, ink, _)
                if self.inks.hides(ink) => {}
            Command::Dashed(d) if self.inks.hides(d.color) => (),
            Command::Push(g) => self.push(p, g)?,
            Command::Pop => {
                let prev = p.stack.pop().ok_or_else(|| Error::Export("unbalanced PDF group".into()))?;
                if p.state.curved && !prev.curved {
                    p.data.push_str("EMC\n");
                }
                if p.state.grouped_ink && !prev.grouped_ink {
                    p.end(self.target.tagged);
                }
                if p.state.nested
                    && !prev.nested
                    && let Some(l) = prev.line
                {
                    p.units.clear();
                    p.units.extend(l.text().encode_utf16());
                }
                p.state = prev;
                self.inks.opacity = 1. - prev.veil;
                p.data.push_str("Q\n")
            }
            Command::Qr(ink) => {
                // Video controls already belong to the poster's figure and link.
                if !p.state.grouped_ink {
                    self.note_code(p, ink)?;
                }
                cmd.expand_qr(|part| self.draw(p, part))?;
            }
            Command::Path(shape, brush) => {
                if p.state.line.is_some_and(|l| l.line.task.is_some()) {
                    // The Type 3 glyph already painted the same paths.
                    return Ok(());
                }
                if !p.state.grouped_ink {
                    self.tags.begin(&mut p.data, None, p.index, p.id)?;
                }
                self.mark(p, shape, brush)?;
                if !p.state.grouped_ink {
                    p.end(self.target.tagged);
                }
            }
            Command::Shape(shape) => {
                if !p.state.grouped_ink {
                    self.tags.begin(&mut p.data, None, p.index, p.id)?;
                }
                self.shape(p, shape)?;
                if !p.state.grouped_ink {
                    p.end(self.target.tagged);
                }
            }
            Command::Dashed(d) => {
                self.tags.begin(&mut p.data, None, p.index, p.id)?;
                self.dashed(p, d)?;
                p.end(self.target.tagged);
            }
            Command::Halo(letters, ink, width) => {
                self.tags.begin(&mut p.data, None, p.index, p.id)?;
                self.halo(p, letters, ink, width)?;
                p.end(self.target.tagged);
            }
            Command::Glyphs(r) => self.letters(p, r)?,
            Command::Equation(ink) => {
                let tag = self.tags.equation(p.state.tag, ink.equation)?;
                self.tags.begin(&mut p.data, tag, p.index, p.id)?;
                self.equation(p, &ink)?;
                p.end(self.target.tagged);
            }
            Command::Image(image) if p.state.grouped_ink => self.image(&mut p.data, image)?,
            Command::Image(image) => {
                self.tags.place(
                    p.state.tag,
                    p.id,
                    p.state.panel.unwrap_or_else(|| p.state.map.bounds(image.destination())),
                    self.scale,
                    p.height,
                );
                self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                self.image(&mut p.data, image)?;
                p.end(self.target.tagged);
            }
            Command::Vector(bounds, svg, _) if p.state.grouped_ink => self.vector(&mut p.data, bounds, svg)?,
            Command::Vector(bounds, svg, _) => {
                self.tags.place(p.state.tag, p.id, p.state.map.bounds(bounds), self.scale, p.height);
                self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)?;
                self.vector(&mut p.data, bounds, svg)?;
                p.end(self.target.tagged);
            }
        }
        Ok(())
    }
    fn note_code(&mut self, p: &mut Page<'a>, ink: crate::paint::QrInk<'_>) -> Result<()> {
        // A printed code occupies its own decoration group directly inside
        // the note. Only the fragment that paints the code gets a target.
        let Some(item) = p.stack.last().and_then(|parent| parent.item) else { return Ok(()) };
        let note = self.book.items[item].read.first;
        let Some(code) = note.generated.as_ref().and_then(|g| g.code.as_deref()) else { return Ok(()) };
        let rect = p.state.map.bounds(Rect::new(ink.origin.x, ink.origin.y, code.side, code.side));
        let mut parent = self.tags.item(item);
        if self.target.press.is_none()
            && let Some(destination) = self.book.destination(&code.text)
        {
            parent = self.tags.item_link(item);
            p.links.push(Link {
                node: parent,
                item,
                rect,
                span: usize::MAX,
                text: code.text.to_string(),
                target: self.action(destination),
                row: p.row,
            });
        }
        let area = path::bounds(rect, self.scale, p.height);
        p.state.tag = self.tags.swatch(parent, p.id, &area, &code.text)?;
        p.state.grouped_ink = true;
        self.tags.begin(&mut p.data, p.state.tag, p.index, p.id)
    }
    fn heading_element(&mut self, p: &mut Page<'a>, el: &'a crate::vdt::HeadingElement, index: usize) {
        use crate::vdt::HeadingContent;
        let Some(item) = p.state.item else { return };
        let rect = p.state.map.bounds(el.bounds);
        let action = self.target.press.is_none().then(|| self.book.heading_action(el)).flatten();
        let image = matches!(el.content, HeadingContent::Image(_));
        let figure = image.then(|| self.tags.heading_image(item, index)).flatten();
        // Keep inline links within an unlinked title. A design link owns
        // all of its lines, including a wrapped last line. Clearing item
        // prevents a run span from becoming another annotation inside it.
        if image {
            p.state.panel = Some(rect);
            p.state.tag = figure;
        }
        let Some(action) = action else { return };
        let node = if figure.is_some() { self.tags.enclosing_link(figure) } else { self.tags.item_link(item) };
        p.state.item = None;
        // A picture without a description is an ornament, also in a link.
        p.state.tag = if image { figure } else { node };
        p.links.push(Link {
            node,
            span: usize::MAX,
            item,
            rect,
            target: self.action(action),
            text: self.book.heading_label(item, el),
            row: p.row,
        });
    }
    fn action(&self, destination: Destination<'_>) -> String {
        match destination {
            Destination::Item(i) => self.destination(i),
            Destination::Url(href) => format!(" /A << /Type /Action /S /URI /URI {} >>", string(href)),
        }
    }
    fn words_of(&self, i: usize, words: Words<'a>) -> Option<&'a crate::markup::Text> {
        match words {
            Words::Label(label) => Some(&label.text),
            Words::Line(role) => self.book.items[i].read.line_text(role),
        }
    }
    /// The first of the runs that share the link of run `k`.
    fn link_start(&mut self, i: usize, words: Words<'a>, k: usize) -> usize {
        let Some(spans) = self.words_of(i, words).and_then(|t| t.spans.get(..=k)) else { return k };
        let url = spans[k].hyperlink();
        if url.is_none() {
            return k;
        }
        // Go back only to the runs already seen, or a long link costs the
        // square of its length.
        let seen = if self.link.0 == spans.as_ptr() { self.link.1.clone() } else { 0..0 };
        if seen.contains(&k) {
            return seen.start;
        }
        let mut start = k;
        while start > 0 && start != seen.end && spans[start - 1].hyperlink() == url {
            start -= 1;
        }
        if start == seen.end && start > 0 && spans[start - 1].hyperlink() == url {
            start = seen.start;
        }
        self.link = (spans.as_ptr(), start..k + 1);
        start
    }
    fn link(&self, i: usize, words: Words<'a>, k: usize) -> Option<String> {
        let read = self.book.items[i].read;
        let span = self.words_of(i, words)?.spans.get(k)?;
        let url = |href: &str| self.book.destination(href).map(|dest| self.action(dest));
        match &span.role {
            Inline::Reference(key) => self.book.target(key).map(|p| self.destination(p)),
            Inline::Footnote(key) => self.book.note(read.id.chapter, key).map(|p| self.destination(p)),
            _ => span.hyperlink().and_then(url),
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
}
