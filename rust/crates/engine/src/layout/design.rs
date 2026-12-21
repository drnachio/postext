//! Text in positioned design slots. Keep generated prefixes out of
//! the editable clusters even when they share the title's font run.
use crate::{Composer, Line, ParagraphStyle, Result};
use postext_measure::rich::tokenize::joins_letters;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

const GENERATED: u32 = u32::MAX;

#[derive(Default)]
pub(super) struct Label {
    pub text: String,
    // Temporary, local UTF-16 projection while the label is being laid
    // out. The VDT retains only the final glyph and line intervals.
    offsets: Vec<u32>,
}
impl Label {
    pub fn literal(&mut self, s: &str) {
        self.text.push_str(s);
        self.offsets.resize(self.offsets.len() + s.encode_utf16().count(), GENERATED);
    }
    pub fn title(&mut self, raw: &str, mut unit: usize) {
        let mut rest = raw;
        while let Some((head, tail)) = rest.split_once("\\\\") {
            self.authored(head.trim_end_matches([' ', '\t']), unit);
            self.literal("\n");
            let next = tail.trim_start_matches([' ', '\t']);
            unit += head.encode_utf16().count() + 2 + tail.len() - next.len();
            rest = next;
        }
        self.authored(rest, unit);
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

fn boundary(s: &str, n: usize) -> bool {
    n == 0
        || n == s.len()
        || s[..n].ends_with(char::is_whitespace)
        || s[n..].starts_with(char::is_whitespace)
        || s[..n].ends_with(['-', '–', '—', '/'])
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
    let (mut i, mut j) = cut(lo);
    if !boundary(s, i) {
        let before = stops.iter().copied().take_while(|&x| x < i).filter(|&x| boundary(s, x)).last().unwrap_or(0);
        if before * 2 >= i || s[before..i].chars().any(joins_letters) {
            i = before;
        }
    }
    if !boundary(s, j) {
        let after = stops.iter().copied().find(|&x| x > j && boundary(s, x)).unwrap_or(s.len());
        if (s.len() - after) * 2 >= s.len() - j || s[j..after].chars().any(joins_letters) {
            j = after;
        }
    }
    let drop = |c: char| c.is_whitespace() || matches!(c, '-' | '–' | '—' | '/' | ',' | ';' | ':');
    let head = s[..i].trim_end_matches(drop).len();
    let tail = s.len() - s[j..].trim_start_matches(drop).len();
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
