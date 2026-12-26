//! List items written inside a table cell. The marker is printed as it was
//! typed. The words hang from it, at the gap of the unordered lists.
use super::{
    Composer, Line, Measures, Paragraph, Setting,
    kept::{Key, Kind},
    verse::{Assembly, Frame, paragraph},
};
use crate::utf16::Utf16 as _;
use crate::{
    Error, ParagraphStyle, Result,
    markup::{Fragment, Inline, Text},
};
use std::sync::Arc;

/// Items nest up to this level.
const DEEPEST: usize = 5;
/// How far right of a marker another has to stand to nest under it.
const STEP: usize = 2;

const MARKS: &str = "•·◦○▪‣-*–—";

/// The white space before a line of a cell that can open an item.
pub(crate) fn indent(line: &str) -> Option<usize> {
    let words = line.trim_start();
    words.starts_with(|c: char| c.is_ascii_digit() || MARKS.contains(c)).then_some(line.len() - words.len())
}

/// The mark that opens an item, in bytes of its paragraph.
struct Marker {
    indent: usize,
    mark: usize,
    words: usize,
}

impl Marker {
    fn read(text: &Text) -> Option<Self> {
        // Another run of text starts another word: emphasis cannot be part
        // of the mark, nor stand between it and its words.
        let (first, raw) = text.runs().next()?;
        if first.range.start != 0 || !matches!(first.role, Inline::Text | Inline::Link(_)) {
            return None;
        }
        let body = raw.trim_start();
        let digits = body.bytes().take_while(u8::is_ascii_digit).count();
        let mark = if (1..=3).contains(&digits) {
            body[digits..].starts_with(['.', ')']).then_some(digits + 1)?
        } else {
            body.chars().next().filter(|c| MARKS.contains(*c))?.len_utf8()
        };
        let rest = &body[mark..];
        let words = rest.trim_start();
        let gap = rest.len() - words.len();
        let indent = raw.len() - body.len();
        (gap > 0 && !words.is_empty()).then_some(Self { indent, mark, words: indent + mark + gap })
    }

    /// The column where the mark stands. Tabs stop at every fourth.
    fn column(&self, text: &str) -> usize {
        text[..self.indent].chars().fold(0, |at, c| if c == '\t' { at + 4 - at % 4 } else { at + 1 })
    }
}

impl Composer {
    /// The text of a cell. `gap` is the space between a mark and its words.
    pub(crate) fn cell(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        gap: f64,
    ) -> Result<Paragraph> {
        self.keep(Key {
            text,
            length,
            style,
            measures: &Measures::uniform(&width),
            kind: Kind::Cell(gap),
            more: [None; 2],
        })
    }
    pub(super) fn set_cell(
        &mut self,
        text: &Text,
        length: usize,
        style: &ParagraphStyle,
        width: f64,
        gap: f64,
    ) -> Result<Paragraph> {
        let rows = |text: &Text| {
            let mut rows = text.fragments('\n');
            if text.value.contains('\u{2028}') {
                rows = rows
                    .iter()
                    .flat_map(|row| {
                        row.text.fragments('\u{2028}').into_iter().map(|mut part| {
                            part.start += row.start;
                            part.spans += row.spans;
                            part
                        })
                    })
                    .collect();
            }
            rows
        };
        let opens =
            |line: &str| line.trim_start().starts_with(|c: char| c.is_ascii_digit() || "•·◦○▪‣-*–—".contains(c));
        let rows = if text.value.split(['\n', '\u{2028}']).any(opens) { rows(text) } else { vec![] };
        let marks: Vec<_> = rows.iter().map(|row| Marker::read(&row.text)).collect();
        if marks.iter().all(Option::is_none) {
            return self.text(text, length, style, &Measures::uniform(&width));
        }
        let frame = Frame::new(style, width);
        let mut open: Vec<usize> = vec![];
        let (mut lines, mut substituted) = (vec![], false);
        let whole = (text, length);
        for (row, mark) in rows.iter().zip(&marks) {
            let value = &row.text.value;
            if value.chars().all(|c| c.is_whitespace() && c != '\u{a0}') {
                continue;
            }
            let Some(mark) = mark else {
                open.clear();
                let p = self.piece(whole, row, style, width)?;
                substituted |= p.substituted;
                lines.extend(p.lines.iter().cloned());
                continue;
            };
            let column = mark.column(value);
            while open.last().is_some_and(|&above| column < above + STEP) {
                open.pop();
            }
            open.push(column);
            let sign = &value[mark.indent..mark.indent + mark.mark];
            let sign = self.plain(sign, style, 1e7)?;
            let sign = sign.lines.first().ok_or_else(|| Error::Layout("a list mark has no line".into()))?;
            let hang = sign.advance + gap;
            let level = (open.len().min(DEEPEST) - 1) as f64 * hang;
            let skip = value[..mark.words].utf16_len();
            let (rest, spans) = row.text.remainder(skip)?;
            let words = Fragment { text: rest, start: row.start + skip, spans: row.spans + spans };
            let p = self.piece(whole, &words, style, (width - level - hang).max(1.))?;
            substituted |= p.substituted;
            for (n, line) in p.lines.iter().enumerate() {
                let mut line = Line::clone(line);
                line.alignment = 0.;
                if n == 0 {
                    let at = row.start + value[..mark.indent].utf16_len();
                    line.plain.start = at;
                    line.source.start = text.original(at).ok_or(Error::InvalidPosition)?;
                    let space = &value[mark.indent + mark.mark..mark.words];
                    joined(sign, &mut line, space, hang, frame.rtl);
                    frame.place(&mut line, level);
                } else {
                    frame.place(&mut line, level + hang);
                }
                line.last = n + 1 == p.lines.len();
                lines.push(Arc::new(line));
            }
        }
        Ok(paragraph(lines, substituted))
    }

    fn piece(
        &mut self,
        whole: (&Text, usize),
        part: &Fragment,
        style: &ParagraphStyle,
        width: f64,
    ) -> Result<Paragraph> {
        self.cut(whole, part, style, &Measures::uniform(&width), Setting::Normal { split_words: true, label: None })?
            .ok_or_else(|| Error::Layout("a paragraph of a cell cannot be set".into()))
    }
}

/// Print `sign` before the words of `line`, which stand `hang` after it.
fn joined(sign: &Line, line: &mut Line, space: &str, hang: f64, rtl: bool) {
    let total = hang + line.advance;
    let x = |start: f64, width: f64| if rtl { total - start - width } else { start };
    let mut all = Assembly::new(line.baseline);
    all.append(sign, x(0., sign.advance), false);
    all.gap(space, x(sign.advance, hang - sign.advance), hang - sign.advance, sign.runs.first(), rtl);
    all.append(line, x(hang, line.advance), false);
    line.cuts = None;
    all.finish(line, total);
}
