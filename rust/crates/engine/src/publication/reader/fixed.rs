use super::super::{ExportOptions, svg};
use super::{
    N, Reader, Xml,
    inline::{Words, leave_link, passage},
    nest::{address, space},
    opening::Piece,
    web::{Stretch, divided},
};
use crate::{
    GlyphRun, Page, Result, WritingMode,
    markup::Text,
    paragraph::Line,
    runtime::Job,
    source::byte_of,
    utf16::Utf16 as _,
    vdt::{LineRole, Object, Role},
};
use std::borrow::Cow;
use std::collections::BTreeSet;
use std::fmt::Write;

/// The runs of a line, one for each run of the text. Words joined to a link
/// are shaped with it, so one run of glyphs can have the letters of both.
fn parted<'a>(
    l: &Line,
    runs: Vec<&'a GlyphRun>,
    text: &Text,
    whole: impl Fn(&GlyphRun) -> bool,
) -> Vec<Cow<'a, GlyphRun>> {
    let mut out = Vec::with_capacity(runs.len());
    // Places in the line, in bytes and units, and what the units count from.
    let (mut byte, mut unit) = (0, 0);
    let first = l.plain.start.saturating_sub(usize::from(l.repeated_hyphen));
    for r in runs {
        unit += l.text.get(byte..r.text.start).map_or(0, |s| s.utf16_len());
        byte = byte.max(r.text.start);
        let end = (first + unit + l.text[r.text.clone()].utf16_len()).min(l.plain.end);
        let start = first + unit;
        // A run of a word joined to others names the first run of the word.
        let at = text.spans.partition_point(|s| s.range.end <= start);
        let spans = text.spans.get(at..).unwrap_or_default();
        let named = r.span.map(|j| j as usize);
        let exact = named.is_none_or(|j| j > at || j == at && spans.first().is_none_or(|s| s.range.end >= end));
        let glyphs = &l.glyphs[r.glyphs.clone()];
        let source = || glyphs.iter().min_by_key(|g| g.cluster).map(|g| g.source_start as usize);
        if exact
            || spans.is_empty()
            || r.chip.is_some()
            || r.equation.is_some()
            || whole(r)
            || source() != text.original(start)
        {
            out.push(Cow::Borrowed(r));
            continue;
        }
        let (mut from, mut unit) = (r.text.start, start);
        for (n, span) in spans.iter().enumerate() {
            let last = span.range.end >= end || n + 1 == spans.len();
            let to = if last {
                Some(r.text.end)
            } else {
                byte_of(&l.text[from..r.text.end], span.range.end - unit).map(|b| from + b)
            };
            let Some(to) = to else { break };
            let stop = if last { usize::MAX } else { span.range.end };
            if to > from {
                let mut part = r.clone();
                part.text = from..to;
                part.span = Some((at + n) as u32);
                let inside = glyphs
                    .iter()
                    .filter(|g| first + (g.cluster as usize) < stop && first + g.cluster_end as usize > unit);
                let (a, b) = inside.fold((f64::MAX, f64::MIN), |(a, b), g| (a.min(g.pen), b.max(g.pen + g.advance)));
                if a <= b {
                    (part.start, part.advance) = (a, b - a);
                }
                out.push(Cow::Owned(part));
            }
            if last {
                break;
            }
            (from, unit) = (to, span.range.end);
        }
    }
    out
}

// An aligned field has a physical origin even when the previous field
// uses another font. Preserve DOM order for selection and let the SVG
// supply the visible ink. Clip a detached opening to its own slice.
fn field(out: &mut String, piece: &Piece<'_>, runs: &[Cow<'_, GlyphRun>], separator: bool) -> Result<()> {
    let b = piece.bounds;
    let origin = piece.line.origin();
    if let [run] = runs
        && run.chip.is_some()
        && let Some(ink) = run.ink
        && b.width > 0.
        && b.height > 0.
    {
        let area = ink.translate(origin);
        write!(
            out,
            r#"<span class="pt-object" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%;">"#,
            N((area.x - b.x) * 100. / b.width),
            N((area.y - b.y) * 100. / b.height),
            N(area.width * 100. / b.width),
            N(area.height * 100. / b.height)
        )?;
        return Ok(());
    }
    if piece.line.line.writing.vertical() && b.height > 0. {
        let top = runs.iter().map(|r| origin.y + r.start).fold(b.bottom(), f64::min).max(b.y);
        let bottom = runs.iter().map(|r| origin.y + r.start + r.advance).fold(b.y, f64::max).min(b.bottom());
        write!(
            out,
            r#"<span class="pt-field" style="position:absolute;left:0;top:{}%;height:{}%;">"#,
            N((top - b.y) * 100. / b.height),
            N((bottom - top).max(0.) * 100. / b.height)
        )?;
        return Ok(());
    }
    let x = origin.x;
    let left = runs.iter().map(|r| x + r.start).fold(b.right(), f64::min).max(b.x);
    let right = runs.iter().map(|r| x + r.start + r.advance).fold(b.x, f64::max).min(b.right());
    let percent = |n: f64| N(n * 100. / b.width);
    // Keep the literal tab in the text, with no browser-defined advance.
    let tab = if separator { "tab-size:0;" } else { "" };
    write!(
        out,
        r#"<span class="pt-field" style="position:absolute;left:{}%;width:{}%;top:0;{tab}">"#,
        percent(left - b.x),
        percent((right - left).max(0.))
    )?;
    Ok(())
}

/// What the text of a page has already said.
pub(super) struct Seen<'a> {
    /// Calls to notes.
    pub calls: BTreeSet<(usize, usize)>,
    /// The name of the block in HTML.
    pub block: String,
    pub paths: &'a mut svg::Definitions,
}

impl Reader<'_> {
    pub(super) fn viewport(&self, p: &Page) -> (f64, f64) {
        // Match the reading-system viewport. Its width is integral, and
        // defines the scale applied to both axes before rounding the height.
        let width = (96. * p.bounds.width / self.book.view.styles().page.dpi).round().max(1.);
        (width, (p.bounds.height * (width / p.bounds.width)).round().max(1.))
    }
    pub(super) fn line_copy(
        &self,
        out: &mut String,
        i: usize,
        p: &Page,
        piece: Piece<'_>,
        seen: &mut Seen<'_>,
    ) -> Result<()> {
        let Piece { line, ref range, bounds: r, after, design, linked } = piece;
        let l = &line.line;
        let item = &self.book.items[i];
        let x = |n: f64| N(100. * n / p.bounds.width);
        let y = |n: f64| N(100. * n / p.bounds.height);
        let dir = if l.rtl { "rtl" } else { "ltr" };
        let size = l.runs.first().map_or(l.height * 0.8, |r| r.size);
        let em = if self.epub {
            format!("{}px", N(self.viewport(p).0 * size / p.bounds.width))
        } else {
            format!("{}cqw", x(size))
        };
        out.push_str("<span ");
        self.web_line(out, &seen.block, line.role, l)?;
        let named = out.len();
        write!(
            out,
            r#" dir="{dir}" style="left:{}%;top:{}%;width:{}%;height:{}%;font-size:{em};"#,
            x(r.x),
            y(r.y),
            x(r.width),
            y(r.height)
        )?;
        self.web_leading(out, l, line.origin().y + l.baseline - r.y, r.width)?;
        match l.writing {
            WritingMode::VerticalRl => out.push_str("writing-mode:vertical-rl;"),
            WritingMode::VerticalLr => out.push_str("writing-mode:vertical-lr;"),
            _ => (),
        }
        out.push_str("\">");
        let text = design.or_else(|| item.read.line_text(line.role).filter(|_| line.role != LineRole::Marker));
        let fields = !l.tabs().is_empty() && r.width > 0.;
        let boxes = l.runs.iter().any(|r| r.chip.is_some());
        let origin = line.origin();
        // The runs that this text shows, instead of the drawing.
        let live = |seen: &Seen<'_>, run: &GlyphRun| {
            range.start <= run.text.start && run.text.end <= range.end && seen.paths.is_left(run, origin)
        };
        let shown = l.runs.iter().any(|run| live(seen, run));
        let positioned = shown || fields || (boxes && r.width > 0. && r.height > 0.);
        if let Some(eq) = l.display_equation() {
            self.formula(out, eq, l.runs[0].size)?;
        } else if text.is_some() || positioned || boxes || self.web.is_some() {
            let mut runs: Vec<_> = l.runs.iter().filter(|r| !r.is_leader()).collect();
            runs.sort_by_key(|r| r.text.start);
            let runs = match text {
                Some(text) if line.role != LineRole::Initial => parted(l, runs, text, |r| live(seen, r)),
                _ => runs.into_iter().map(Cow::Borrowed).collect(),
            };
            let mut start = range.start;
            let mut k = 0;
            let mut open = None;
            let spans = text.map_or(&[][..], |t| &*t.spans);
            let flow = self.web_flow(l, range, &runs, spans);
            if flow.is_none() && self.web.is_some() {
                out.insert_str(named, " data-apart=\"\"");
            }
            let span_of = |r: &GlyphRun| spans.get(r.span? as usize);
            while k < runs.len() {
                let first = k;
                let a = &*runs[k];
                let separator = fields && &l.text[a.text.clone()] == "\t";
                k += 1;
                let mut end = a.text.end;
                let own = live(seen, a);
                while k < runs.len()
                    && !own
                    && !live(seen, &runs[k])
                    && a.chip.is_none()
                    && runs[k].chip.is_none()
                    && runs[k].span == a.span
                    && end == runs[k].text.start
                    && !separator
                    && (!fields || &l.text[runs[k].text.clone()] != "\t")
                {
                    end = runs[k].text.end;
                    k += 1
                }
                if a.text.start >= range.end {
                    break;
                }
                end = end.min(range.end);
                if end <= start {
                    continue;
                }
                let value = &l.text[start.max(a.text.start)..end];
                // One link holds its runs on the line and what is between.
                let span = span_of(a);
                let next = runs.get(k).and_then(|r| span_of(r)).and_then(address);
                let stays = open.is_some()
                    && (span.and_then(address) == open || next == open && span.is_some_and(|s| space(s, value)));
                if !stays {
                    leave_link(out, &mut open);
                }
                if a.text.start > start {
                    write!(out, "{}", Xml(&l.text[start..a.text.start]))?
                }
                if !stays
                    && !linked
                    && let Some(span) = span.filter(|s| address(s).is_some())
                {
                    self.enter_link(out, &mut open, (i, 0), span, false)?;
                }
                // The mark of the words has them as they show.
                let mut set = String::new();
                if own {
                    let scale = self.viewport(p).0 / p.bounds.width;
                    seen.paths.set(&mut set, a, origin, r.origin(), scale)?;
                }
                // The words of a page in HTML have places of their own.
                let words = self.web.is_some() && a.chip.is_none();
                if words {
                    let text = start.max(a.text.start)..end;
                    let stretch =
                        Stretch { item: i, line: l, runs: &runs[first..k], text, origin, area: r, flow: flow.as_ref() };
                    self.web_words(&mut set, &stretch, span)?;
                }
                let own = own || words;
                let positioned = positioned && !own;
                if positioned {
                    field(out, &piece, &runs[first..k], separator)?;
                }
                if let Some(j) = a.span.map(|x| x as usize)
                    && let Some(span) = span
                {
                    let call = !linked
                        && address(span).is_none()
                        && self.open_link(
                            out,
                            i,
                            j,
                            span,
                            matches!(span.role, crate::Inline::Footnote(_))
                                && p.index == self.book.call_page(i, j)
                                && seen.calls.insert((i, j)),
                        )?;
                    if let Some(chip) = a.chip.as_deref() {
                        super::objects::fixed(self, out, chip)?;
                    } else if words && !divided(Some(span)) {
                        out.push_str(&set);
                    } else {
                        let value = if own { Words::Set(&set) } else { Words::Plain(value) };
                        passage(out, span, value, false, self.place(i), false)?;
                    }
                    if call {
                        out.push_str("</a>")
                    }
                } else if let Some(chip) = a.chip.as_deref() {
                    super::objects::fixed(self, out, chip)?;
                } else if own {
                    out.push_str(&set);
                } else {
                    write!(out, "{}", Xml(value))?
                }
                if positioned {
                    out.push_str("</span>");
                }
                start = end;
            }
            leave_link(out, &mut open);
            write!(out, "{}", Xml(&l.text[start..range.end]))?
        } else {
            write!(out, "{}", Xml(&line.text()[range.clone()]))?
        }
        out.push_str("</span>");
        if line.role == LineRole::Initial {
            write!(out, "{}", Xml(item.read.initial_separator()))?;
        }
        out.push_str(after);
        Ok(())
    }
    /// The links of the running heads lie over the picture of the page.
    fn running_links(&self, out: &mut String, page: &crate::Page) -> Result<()> {
        for el in page.running.iter() {
            let Some(href) = self.book.running_action(el).and_then(|d| self.resolve(d)) else { continue };
            let x = |n: f64| N(100. * n / page.bounds.width);
            let y = |n: f64| N(100. * n / page.bounds.height);
            write!(
                out,
                r#"<a href="{}" aria-label="{}" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%"></a>"#,
                Xml(&href),
                Xml(&self.book.running_label(page, el)),
                x(el.bounds.x),
                y(el.bounds.y),
                x(el.bounds.width),
                y(el.bounds.height)
            )?;
        }
        Ok(())
    }
    pub(super) fn sheet(
        &self,
        n: usize,
        out: &mut String,
        job: &mut Job<'_>,
        paths: &mut svg::Definitions,
    ) -> Result<()> {
        let view = self.book.view;
        let p = view.page(n).ok_or(crate::Error::InvalidPosition)?;
        let (w, h) = self.viewport(p);
        let style = if self.epub {
            format!("width:{}px;height:{}px", N(w), N(h))
        } else {
            format!(
                "--width:{}px;aspect-ratio:{}/{};container-type:inline-size",
                N(w),
                N(p.bounds.width),
                N(p.bounds.height)
            )
        };
        if self.web.is_some() {
            self.web_page(out, n)?;
            paths.plates = svg::plates::plates(view, n)?;
        } else {
            out.push_str("<div class=\"sheet\"");
        }
        write!(out, r#" data-page-label="{}" style="{style}">"#, Xml(&p.label))?;
        self.page_mark(out, n)?;
        if let Some(svg) = paths.drawn.take() {
            write!(out, r#"<div class="art" aria-hidden="true">{svg}</div>"#)?;
        } else if self.epub {
            write!(out, r#"<img class="art" alt="" aria-hidden="true" src="../art/page-{}.svg"/>"#, n + 1)?
        } else {
            let svg = self.svg(n, job, paths)?;
            write!(out, r#"<div class="art" aria-hidden="true">{svg}</div>"#)?;
        }
        let art = out.len();
        out.push_str("<div class=\"copy\">");
        let mut seen = Seen { calls: BTreeSet::new(), block: String::new(), paths };
        // A block can have several fragments on a page, as the answers of an
        // exercise beside its text. The first one is its destination.
        let mut named = BTreeSet::new();
        let mut fragments: Vec<_> = p
            .fragments
            .iter()
            .enumerate()
            .filter_map(|(fragment, f)| {
                Some((self.book.locate(f, crate::vdt::Location { page: n, fragment })?, fragment, f))
            })
            .collect();
        // The notes at the foot of a page are read after all its text.
        fragments.sort_by_key(|&(i, _, f)| (matches!(f.role, Role::Note(_)), i, f.first_line));
        for (i, at, f) in fragments {
            job.cancel.check()?;
            let place = crate::vdt::Location { page: n, fragment: at };
            seen.block = self.web_name(place).unwrap_or_default().to_owned();
            if let Some(page) = self.book.section_page(i) {
                self.section(out, i, page, Some(&mut seen))?;
                continue;
            }
            let item = &self.book.items[i];
            let tag = match f.role {
                Role::Heading(level) => ["h1", "h2", "h3", "h4", "h5", "h6"][usize::from(level.clamp(1, 6)) - 1],
                // Its panels and its balloons are parts of their own.
                Role::Figure if f.comic().is_some() => "div",
                Role::Figure | Role::Table => "figure",
                Role::Quote => "blockquote",
                Role::Code => "pre",
                Role::Note(_) => "aside",
                Role::Other(ref name) if name.as_ref() == "definition" => "aside",
                _ => "p",
            };
            write!(out, "<{tag}")?;
            self.web_block(out, place)?;
            // A decorative frame shares the source id of the text in it.
            // Keep the destination on the text itself.
            let framed = f.callout.is_some() && item.read.first.callout.is_none();
            if f.first_line == 0 && !framed && named.insert(i) {
                write!(out, " id=\"{}\"", Xml(&item.key))?
            }
            if matches!(f.role, Role::Note(_)) {
                write!(out, " role=\"doc-footnote\"{}", self.kind("footnote"))?
            }
            if let Some(lang) = item.read.block.language.as_deref() {
                write!(out, " lang=\"{}\" xml:lang=\"{}\"", Xml(lang), Xml(lang))?
            }
            out.push('>');
            self.web_places(out, n, at)?;
            if let Some(band) = self.book.heading(i) {
                self.fixed_heading(out, i, p, band, &mut seen)?;
                writeln!(out, "</{tag}>")?;
                continue;
            }
            if let Some(obj) = f.object.as_deref() {
                match obj {
                    Object::Image(img) if !img.decorative => {
                        if let Some(url) = img.video_link() {
                            let area = f.transform.bounds(img.bounds);
                            let x = |n| N(100. * n / p.bounds.width);
                            let y = |n| N(100. * n / p.bounds.height);
                            let alt = self.book.alternative(img);
                            let label = if alt.trim().is_empty() { url } else { alt };
                            write!(
                                out,
                                r#"<a href="{}" aria-label="{}" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%"></a>"#,
                                Xml(url),
                                Xml(label),
                                x(area.x),
                                y(area.y),
                                x(area.width),
                                y(area.height)
                            )?;
                        } else if super::diagrams::stepped(img, Some(self.medium)) {
                            self.steps(out, i, img, Some((p, f.transform)))?;
                        } else {
                            if !self.web_picture(out, p, img, seen.paths)? {
                                let alt = Xml(self.book.alternative(img));
                                write!(out, "<span role=\"img\" aria-label=\"{alt}\"></span>")?;
                            }
                            self.page_links(out, p, img, f.transform)?;
                        }
                    }
                    Object::Comic(board) => self.comic_copy(out, p, board)?,
                    Object::Vector { alt, .. } => {
                        write!(out, "<span role=\"img\" aria-label=\"{}\"></span>", Xml(alt))?
                    }
                    Object::Table(t) => {
                        out.push_str("<table><tbody>");
                        let mut cells = t.cells.iter().peekable();
                        // Each page is read by itself, so the header that
                        // stands over the later rows again names them too.
                        let start = t.part.as_ref().map_or(0, |p| p.start);
                        for row in (0..t.header_rows).chain(start.max(t.header_rows)..t.end_row()) {
                            out.push_str("<tr>");
                            while let Some(&c) = cells.peek()
                                && c.row == row
                            {
                                cells.next();
                                let name = if c.header { "th" } else { "td" };
                                write!(out, "<{name} colspan=\"{}\" rowspan=\"{}\"", c.column_span, c.row_span)?;
                                if c.header {
                                    out.push_str(if row < t.header_rows { " scope=\"col\"" } else { " scope=\"row\"" })
                                }
                                out.push('>');
                                if let Some(img) = c.image.as_deref()
                                    && !img.decorative
                                    && !self.web_picture(out, p, img, seen.paths)?
                                {
                                    write!(
                                        out,
                                        r#"<span role="img" aria-label="{}"></span>"#,
                                        Xml(self.book.alternative(img))
                                    )?;
                                }
                                for l in &f.lines[c.lines.clone()] {
                                    self.line_copy(out, i, p, l.into(), &mut seen)?
                                }
                                write!(out, "</{name}>")?
                            }
                            out.push_str("</tr>");
                        }
                        out.push_str("</tbody></table>")
                    }
                    _ => (),
                }
                if let Object::Image(img) = obj {
                    self.label_copy(out, p, f, img)?;
                }
            }
            if f.callout.is_some() && f.first_line == 0 {
                for header in f.positioned_lines().skip(f.lines.len()) {
                    self.line_copy(out, i, p, header.into(), &mut seen)?;
                }
                if let Some(art) = f.callout.as_ref().and_then(|c| c.art.as_ref()).filter(|a| !a.printed.is_empty()) {
                    write!(out, r#"<span role="img" aria-label="{}"></span>"#, Xml(&art.printed))?;
                }
            }
            let linked = f.contents_entry().is_some() && self.contents_link(out, i)?;
            let mut tail = if let Some((prefix, rest)) = Piece::split(f) {
                self.line_copy(out, i, p, prefix, &mut seen)?;
                Some(rest)
            } else {
                None
            };
            let numbers = self.listing_numbers(i, &f.role);
            for l in f.painted_lines() {
                if let Some(numbers) = numbers {
                    self.number_links(out, p, i, numbers, l)?;
                }
                if matches!(l.role, LineRole::Cell(..)) || (f.role == Role::Code && l.role == LineRole::Marker) {
                    continue;
                }
                let piece = if l.role == LineRole::Body { tail.take().unwrap_or_else(|| l.into()) } else { l.into() };
                if !piece.range.is_empty() || l.text().is_empty() {
                    self.line_copy(out, i, p, piece, &mut seen)?;
                }
            }
            if linked {
                out.push_str("</a>");
            }
            if matches!(f.role, Role::Note(_)) && f.last {
                self.backlinks(out, i)?
            }
            writeln!(out, "</{tag}>")?
        }
        self.running_links(out, p)?;
        out.push_str("</div>");
        let mut rest = String::new();
        seen.paths.rest(&mut rest, w / p.bounds.width)?;
        out.insert_str(art, &rest);
        if self.answers() {
            self.fixed_controls(out, p)?
        }
        out.push_str("</div>\n");
        Ok(())
    }
    pub(super) fn svg(&self, n: usize, job: &mut Job<'_>, paths: &mut svg::Definitions) -> Result<String> {
        let options = ExportOptions { page: n, region: None, beneath: true, ..self.options.clone() };
        svg::page_shared(self.book.view, &options, job, paths, Some(self.medium))
    }
}
