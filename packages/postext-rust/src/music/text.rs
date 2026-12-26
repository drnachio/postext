//! Widths of the words of a score: in the face they are set in, and in the
//! one that Verovio spaces them by.
use super::times::{ADVANCES, PAIRS};
use postext_engine::{FontLibrary, ShapeOptions, Typesetter};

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

    fn measured(&mut self, family: &str, text: &str, bold: bool, italic: bool) -> Option<f64> {
        let id = self.fonts.select(family, if bold { 700 } else { 400 }, italic)?;
        let units = f64::from(self.fonts.get(id)?.metrics().units_per_em);
        let glyphs = self.typesetter.shape(id, text, &ShapeOptions::default()).ok()?;
        Some(glyphs.iter().map(|g| f64::from(g.x_advance)).sum::<f64>() / units).filter(|w| *w > 0.)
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
