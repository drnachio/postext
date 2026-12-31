//! Text in positioned design slots. Keep generated prefixes out of
//! the editable clusters even when they share the title's font run.
use crate::utf16::Utf16 as _;
use crate::vdt::{CutText, TextCut};
use crate::{Composer, Line, ParagraphStyle, Result};
use postext_measure::rich::tokenize::joins_letters;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

pub(super) mod art;
pub(super) mod connector;
mod cut;
mod division;
pub(super) mod geometry;
mod repeat;
mod rich;
mod shapes;
mod wrapped;
pub(super) use shapes::{contour, gradient, is_gradient};
pub(super) use {division::Division, wrapped::Wrapped};

/// Value of a field that prints the counter in a series or in words,
/// such as `numberRoman`. It leaves out the prefix and the separator of the
/// title style, and is empty without a counter.
pub(super) fn number_field(field: &str, n: Option<i64>, styles: &crate::Styles) -> Option<String> {
    let locale = &styles.locale;
    let style = match field {
        "numberDecimal" => "decimal",
        "numberRoman" => "upper-roman",
        "numberRomanLower" => "lower-roman",
        "numberAlpha" => "upper-alpha",
        "numberAlphaLower" => "lower-alpha",
        "numberHan" => crate::parse_number_format("一", locale).unwrap_or("decimal"),
        "numberWords" => "Words",
        "numberWordsLower" => "words",
        "numberOrdinalWords" => "Ordinal",
        "numberOrdinalWordsLower" => "ordinal",
        _ => return None,
    };
    let Some(n) = n else { return Some(String::new()) };
    Some(match crate::numerals::Spelled::parse(style) {
        Some(words) => words.format(u32::try_from(n).unwrap_or_default(), locale),
        None => styles.numerals.format(n, style),
    })
}

const GENERATED: u32 = u32::MAX;

#[derive(Default)]
pub(super) struct Label {
    pub text: String,
    pub leader: Option<usize>,
    // Temporary, local UTF-16 projection while the label is being laid
    // out. The VDT retains only the final glyph and line intervals.
    offsets: Vec<u32>,
    faces: Vec<rich::Face>,
}
impl Label {
    pub fn marked(&self) -> bool {
        !self.faces.is_empty()
    }
    pub fn literal(&mut self, s: &str) {
        self.text.push_str(s);
        self.offsets.resize(self.offsets.len() + s.utf16_len(), GENERATED);
    }
    /// Only a literal part of a design template or an attribute
    /// interprets the two characters backslash and n as a new row.
    /// The rest of the template can contain mirrored document text.
    pub fn escaped(&mut self, raw: &str, mut source: Option<usize>) {
        for piece in raw.split_inclusive("\\n") {
            let text = piece.strip_suffix("\\n").unwrap_or(piece);
            if let Some(at) = source {
                self.authored(text, at);
                source = Some(at + text.utf16_len() + 2);
            } else {
                self.literal(text);
            }
            if piece.len() > text.len() {
                self.literal("\n");
            }
        }
    }
    pub fn mapped(&mut self, text: &crate::markup::Text, rich: bool) {
        let begin = self.offsets.len();
        self.text.extend(text.value.chars().map(|c| if c == '\u{2028}' { '\n' } else { c }));
        self.offsets.extend((0..text.units()).map(|i| text.original(i).map_or(GENERATED, |n| n as u32)));
        if rich {
            self.emphasis(text, begin);
        }
    }
    pub fn title(&mut self, raw: &str, unit: usize) {
        crate::markup::part::pieces(raw, unit, |text, start, gap| {
            self.authored(text, start);
            if gap.is_some() {
                self.literal("\n");
            }
        });
    }
    pub fn authored(&mut self, s: &str, start: usize) {
        self.text.push_str(s);
        self.offsets.extend(s.encode_utf16().enumerate().map(|(i, _)| (i + start) as u32));
    }

    /// Write out the capitals that take more letters than their small one,
    /// such as the SS of ß. The shaper raises the others letter by letter,
    /// Greek ones without their accents.
    pub fn capitals(&mut self) {
        let long = |c: char| {
            let greek = matches!(c, '\u{370}'..='\u{3ff}' | '\u{1f00}'..='\u{1fff}');
            !greek && !c.is_ascii() && c.to_uppercase().len() > 1
        };
        if !self.text.contains(long) {
            return;
        }
        let mut text = String::with_capacity(self.text.len() + 4);
        let mut offsets = Vec::with_capacity(self.offsets.len() + 4);
        let mut faces = Vec::new();
        let mut at = 0;
        for c in self.text.chars() {
            let units = if long(c) {
                text.extend(c.to_uppercase());
                std::iter::repeat_n(at, c.to_uppercase().map(char::len_utf16).sum()).collect::<Vec<_>>()
            } else {
                text.push(c);
                (at..at + c.len_utf16()).collect()
            };
            offsets.extend(units.iter().map(|&i| self.offsets[i]));
            if !self.faces.is_empty() {
                faces.extend(units.iter().map(|&i| self.faces.get(i).cloned().unwrap_or_default()));
            }
            at += c.len_utf16();
        }
        (self.text, self.offsets, self.faces) = (text, offsets, faces);
    }

    fn keep(&mut self, head: usize, tail: usize) {
        let s = &self.text;
        let a = s[..head].utf16_len();
        let b = self.offsets.len() - s[tail..].utf16_len();
        if !self.faces.is_empty() {
            self.faces.resize(self.offsets.len(), rich::Face::default());
            self.faces.splice(a..b, [rich::Face::default()]);
        }
        self.offsets.splice(a..b, [GENERATED]);
        self.text.replace_range(head..tail, "…");
    }

    fn attach(&self, line: &mut Line, start: usize) -> bool {
        let mut first = GENERATED;
        let mut end = 0;
        for g in Arc::make_mut(&mut line.glyphs) {
            let at = start + g.source_start as usize;
            let to = start + g.source_end as usize;
            let span = self.offsets.get(at..to).unwrap_or_default();
            if let Some((&a, &b)) = span.first().zip(span.last())
                && a != GENERATED
                && b != GENERATED
                && b >= a
            {
                g.source_start = a;
                g.source_end = b + 1;
                first = first.min(a);
                end = end.max(b + 1);
            } else {
                g.source_start = 0;
                g.source_end = 0;
            }
        }
        line.source = if first < end { first as usize..end as usize } else { 0..0 };
        first < end
    }
}

/// How deep a rule is across its direction: its own size, or its thickness.
/// A rule never fills its room on that side.
pub(super) fn thickness(rule: &serde_json::Value, side: &str, given: Option<f64>, stroke: f64) -> f64 {
    given.filter(|_| rule["placement"]["size"][side] != "fill").unwrap_or(stroke)
}

/// Whether a rule runs down. A direction of text, which no rule has, does
/// so too in 1.x.
pub(super) fn upright(rule: &serde_json::Value) -> bool {
    rule["direction"].as_str().is_some_and(|d| d != "horizontal")
}

pub(super) fn face(styles: &crate::Styles, v: &serde_json::Value) -> Result<ParagraphStyle> {
    // A design slot has its own face, size and color defaults.
    // Body overrides (including tracking) must stay in the frame.
    let mut base = (*styles.body).clone();
    let text = &mut base.text;
    text.set_family("EB Garamond");
    text.size = styles.page.dpi * 8. / 72.;
    text.color = crate::Color::BLACK;
    text.weight = 400;
    text.italic = false;
    text.tracking = 0.;
    text.word_spacing = 0.;
    base.overlay(v, &styles.page)
}

/// Normalize paragraph settings that are shared by independent design
/// elements. A label has its own leading, inset and line origins.
pub(super) fn configure(style: &mut ParagraphStyle, height: Option<f64>, writing: crate::WritingMode, hyphenate: bool) {
    style.text.leading = style.text.size * height.unwrap_or(1.2).max(0.1);
    style.align = crate::Alignment::Left;
    style.first_indent = 0.;
    style.indent = 0.;
    style.inset = 0.;
    style.end_inset = None;
    style.writing = writing;
    style.hyphenate = hyphenate;
    style.runt.0 = 0.;
    style.optimal = false;
    // A sign between words that run to the left keeps the shape it has
    // there, also next to a Latin word.
    style.script_context &= !style.rtl;
    style.text.bold_color = style.text.color;
    style.text.italic_color = style.text.color;
}

pub(super) fn leading(v: &serde_json::Value, style: &ParagraphStyle) -> Option<f64> {
    let h = &v["lineHeight"];
    let times = if h.is_object() {
        let size = style.text.size;
        Some(crate::style::dim(h, style.dpi, size, size * 1.2) / size)
    } else {
        h.as_f64().or_else(|| h.as_str()?.parse().ok())
    };
    times.filter(|n| *n > 0.)
}

/// Typography of an independent label. Insets stay in the local
/// writing frame even when its ink is projected onto a turned sheet.
#[derive(Default, Clone, Copy)]
pub(super) struct TextBox {
    pub padding: crate::style::Insets,
    pub tracking: f64,
    pub align: Option<&'static str>,
}

impl TextBox {
    /// Top of a text of the given depth within its box.
    pub fn top(self, v: &serde_json::Value, bounds: crate::Rect, depth: f64) -> f64 {
        let room = (bounds.height - self.padding.top - self.padding.bottom).max(0.);
        bounds.y
            + self.padding.top
            + match v["verticalAlign"].as_str() {
                None | Some("middle" | "center") => (room - depth) / 2.,
                Some("bottom") => room - depth,
                _ => 0.,
            }
    }
    pub fn width(self, line: &Line) -> f64 {
        // The last advance includes its tracking, which does not
        // contribute to the ink width of a shrink-wrapped label.
        // A stretched line is as wide as its room.
        let set = if line.space_ratio.is_some() { line.advance } else { line.natural };
        set - if line.text.is_empty() { 0. } else { self.tracking }
    }
}

/// Empty fields used before a contents leader need the same axis
/// as the label which will hold the assembled runs.
fn baseline(vertical: bool, leading: f64) -> f64 {
    leading * if vertical { 0.5 } else { 0.8 }
}

/// Place resolved lines inside a design box. Relative glyphs remain in
/// writing-mode coordinates. Project the rectangles, never the outlines.
pub(super) fn position(
    rows: Vec<Row>,
    v: &serde_json::Value,
    leading: f64,
    bounds: crate::Rect,
    projection: crate::Transform,
    mirror: bool,
    area: TextBox,
) -> impl Iterator<Item = crate::PlacedLine> + use<> {
    use crate::{Alignment, PlacedLine, Rect, vdt::LineRole};
    let pad = area.padding;
    let width = (bounds.width - pad.left - pad.right).max(0.);
    let align = area.align.or_else(|| v["align"].as_str());
    let top = area.top(v, bounds, rows.len() as f64 * leading);
    let align = match align {
        Some("start" | "justify") => Alignment::Start,
        Some("end") => Alignment::End,
        Some("left") => Alignment::Left,
        Some("right") => Alignment::Right,
        None if v.is_null() => Alignment::Left,
        _ => Alignment::Center,
    };
    rows.into_iter().enumerate().map(move |(i, row)| {
        let mut line = row.line;
        let l = Arc::make_mut(&mut line);
        let right = l.rtl != mirror;
        let space = (width - row.lead - area.width(l)).max(0.);
        l.alignment = pad.left + row.lead + align.offset(right, space);
        l.measure = width;
        l.baseline = baseline(l.writing.vertical(), leading);
        l.height = leading;
        let depth = i as f64 * leading;
        let rect = Rect::new(bounds.x, top + depth, l.natural, leading);
        if mirror {
            l.alignment = -l.alignment;
        }
        let role = if row.editable { LineRole::Body } else { LineRole::Generated };
        PlacedLine::new(projection.bounds(rect), line, role).at_row(top, depth)
    })
}

/// A measure that no line of a design fills, short enough for a vertical one.
const OPEN: f64 = 1e7;

pub(super) struct Row {
    pub line: Arc<Line>,
    pub editable: bool,
    /// Room left before the line, beside an initial.
    pub lead: f64,
}

fn mark(worker: &mut Composer, style: &ParagraphStyle, text: &str, width: f64) -> Result<Arc<Line>> {
    Label::default().row(worker, style, text, 0, width)
}
impl Label {
    pub(super) fn row(
        &self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        text: &str,
        at: usize,
        width: f64,
    ) -> Result<Arc<Line>> {
        self.measured(worker, style, text, at, width, None)
    }
    /// A row whose spaces share the room it leaves. Its last letter ends at
    /// the edge, and the tracking after it runs past.
    fn filled(
        &self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        text: &str,
        at: usize,
        width: f64,
    ) -> Result<Arc<Line>> {
        let line = self.row(worker, style, text, at, width)?;
        let spaces = text.matches(' ').count() as f64;
        let extra = (width + style.text.tracking - line.natural) / spaces.max(1.);
        if spaces == 0. || extra * spaces <= 0.01 {
            return Ok(line);
        }
        let mut wide = style.clone();
        wide.text.word_spacing += extra;
        let mut set = self.row(worker, &wide, text, at, OPEN)?;
        let row = Arc::make_mut(&mut set);
        let space = worker.word_space(style)?;
        (row.natural, row.space_ratio) = (line.natural, Some((space + extra) / space));
        Ok(set)
    }
    pub(super) fn fit(
        &mut self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        width: f64,
        overflow: &str,
    ) -> Result<(Arc<Line>, bool)> {
        let line = self.row(worker, style, &self.text, 0, width)?;
        let area = TextBox { tracking: style.text.tracking, ..Default::default() };
        let excess = area.width(&line) - width;
        let cut = excess > 1e-6;
        if cut && overflow.starts_with("ellipsis") {
            shorten(self, overflow, width, style, worker)?;
            return Ok((self.row(worker, style, &self.text, 0, width)?, true));
        }
        // A fraction of a pixel over the edge is no loss.
        let lost = overflow == "clip" && excess > 0.5;
        Ok((line, lost))
    }
    fn measured(
        &self,
        worker: &mut Composer,
        style: &ParagraphStyle,
        text: &str,
        at: usize,
        width: f64,
        rows: Option<&mut Vec<std::ops::Range<usize>>>,
    ) -> Result<Arc<Line>> {
        // Vertical labels go through the ordinary vertical paragraph
        // shaper. Give the unbroken measure room for the entire candidate.
        let width = if text.contains('\u{e1a0}') {
            OPEN
        } else if style.writing.vertical() {
            width.max((text.len() + 1) as f64 * style.text.size * 3.)
        } else {
            width
        };
        if let Some(line) = worker.design_mark(&self.styled(text, at), style, width, rows)? {
            return Ok(line);
        }
        let height = style.text.leading;
        Ok(Arc::new(Line::spacer(style, 0., height, baseline(style.writing.vertical(), height))))
    }
}
fn breaking(c: char) -> bool {
    u16::try_from(c as u32).is_ok_and(postext_measure::rich::tokenize::is_breaking_space_u16)
}

fn boundary(s: &str, n: usize) -> bool {
    n == 0
        || n == s.len()
        || s[..n].ends_with(breaking)
        || s[n..].starts_with(breaking)
        || s[..n].ends_with(['-', '‐', '–', '—', '/'])
}

/// Work in grapheme boundaries even for a long URL. Test how much of
/// a word remains in UTF-16, as in the document interchange format.
fn cuts(s: &str, stops: &[usize], mut head: usize, mut tail: usize, middle: bool) -> (usize, usize) {
    let last = stops.len() - 1;
    let word = |at: usize| {
        let mut i = at;
        let mut j = at;
        while i > 0 && !boundary(s, stops[i]) {
            i -= 1;
        }
        while j < last && !boundary(s, stops[j]) {
            j += 1;
        }
        (i, j, s[stops[i]..stops[j]].chars().any(joins_letters))
    };
    let trim_left = |mut i: usize| {
        while i > 0
            && s[stops[i - 1]..stops[i]]
                .starts_with(|c: char| c.is_whitespace() || (!middle && ",;:-‐‑–—/([{«‹“‘„¿¡".contains(c)))
        {
            i -= 1;
        }
        i
    };
    let trim_right = |mut j: usize| {
        while j < last
            && s[stops[j]..stops[j + 1]]
                .starts_with(|c: char| c.is_whitespace() || (!middle && ",;:.!?…-‐‑–—/)]}»›”’".contains(c)))
        {
            j += 1;
        }
        j
    };
    if !boundary(s, stops[head]) {
        let (i, _, joining) = word(head);
        let before = trim_left(i);
        if joining || !middle && s[..stops[before]].utf16_len() * 2 >= s[..stops[head]].utf16_len() {
            head = before;
        }
    }
    if !boundary(s, stops[tail]) {
        let (_, j, joining) = word(tail);
        let after = trim_right(j);
        if joining || !middle && s[stops[after]..].utf16_len() * 2 >= s[stops[tail]..].utf16_len() {
            tail = after;
        }
    }
    (stops[trim_left(head)], stops[trim_right(tail)])
}

fn shorten(label: &mut Label, kind: &str, width: f64, style: &ParagraphStyle, worker: &mut Composer) -> Result<()> {
    // The advance of the candidate includes its gap to the mark.
    // The mark itself is the final letter.
    let area = TextBox { tracking: style.text.tracking, ..Default::default() };
    let ellipsis = area.width(mark(worker, style, "…", width)?.as_ref());
    if width < ellipsis {
        *label = Label::default();
        return Ok(());
    }
    let s = &label.text;
    let stops: Vec<_> = s.grapheme_indices(true).map(|p| p.0).chain([s.len()]).collect();
    let n = stops.len() - 1;
    let cut = |count: usize| match kind {
        "ellipsis-start" => (0, stops[n - count]),
        "ellipsis-middle" => (stops[count.div_ceil(2)], stops[n - count / 2]),
        _ => (stops[count], s.len()),
    };
    let mut lo = 0;
    let mut hi = n;
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let (i, j) = cut(mid);
        let candidate = format!("{}{}", &s[..i], &s[j..]);
        if mark(worker, style, &candidate, width)?.natural + ellipsis <= width { lo = mid } else { hi = mid - 1 }
    }
    let (head, tail) = match kind {
        "ellipsis-start" => (0, n - lo),
        "ellipsis-middle" => (lo.div_ceil(2), n - lo / 2),
        _ => (lo, n),
    };
    let (head, tail) = cuts(s, &stops, head, tail, kind == "ellipsis-middle");
    label.keep(head, tail);
    Ok(())
}

pub(super) fn lines(
    mut label: Label,
    worker: &mut Composer,
    style: &ParagraphStyle,
    width: f64,
    overflow: &str,
) -> Result<(Vec<Row>, Option<Arc<CutText>>)> {
    let mut result = vec![];
    let mode = TextCut::read(overflow);
    let whole = mode.map(|_| label.text.clone());
    let mut shortened = false;
    let mut add = |mut arc: Arc<Line>, start: usize, src: &Label| {
        let line = Arc::make_mut(&mut arc);
        let editable = src.attach(line, start);
        result.push(Row { line: arc, editable, lead: 0. });
    };
    if overflow != "wrap" {
        if label.text.contains('\n') {
            let mut start = 0;
            for raw in label.text.split('\n') {
                let end = start + raw.utf16_len();
                let mut part = Label {
                    text: raw.to_owned(),
                    offsets: label.offsets[start..end].to_vec(),
                    faces: label.faces.get(start..end.min(label.faces.len())).unwrap_or_default().to_vec(),
                    ..Default::default()
                };
                let (line, cut) = part.fit(worker, style, width, overflow)?;
                add(line, 0, &part);
                shortened |= cut;
                start = end + 1;
            }
        } else {
            let (line, cut) = label.fit(worker, style, width, overflow)?;
            add(line, 0, &label);
            shortened = cut;
        }
    } else {
        let mut at = 0;
        let mut rows = vec![];
        for paragraph in label.text.split('\n') {
            rows.clear();
            if style.cjk["plainDesignText"] != true
                && crate::paragraph::cjk::design_cells(paragraph, style.writing.vertical())
            {
                let shaped = label.styled(paragraph, at);
                let paragraph = worker.short(&shaped, style, width)?;
                for part in paragraph.lines.iter() {
                    // Cell glyphs are already positioned in the entire
                    // paragraph, including its punctuation compression.
                    add(part.clone(), at, &label);
                }
                at += shaped.units() + 1;
                continue;
            }
            let full = label.measured(worker, style, paragraph.trim_end(), at, width, Some(&mut rows))?;
            if full.natural <= width || paragraph.trim().is_empty() {
                add(full, at, &label);
            } else if !rows.is_empty() {
                let mut rest = paragraph;
                let mut prior = 0;
                for r in &rows {
                    let begin = crate::source::byte_of(rest, r.start - prior).ok_or(crate::Error::InvalidPosition)?;
                    let end = crate::source::byte_of(rest, r.end - prior).ok_or(crate::Error::InvalidPosition)?;
                    let line = label.row(worker, style, rest[begin..end].trim_end(), at + r.start, width)?;
                    add(line, at + r.start, &label);
                    rest = &rest[end..];
                    prior = r.end;
                }
            } else {
                for (start, text, divided) in label.cut(worker, style, paragraph.trim_end(), at, |_| width, false)? {
                    let mut line = label.row(worker, style, text.trim_end(), at + start, width)?;
                    if divided.is_some() {
                        Arc::make_mut(&mut line).word_divided = divided;
                    }
                    add(line, at + start, &label);
                }
            }
            at += paragraph.utf16_len() + 1;
        }
    }
    let cut = mode.zip(whole).filter(|_| shortened);
    Ok((result, cut.map(|(mode, text)| Arc::new(CutText { text: text.into(), mode }))))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn trim(text: &str, i: usize, j: usize, middle: bool) -> String {
        let stops: Vec<_> = text.grapheme_indices(true).map(|p| p.0).chain([text.len()]).collect();
        let (a, b) = cuts(text, &stops, i, j, middle);
        format!("{}…{}", &text[..a], &text[b..])
    }
    #[test]
    fn middle_keeps_both_partial_words_but_respects_clusters_and_joining_letters() {
        assert_eq!(trim("The meeting of the two rivers above our town", 13, 32, true), "The meeting o…ove our town");
        assert_eq!(trim("A e\u{301}👩🏿‍🔬two", 3, 4, true), "A e\u{301}…two");
        assert_eq!(trim("Start كلمة end", 8, 9, true), "Start…end");
        assert_eq!(trim("A long title: (end)", 15, 19, false), "A long title…");
        assert_eq!(trim("MS‑DOS title", 4, 12, false), "MS‑D…");
    }
}
