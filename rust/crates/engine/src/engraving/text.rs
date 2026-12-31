//! Widths of the words of a score: in the face they are set in, and in the
//! one that Verovio spaces them by.
use super::times::{ADVANCES, PAIRS};
use crate::{FontId, FontLibrary, ShapeOptions, Typesetter};
use unicode_segmentation::UnicodeSegmentation;

/// Width of a text in Times New Roman, in ems. None with a character that
/// the table lacks.
fn planned(text: &str, cut: usize) -> Option<f64> {
    let advance = |c: char| {
        let glyph = ADVANCES.iter().find_map(|(first, run)| run.get((c as usize).checked_sub(*first as usize)?))?;
        Some(f64::from(glyph[cut]) / 2048.).filter(|w| *w > 0.)
    };
    let words: f64 = text.chars().map(advance).sum::<Option<f64>>()?;
    let pair = |(a, b): (char, char)| {
        let pair = PAIRS.iter().find(|(first, after, _)| *first == a && after.contains(b));
        pair.map_or(0., |(.., closer)| f64::from(closer[cut]) / 2048.)
    };
    Some(words + text.chars().zip(text.chars().skip(1)).map(pair).sum::<f64>())
}

pub(super) struct Faces<'a> {
    fonts: &'a FontLibrary,
    typesetter: Typesetter,
}

impl<'a> Faces<'a> {
    pub fn new(fonts: &'a FontLibrary) -> Self {
        Self { fonts, typesetter: Typesetter::new(fonts.clone()) }
    }

    fn advance(&mut self, id: FontId, text: &str) -> Option<f64> {
        let units = f64::from(self.fonts.get(id)?.metrics().units_per_em);
        let glyphs = self.typesetter.shape(id, text, &ShapeOptions::default()).ok()?;
        Some(glyphs.iter().map(|g| f64::from(g.x_advance)).sum::<f64>() / units)
    }

    fn measured(&mut self, family: &str, text: &str, bold: bool, italic: bool) -> Option<f64> {
        let cut = self.fonts.select_cut(family, if bold { 700 } else { 400 }, italic, None);
        let mut id = *cut.first()?;
        let mut start = 0;
        let mut width = 0.;
        // The last file of a web font can hold only a few ideographs.
        // Match the base of each cluster, keeping adjacent clusters in
        // the same shaping run so that kerning and ligatures survive.
        if cut.len() > 1 {
            for (at, cluster) in text.grapheme_indices(true) {
                let base = cluster.chars().next()?;
                let next = cut.iter().copied().find(|&font| {
                    let Some(face) = self.fonts.get(font) else { return false };
                    let ranges = &face.descriptor().ranges;
                    (ranges.is_empty() || ranges.iter().any(|&(a, b)| (a..=b).contains(&(base as u32))))
                        && self.typesetter.has_glyph(font, base).unwrap_or(false)
                })?;
                if id != next {
                    if start < at {
                        width += self.advance(id, &text[start..at])?;
                    }
                    id = next;
                    start = at;
                }
            }
        }
        width += self.advance(id, &text[start..])?;
        (width > 0.).then_some(width)
    }

    /// Width at a size, half an em for each character without the face.
    pub fn width(&mut self, family: &str, text: &str, size: f64, bold: bool, italic: bool) -> f64 {
        let ems = self.measured(family, text, bold, italic);
        ems.unwrap_or_else(|| text.encode_utf16().count() as f64 * 0.5) * size
    }

    /// What the size of a word is multiplied by for it to take no more room
    /// than Verovio gave it.
    pub fn fit(&mut self, family: &str, text: &str, bold: bool, italic: bool) -> f64 {
        let planned = planned(text, usize::from(bold) + 2 * usize::from(italic));
        match planned.zip(self.measured(family, text, bold, italic)) {
            Some((planned, actual)) if planned > 0. && actual > planned * 1.01 => planned / actual,
            _ => 1.,
        }
    }
}
