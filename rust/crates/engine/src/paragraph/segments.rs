//! The measured word intervals are independent of OpenType clusters.
use super::{GlyphRun, Line};
use std::ops::Range;

/// One measured interval of a line, in the same inline units as its run.
/// A discretionary joint can lie inside a ligature. Always draw the glyphs
/// of the complete run once, even when it contributes several intervals.
#[derive(Clone, Debug)]
pub struct MeasuredSegment<'a> {
    /// First contributing run. Inspect [Self::runs] for all fallback faces.
    pub run: &'a GlyphRun,
    /// All runs contributing to this interval, in visual order. A glyph
    /// at a measured boundary can be shared by adjacent intervals.
    pub runs: &'a [GlyphRun],
    /// UTF-8 bytes within the logical line, including any visible hyphen.
    pub bytes: Range<usize>,
    /// Borrowed substring from the line.
    pub text: &'a str,
    /// Distance from the aligned start of the line.
    pub start: f64,
    /// Measured inline extent, including any tracking.
    pub advance: f64,
}

impl<'a> MeasuredSegment<'a> {
    /// Spelling used for shaping after case conversion. The returned
    /// text can have a different UTF-8 length. Use [Self::bytes] with
    /// the original [Line::text] for hit testing.
    pub fn cased_text(&self) -> std::borrow::Cow<'a, str> {
        if self.run.small_caps { super::capitals::cased(self.text) } else { std::borrow::Cow::Borrowed(self.text) }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Cut {
    pub(super) byte: usize,
    before: f64,
}

// Breaker offsets count UTF-16 units from the start of the word.
// Convert all its joints in a single pass through the display string.
pub(super) fn record(out: &mut Vec<Cut>, start: usize, text: &str, cuts: &[(usize, f64)]) {
    let mut chars = text.char_indices();
    let mut units = 0;
    for &(until, before) in cuts {
        for (i, c) in chars.by_ref() {
            units += c.len_utf16();
            if units >= until {
                if units == until {
                    out.push(Cut { byte: start + i + c.len_utf8(), before });
                }
                break;
            }
        }
    }
}

impl Line {
    /// Borrow measured segments in visual run order without allocating.
    ///
    /// Unused joints in a horizontal left-to-right word can yield several
    /// intervals within one shaped run. Conversely, an ideographic space
    /// can use a separate face in the same interval. Use glyph clusters,
    /// source ranges and caret positions for editing. Draw each run once.
    pub fn segments(&self) -> impl Iterator<Item = MeasuredSegment<'_>> + '_ {
        self.segments_in(&self.runs)
    }

    /// Reuse the breaker's intervals when a consumer would otherwise
    /// derive a word's width from glyphs. A cut may cross a ligature.
    pub(crate) fn subdivision<'a>(
        &'a self,
        run: &'a GlyphRun,
    ) -> Option<impl Iterator<Item = MeasuredSegment<'a>> + 'a> {
        let cuts = self.cuts.as_deref()?;
        let first = cuts.partition_point(|cut| cut.byte <= run.text.start);
        if run.continuation || cuts.get(first)?.byte >= run.text.end {
            return None;
        }
        Some(self.segments_in(std::slice::from_ref(run)))
    }

    /// Measured face intervals in one [Line::code_boxes] entry, in paint
    /// order. A script change can split shaping even when the face and
    /// direction stay the same. Inspect [MeasuredSegment::runs] for each
    /// shaped run. An out-of-range index yields an empty iterator.
    pub fn code_segments(&self, index: usize) -> impl Iterator<Item = MeasuredSegment<'_>> + '_ {
        let runs = self.code_boxes().get(index).and_then(|c| self.runs.get(c.runs.clone()));
        self.segments_in(runs.unwrap_or_default())
    }

    fn segments_in<'a>(&'a self, runs: &'a [GlyphRun]) -> impl Iterator<Item = MeasuredSegment<'a>> + 'a {
        let all = self.cuts.as_deref().unwrap_or_default();
        runs.chunk_by(|prev, next| {
            next.continuation
                && prev.text.end == next.text.start
                && prev.span == next.span
                && prev.link_span == next.link_span
        })
        .flat_map(move |runs| {
            let run = &runs[0];
            let last = &runs[runs.len() - 1];
            let mut start = run.text.start;
            let mut before = 0.;
            let first = all.partition_point(|c| c.byte <= start);
            let advance = if runs.len() == 1 { run.advance } else { last.start - run.start + last.advance };
            let final_edge = Cut { byte: last.text.end, before: advance };
            all[first..]
                .iter()
                .copied()
                .take_while(move |c| c.byte < last.text.end)
                .chain(std::iter::once(final_edge))
                .filter_map(move |cut| {
                    let bytes = start..cut.byte;
                    let shared = if runs.len() == 1 || bytes.is_empty() {
                        runs
                    } else {
                        let lo = runs.partition_point(|r| r.text.end <= bytes.start);
                        let hi = runs.partition_point(|r| r.text.start < bytes.end);
                        runs.get(lo..hi)?
                    };
                    let segment = MeasuredSegment {
                        run: shared.first()?,
                        runs: shared,
                        text: self.text.get(bytes.clone())?,
                        bytes,
                        start: run.start + before,
                        advance: cut.before - before,
                    };
                    start = cut.byte;
                    before = cut.before;
                    Some(segment)
                })
        })
    }
}
