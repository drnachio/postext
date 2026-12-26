//! Inline examples share a border across the words selected for one
//! line. Keep real text in the line solver and reuse the shaped runs in
//! the VDT. No replacement character stands in for a string of letters.
mod place;
use crate::utf16::Utf16 as _;
pub(super) use place::Placement;
mod shape;

use super::{Chip, Composer, Input, Line};
use crate::{Inline, ParagraphStyle, Rect, Result, Transform, markup::Text};
use postext_measure::rich::InlineWord;
use std::ops::Range;
use std::sync::Arc;

/// One visible portion of a backtick span, in the line's coordinates.
/// Its letters are ordinary glyphs in the enclosing [Line]. Only the
/// background and outline belong to the box.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeBox {
    /// UTF-8 bytes in the logical line, without the backticks.
    pub text: Range<usize>,
    /// Glyph runs in visual order, including fixed code spaces.
    pub runs: Range<usize>,
    /// Measured prefix in logical reading order, before justification
    /// and reordering. The first segment on a line starts at zero.
    pub natural_start: f64,
    /// Painted offset from the aligned line origin along its advance axis.
    pub start: f64,
    /// Local border, padding and paint. The separate chip label is empty.
    pub frame: Arc<Chip>,
    /// From the local rectangle into line coordinates before alignment.
    pub transform: Transform,
}
impl CodeBox {
    /// Border bounds before the line and fragment transforms.
    pub fn bounds(&self) -> Rect {
        self.transform.bounds(self.frame.bounds())
    }
}
impl Line {
    /// Index into [Self::code_boxes] for a glyph run of this line.
    /// The ranges follow paint order, including for right-to-left labels.
    pub fn code_index(&self, run: &crate::GlyphRun) -> Option<usize> {
        let boxes = self.code_boxes();
        if boxes.is_empty() || run.glyphs.is_empty() {
            return None;
        }
        let glyph = run.glyphs.start;
        let i = boxes.partition_point(|b| self.runs.get(b.runs.end).is_some_and(|next| next.glyphs.start <= glyph));
        let b = boxes.get(i)?;
        let first = self.runs[b.runs.clone()].first()?;
        (first.glyphs.start <= glyph).then_some(i)
    }

    /// Text of a code box in the 1.x exchange format. An unbroken
    /// soft hyphen is omitted from the label, but is still part of the
    /// measured word and consumes a source position. For selection,
    /// use [CodeBox::text] with [Line::text] instead.
    pub fn exchange_code_text(&self, index: usize) -> Option<std::borrow::Cow<'_, str>> {
        let text = self.text.get(self.code_boxes().get(index)?.text.clone())?;
        Some(if text.contains('\u{ad}') {
            std::borrow::Cow::Owned(text.replace('\u{ad}', ""))
        } else {
            std::borrow::Cow::Borrowed(text)
        })
    }

    /// Inline code decorations in visual order. A wrapped example has
    /// an independent border on each line. Read its text via [CodeBox::text].
    pub fn code_boxes(&self) -> &[CodeBox] {
        self.code.as_deref().map_or(&[], Vec::as_slice)
    }
}

struct Part {
    // Measured advance, independent of the face used to paint a gap.
    width: f64,
    at: usize,
    byte: usize,
    line: Arc<Line>,
}
struct Label {
    parts: Vec<Part>,
    words: Vec<InlineWord>,
    frame: Arc<Chip>,
}
pub(super) struct Example {
    pub(super) units: Range<usize>,
    span: usize,
    label: Arc<Label>,
}

fn border(mut frame: Chip, width: f64) -> Arc<Chip> {
    frame.width = width;
    frame.radius = frame.radius.min(width * 0.5);
    frame.paths =
        crate::paint::FramePaths::new(frame.bounds(), frame.radius, frame.border, frame.background, frame.stroke);
    Arc::new(frame)
}

impl Composer {
    pub(super) fn examples(&mut self, text: &Text, style: &ParagraphStyle) -> Result<Vec<Example>> {
        let Some(config) = style.inline_code.as_deref() else { return Ok(vec![]) };
        if !text.spans.iter().any(|s| matches!(s.role, Inline::Code)) {
            return Ok(vec![]);
        }
        let mut values = vec![];
        let mut cache = std::collections::BTreeMap::<_, Arc<Label>>::new();
        for (span, (s, raw)) in text.runs().enumerate() {
            if !matches!(s.role, Inline::Code) || raw.is_empty() {
                continue;
            }
            // A forced break starts a new line with two fresh edges.
            let mut start = s.range.start;
            for literal in raw.split(['\n', '\u{2028}', '\u{2029}']) {
                let end = start + literal.utf16_len();
                if start < end {
                    let key = (literal, s.marks.bold, s.marks.italic, s.marks.small_caps);
                    let label = match cache.entry(key) {
                        std::collections::btree_map::Entry::Occupied(e) => e.get().clone(),
                        std::collections::btree_map::Entry::Vacant(e) => {
                            // The paragraph projects uppercase before deciding breaks.
                            // Shape the same spelling, including byte-length changes.
                            let upper;
                            let word = if style.uppercase {
                                upper = super::capitals::capitalized(literal)?;
                                &upper
                            } else {
                                literal
                            };
                            let shaped = shape::label(self, style, config, word, &s.marks)?;
                            e.insert(Arc::new(shaped)).clone()
                        }
                    };
                    values.push(Example { units: start..end, span, label });
                }
                start = end + 1;
            }
        }
        Ok(values)
    }
}

impl Example {
    pub(super) fn spacing(
        &self,
        range: Range<usize>,
        c: &postext_measure::CjkCompositionCfg,
    ) -> postext_measure::cjk::LabelSpacing {
        use unicode_segmentation::UnicodeSegmentation;
        let begin = range.start - self.units.start;
        let end = range.end - self.units.start;
        let parts = &self.label.parts;
        let selected = &parts[parts.partition_point(|p| p.at < begin)..parts.partition_point(|p| p.at < end)];
        let letters = selected.iter().flat_map(|p| p.line.text.graphemes(true));
        postext_measure::cjk::LabelSpacing::new(range.start as u32, letters, c)
    }

    pub(super) fn words(&self) -> impl Iterator<Item = (Range<usize>, f64)> + '_ {
        self.label.words.iter().map(|word| {
            let at = self.units.start + word.start as usize;
            (at..at + word.len as usize, word.width)
        })
    }
}

impl Input {
    // At the start of a second or later code word, recover the original
    // gap less the two frame edges that disappear on a shared line.
    pub(super) fn code_join(&self, at: usize) -> Option<f64> {
        if self.inline.len() <= self.code.len() {
            return None;
        }
        let i = self.inline.binary_search_by_key(&(at as u32), |word| word.start).ok()?;
        self.inline[i.checked_sub(1)?].join
    }

    pub(super) fn set_code(&mut self, values: &[Example]) {
        if values.is_empty() || self.units.is_empty() {
            return;
        }
        let first = self.map[0] as usize;
        let last = *self.map.last().unwrap() as usize;
        for value in &values[values.partition_point(|s| s.units.end <= first)..] {
            if value.units.start >= last {
                break;
            }
            let start = self.unit(value.units.start);
            let end = self.map.partition_point(|&v| (v as usize) < value.units.end);
            if start >= end || end > self.units.len() || end - start != value.units.len() {
                continue;
            }
            let label = &value.label;
            self.inline.extend(label.words.iter().map(|word| InlineWord { start: start as u32 + word.start, ..*word }));
            self.advances.push((start as u32, label.frame.width));
            self.code.push(Example { units: start..end, span: value.span, label: label.clone() });
        }
        if self.code.is_empty() {
            return;
        }
        self.advances.sort_unstable_by_key(|v| v.0);
        let examples = &self.code;
        self.breaks.retain(|p| {
            let at = p.at as usize;
            examples.get(examples.partition_point(|s| s.units.end <= at)).is_none_or(|s| at <= s.units.start)
        });
    }
    // A wrapped code span contributes one border on each line it crosses.
    // Avoid the minimum growth of four boxes on a line with a single label.
    pub(super) fn code_count(&self, units: Range<usize>) -> usize {
        let start = self.code.partition_point(|s| s.units.end <= units.start);
        self.code[start..].partition_point(|s| s.units.start < units.end)
    }

    pub(super) fn example(&self, at: usize) -> Option<&Example> {
        self.code.get(self.code.partition_point(|s| s.units.end <= at)).filter(|s| s.units.contains(&at))
    }
    pub(super) fn code_width(&self, units: &Range<usize>) -> Option<f64> {
        let ex = self.example(units.start)?;
        (ex.units == *units).then_some(ex.label.frame.width)
    }
}

/// Gives the words of framed code the lines and bands of their passage.
pub(super) fn decorate(
    fonts: &crate::FontLibrary,
    ctx: &super::ink::Context<'_>,
    runs: &mut [crate::GlyphRun],
    boxes: &[CodeBox],
) {
    for run in boxes.iter().flat_map(|b| b.runs.clone()) {
        let run = &mut runs[run];
        let Some(span) = run.span.map(|i| i as usize) else { continue };
        run.decor = super::decor::Seat {
            plain: ctx.text.spans[span].range.clone(),
            font: run.font,
            span: Some(span),
            shift: 0.,
            trail: 0.,
            hyphen: 0.,
            ruled: run.underline || run.strike,
        }
        .decor(fonts, ctx);
    }
}
