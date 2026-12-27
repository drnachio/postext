//! A design text whose lines differ in width: a letter beside its first
//! lines, justified lines, or a set-in line at the head of a paragraph.
use super::{Label, Row};
use crate::utf16::Utf16 as _;
use crate::{Alignment, Composer, Error, Measures, ParagraphStyle, Result, source::byte_of, style::dim};
use serde_json::Value;
use std::sync::Arc;

/// Share of the type size taken by capitals, for the default size of
/// an initial. The cap height of its face is not consulted.
const CAPITALS: f64 = 0.72;

pub(in crate::layout) struct Wrapped<'a> {
    initial: &'a Value,
    justify: bool,
    align: Option<&'a str>,
    indent: f64,
}

/// The letter on its own, and the line of the text it stands on.
pub(in crate::layout) struct Initial {
    pub row: Row,
    pub line: usize,
}

impl<'a> Wrapped<'a> {
    pub fn read(v: &'a Value, style: &ParagraphStyle) -> Option<Self> {
        let initial = &v["dropCap"];
        let wraps = initial.is_object() || v["overflow"].as_str().unwrap_or("wrap") == "wrap";
        let justify = v["align"] == "justify" && wraps;
        let indent = dim(&v["paragraphIndent"], style.dpi, style.text.size, 0.).max(0.);
        (justify || initial.is_object() || indent > 0. && wraps).then_some(Self {
            initial,
            justify,
            align: v["align"].as_str(),
            indent,
        })
    }

    /// Type of the letter: upright, in its own face, weight and color,
    /// so large that its top meets the capitals of the first line.
    fn letter(&self, style: &ParagraphStyle, page: &crate::style::PageStyle, lines: usize) -> Result<ParagraphStyle> {
        let mut letter = style.overlay(self.initial, page)?;
        let text = &mut letter.text;
        if self.initial["fontSize"].is_null() {
            text.size = style.text.size + (lines - 1) as f64 * style.text.leading / CAPITALS;
        }
        text.italic = false;
        text.tracking = 0.;
        text.leading = text.size * 1.2;
        letter.align = Alignment::Left;
        Ok(letter)
    }

    /// Nothing when the text has neither a letter that can be set apart
    /// nor a second paragraph, and no line is stretched.
    pub fn lines(
        &self,
        label: &Label,
        worker: &mut Composer,
        style: &ParagraphStyle,
        page: &crate::style::PageStyle,
        width: f64,
    ) -> Result<Option<(Vec<Row>, Option<Initial>)>> {
        let mut paragraphs = Vec::new();
        let mut at = 0;
        for raw in label.text.split('\n') {
            let text = raw.trim();
            if !text.is_empty() {
                paragraphs.push((text, at + raw[..raw.len() - raw.trim_start().len()].utf16_len()));
            }
            at += raw.utf16_len() + 1;
        }
        let mut initial = None;
        let mut room = 0.;
        let mut beside = 0;
        if self.initial.is_object()
            && let Some((text, at)) = paragraphs.first_mut()
            && let Some(first) = text.chars().next()
            && text.len() > first.len_utf8()
            && !postext_measure::rich::tokenize::joins_next(text)
        {
            beside = self.initial["lines"].as_f64().unwrap_or(2.).round().clamp(1., 1000.) as usize;
            let face = self.letter(style, page, beside)?;
            let mark = Label {
                text: first.into(),
                offsets: label.offsets[*at..*at + first.len_utf16()].into(),
                ..Default::default()
            };
            let mut line = mark.row(worker, &face, &mark.text, 0, super::OPEN)?;
            let editable = mark.attach(Arc::make_mut(&mut line), 0);
            room = line.natural + dim(&self.initial["gap"], style.dpi, style.text.size, 0.).max(0.);
            initial = Some(Initial { row: Row { line, editable, lead: 0. }, line: beside });
            let rest = text[first.len_utf8()..].trim_start();
            *at += text[..text.len() - rest.len()].utf16_len();
            *text = rest;
        }
        if initial.is_none() && !self.justify && paragraphs.len() < 2 {
            return Ok(None);
        }
        let (hyphenate, mut style) = (style.hyphenate, style.clone());
        // Only a stretched line is filled with part of the next word.
        style.hyphenate &= self.justify;
        if self.justify {
            style.align = Alignment::Justify;
        }
        let spaced = matches!(self.align, Some("left" | "start"));
        let mut rows = Vec::new();
        let mut indents = Vec::new();
        for (n, &(text, at)) in paragraphs.iter().enumerate() {
            indents.clear();
            if n == 0 {
                indents.resize(beside, room);
            } else {
                indents.push(self.indent);
            }
            indents.push(0.);
            let lead = |i: usize| indents[i.min(indents.len() - 1)];
            let room = |i: usize| (width - lead(i)).max(1.);
            let cut = if style.cjk["plainDesignText"] != true
                && crate::paragraph::cjk::design_cells(text, style.writing.vertical())
            {
                None
            } else {
                let cutting = ParagraphStyle { hyphenate, ..style.clone() };
                Some(label.cut(worker, &cutting, text, at, room, self.justify && hyphenate)?)
            };
            if let Some(cut) = cut {
                let last = cut.len().saturating_sub(1);
                for (i, (start, row, divided)) in cut.into_iter().enumerate() {
                    let trimmed = row.trim_end();
                    let mut line = if self.justify && i < last {
                        label.filled(worker, &style, trimmed, at + start, room(i))?
                    } else {
                        label.row(worker, &style, trimmed, at + start, room(i))?
                    };
                    // A line set from the left ends in the space that parts
                    // it from the next one, so that copied words stay apart.
                    if spaced && !self.justify && i < last && trimmed.len() < row.len() {
                        let set = label.row(worker, &style, &row, at + start, room(i))?;
                        if set.natural <= room(i) {
                            line = set;
                        }
                    }
                    let editable = {
                        let line = Arc::make_mut(&mut line);
                        line.word_divided = divided.or(line.word_divided);
                        label.attach(line, at + start)
                    };
                    rows.push(Row { line, editable, lead: lead(i) });
                }
                continue;
            }
            let widths = vec![width; indents.len()];
            let shaped = label.styled(text, at);
            let measures = Measures { widths: &widths, indents: &indents, ..Measures::uniform(&width) };
            for (i, line) in worker.text(&shaped, shaped.units(), &style, &measures)?.lines.iter().enumerate() {
                let mut line = line.clone();
                let lead = indents[i.min(indents.len() - 1)];
                let mut start = 0;
                // A line set from the left ends in the space that parts
                // it from the next one, so that copied words stay apart.
                if spaced && !line.last && !line.hyphenated {
                    let from = byte_of(text, line.plain.start).ok_or(Error::InvalidPosition)?;
                    let end = byte_of(text, line.plain.end).ok_or(Error::InvalidPosition)?;
                    let end = text.len() - text[end..].trim_start().len();
                    let set = label.row(worker, &style, &text[from..end], at + line.plain.start, width)?;
                    if set.natural <= width - lead {
                        start = line.plain.start;
                        line = set;
                    }
                }
                let editable = label.attach(Arc::make_mut(&mut line), at + start);
                rows.push(Row { line, editable, lead });
            }
        }
        if let Some(initial) = &mut initial {
            initial.line = initial.line.min(rows.len()).max(1) - 1;
        }
        Ok(Some((rows, initial)))
    }
}
