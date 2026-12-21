//! Justify a line supplied by a native breaker with the same caches,
//! candidate selection and word measurements as a complete paragraph.
use super::{LineWork, SegWork, justify_lines_with_kashida};
use crate::rich::RichParagraphMeasurer;
use crate::word_measure::{FontSpec, WordMeasureCache};
use postext_shaping::ShaperRegistry;
use std::ops::Range;

/// A measured word or space. Indices are in the original UTF-16 input.
pub struct LinePiece {
    /// Text before insertion, excluding any synthetic hyphen.
    pub units: Range<usize>,
    /// Index into the line's resolved font specifications.
    pub font: usize,
    /// Natural advance, including any synthetic hyphen.
    pub width: f64,
    /// Whether this piece is an adjustable space.
    pub space: bool,
    /// A break adds a visible hyphen to the end of this piece.
    pub hyphen: bool,
}

/// Resolved configuration for an already broken, justified line.
pub struct LineOptions<'a> {
    /// The same resolved faces used for measurement and final shaping.
    pub fonts: &'a [FontSpec<'a>],
    /// Whether the document supplies an OpenType shaping language.
    pub has_language: bool,
    /// Available advance after insets and indentation.
    pub measure: f64,
    /// Advance of an unstretched word space in pixels.
    pub space: f64,
    /// Pattern set understood by the kashida point selector.
    pub preset: u32,
    /// Maximum insertion sites per word.
    pub per_word: u32,
    /// Limit per site, in pixels.
    pub max_length: f64,
}

/// Widths and insertion offsets borrowed from a successful justification.
pub struct JustifiedLine<'a> {
    pieces: &'a [SegWork],
    additions: &'a [u32],
}

impl<'a> JustifiedLine<'a> {
    /// Each pair gives the new advance and the UTF-16 offsets of inserted
    /// tatweels in the resulting piece, in original piece order.
    pub fn pieces(self) -> impl Iterator<Item = (f64, &'a [u32])> {
        self.pieces.iter().map(move |seg| {
            let first = seg.kashida_start as usize;
            (seg.width, &self.additions[first..first + seg.kashida_count as usize])
        })
    }
}

impl RichParagraphMeasurer {
    /// Justify a non-final line reconstructed by a different breaker.
    /// Reuse the paragraph arena and point cache. A failed trial
    /// leaves the caller's pieces intact.
    pub fn justify_line(
        &mut self,
        reg: &mut ShaperRegistry,
        words: &mut WordMeasureCache,
        text: &[u16],
        pieces: impl IntoIterator<Item = LinePiece>,
        options: LineOptions<'_>,
    ) -> Option<JustifiedLine<'_>> {
        self.out_line_count = 0;
        self.out_text.clear();
        self.out_kashida.clear();
        self.segs.clear();
        if !options.measure.is_finite() || !options.space.is_finite() || !options.max_length.is_finite() {
            return None;
        }
        for piece in pieces {
            if piece.font >= options.fonts.len() || !piece.width.is_finite() {
                return None;
            }
            let input = text.get(piece.units.clone())?;
            let start = if piece.hyphen {
                let start = self.out_text.len();
                self.out_text.extend_from_slice(input);
                self.out_text.push(u16::from(b'-'));
                start
            } else {
                piece.units.start
            };
            let len = input.len() + usize::from(piece.hyphen);
            u32::try_from(start.checked_add(len)?).ok()?;
            self.segs.push(SegWork {
                is_space: piece.space,
                font_slot: u8::try_from(piece.font).ok()?,
                text_start: start as u32,
                text_len: len as u32,
                text_in_out: piece.hyphen,
                width: piece.width,
                ..SegWork::default()
            });
        }
        let line = LineWork { seg_count: self.segs.len(), ..LineWork::default() };
        if !justify_lines_with_kashida(
            reg,
            words,
            &mut self.kashida_cache,
            options.fonts,
            0,
            true,
            options.has_language,
            text,
            &mut self.out_text,
            &mut self.out_kashida,
            &mut [line],
            &mut self.segs,
            &[options.measure],
            options.space,
            options.preset,
            options.per_word,
            options.max_length,
            &mut self.kashida_scratch,
        ) {
            return None;
        }
        Some(JustifiedLine { pieces: &self.segs, additions: &self.out_kashida })
    }
}
