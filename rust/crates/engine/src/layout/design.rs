//! Text in positioned design slots. Keep generated prefixes out of
//! the editable clusters even when they share the title's font run.
use crate::{Composer, Line, ParagraphStyle, Result};
use postext_measure::rich::tokenize::joins_letters;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

mod division;
pub(super) use division::Division;

const GENERATED: u32 = u32::MAX;

#[derive(Default)]
pub(super) struct Label {
    pub text: String,
    pub leader: Option<usize>,
    // Temporary, local UTF-16 projection while the label is being laid
    // out. The VDT retains only the final glyph and line intervals.
    offsets: Vec<u32>,
}
impl Label {
    pub fn literal(&mut self, s: &str) {
        self.text.push_str(s);
        self.offsets.resize(self.offsets.len() + s.encode_utf16().count(), GENERATED);
    }
    pub fn title(&mut self, raw: &str, unit: usize) {
        crate::markup::part::pieces(raw, unit, |text, start, gap| {
            self.authored(text, start);
            if gap.is_some() {
                self.literal("\n");
            }
        });
    }
    fn authored(&mut self, s: &str, start: usize) {
        self.text.push_str(s);
        self.offsets.extend(s.encode_utf16().enumerate().map(|(i, _)| (i + start) as u32));
    }

    fn keep(&mut self, head: usize, tail: usize) {
        let s = &self.text;
        let a = s[..head].encode_utf16().count();
        let b = self.offsets.len() - s[tail..].encode_utf16().count();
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

/// Normalize paragraph settings that are shared by independent design
/// elements. A label has its own leading, inset and line origins.
pub(super) fn configure(style: &mut ParagraphStyle, height: Option<f64>, writing: crate::WritingMode, hyphenate: bool) {
    style.text.leading = style.text.size * height.unwrap_or(1.2).clamp(0.1, 10.);
    style.align = crate::Alignment::Left;
    style.first_indent = 0.;
    style.indent = 0.;
    style.inset = 0.;
    style.end_inset = None;
    style.writing = writing;
    style.hyphenate = hyphenate;
    style.runt.0 = 0.;
    style.optimal = false;
    style.text.bold_color = style.text.color;
    style.text.italic_color = style.text.color;
}

pub(super) fn leading(v: &serde_json::Value, style: &ParagraphStyle) -> Option<f64> {
    let h = &v["lineHeight"];
    if h.is_object() {
        let size = style.text.size;
        Some(crate::style::dim(h, style.dpi, size, size * 1.2) / size)
    } else {
        h.as_f64().or_else(|| h.as_str()?.parse().ok())
    }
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
) -> impl Iterator<Item = crate::PlacedLine> + use<> {
    use crate::{PlacedLine, Rect, vdt::LineRole};
    let h = rows.len() as f64 * leading;
    let align = match v["align"].as_str() {
        Some("center") => 0.5,
        None if !v.is_null() => 0.5,
        Some("right" | "end") => 1.,
        _ => 0.,
    };
    let top = bounds.y
        + match v["verticalAlign"].as_str() {
            None | Some("middle" | "center") => (bounds.height - h) / 2.,
            Some("bottom") => bounds.height - h,
            _ => 0.,
        };
    rows.into_iter().enumerate().map(move |(i, row)| {
        let mut line = row.line;
        let l = Arc::make_mut(&mut line);
        l.alignment = (bounds.width - l.natural) * align;
        l.measure = bounds.width;
        l.baseline = leading * if l.writing.vertical() { 0.5 } else { 0.8 };
        l.height = leading;
        let rect = Rect::new(bounds.x, top + i as f64 * leading, l.natural, leading);
        if mirror {
            l.alignment = -l.alignment;
        }
        let role = if row.editable { LineRole::Body } else { LineRole::Generated };
        PlacedLine { bounds: projection.bounds(rect), line, role }
    })
}

pub(super) struct Row {
    pub line: Arc<Line>,
    pub editable: bool,
}

fn mark(worker: &mut Composer, style: &ParagraphStyle, text: &str, width: f64) -> Result<Arc<Line>> {
    // Vertical labels go through the ordinary vertical paragraph
    // shaper. Give the unbroken measure room for the entire candidate.
    let width =
        if style.writing.vertical() { width.max((text.len() + 1) as f64 * style.text.size * 3.) } else { width };
    if let Some(line) = worker.mark(text, style, width)? {
        return Ok(line);
    }
    let height = style.text.leading;
    Ok(Arc::new(Line::spacer(style, 0., height, height * 0.8)))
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
        if joining
            || !middle && s[..stops[before]].encode_utf16().count() * 2 >= s[..stops[head]].encode_utf16().count()
        {
            head = before;
        }
    }
    if !boundary(s, stops[tail]) {
        let (_, j, joining) = word(tail);
        let after = trim_right(j);
        if joining || !middle && s[stops[after]..].encode_utf16().count() * 2 >= s[stops[tail]..].encode_utf16().count()
        {
            tail = after;
        }
    }
    (stops[trim_left(head)], stops[trim_right(tail)])
}

fn shorten(label: &mut Label, kind: &str, width: f64, style: &ParagraphStyle, worker: &mut Composer) -> Result<()> {
    let ellipsis = mark(worker, style, "…", width)?.natural;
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
) -> Result<(Vec<Row>, bool)> {
    let mut result = vec![];
    let mut shortened = false;
    let mut add = |mut arc: Arc<Line>, start: usize, src: &Label| {
        let line = Arc::make_mut(&mut arc);
        let editable = src.attach(line, start);
        result.push(Row { line: arc, editable });
    };
    if overflow != "wrap" {
        let mut line = mark(worker, style, &label.text, width)?;
        if line.natural > width && overflow.starts_with("ellipsis") {
            shorten(&mut label, overflow, width, style, worker)?;
            shortened = true;
            line = mark(worker, style, &label.text, width)?;
        }
        add(line, 0, &label);
    } else {
        let mut at = 0;
        for paragraph in label.text.split('\n') {
            let full = mark(worker, style, paragraph.trim_end(), width)?;
            if full.natural <= width || paragraph.trim().is_empty() {
                add(full, at, &label);
            } else {
                // Reuse ordinary greedy shaping and hyphenation. A
                // design line drops the consumed separator at its end.
                for part in worker.plain(paragraph, style, width)?.lines.iter() {
                    let text = part.text.trim_end();
                    let line = mark(worker, style, text, width)?;
                    add(line, at + part.plain.start, &label);
                }
            }
            at += paragraph.encode_utf16().count() + 1;
        }
    }
    Ok((result, shortened))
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
