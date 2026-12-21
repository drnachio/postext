//! The measured word intervals are independent of OpenType clusters.
use super::{GlyphRun, Line};
use std::ops::Range;

/// One measured interval of a line, in the same inline units as its run.
/// A discretionary joint can lie inside a ligature. Always draw the glyphs
/// of the complete run once, even when it contributes several intervals.
#[derive(Clone, Debug)]
pub struct MeasuredSegment<'a> {
    /// Shaped run. It owns the font, style, glyph range and hyperlink.
    pub run: &'a GlyphRun,
    /// UTF-8 bytes within the logical line, including any visible hyphen.
    pub bytes: Range<usize>,
    /// Borrowed substring from the line.
    pub text: &'a str,
    /// Distance from the aligned start of the line.
    pub start: f64,
    /// Measured inline extent, including any tracking.
    pub advance: f64,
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
    /// The intervals cover each run's text and advance. Unused joints in
    /// a horizontal left-to-right word can yield several segments within
    /// one shaped run. For mixed faces and other directions the native
    /// run boundaries are authoritative. Use glyph clusters, source ranges
    /// and caret positions for editing. A segment is not a glyph slice.
    pub fn segments(&self) -> impl Iterator<Item = MeasuredSegment<'_>> + '_ {
        let all = self.cuts.as_deref().unwrap_or_default();
        self.runs.iter().flat_map(move |run| {
            let mut start = run.text.start;
            let mut before = 0.;
            let first = all.partition_point(|c| c.byte <= start);
            let final_edge = Cut { byte: run.text.end, before: run.advance };
            all[first..]
                .iter()
                .copied()
                .take_while(move |c| c.byte < run.text.end)
                .chain(std::iter::once(final_edge))
                .filter_map(move |cut| {
                    let bytes = start..cut.byte;
                    let segment = MeasuredSegment {
                        run,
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
