//! Match advances in the fixed Word writer, without pair kerning a
//! second time. One twip is 1/1440 inch. We carry the fraction lost to
//! integer spacing to the next run of this line only.
use crate::{FontFace, GlyphRun, Line, Result};
use std::ops::Range;
use unicode_properties::{GeneralCategoryGroup as Group, UnicodeGeneralCategory};

pub(super) fn size(px: f64, dpi: f64) -> (i64, i64) {
    let exact = px * 144. / dpi;
    let half = exact.round().clamp(2., 3276.) as i64;
    let scale = (100. * exact / half as f64 + 1e-9).floor().clamp(1., 600.) as i64;
    (half, scale)
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Adjustment {
    pub spacing: i64,
    pub fitted: bool,
    pub symbol: bool,
    pub scale: Option<i64>,
    pub small_caps: bool,
}
pub(super) struct Piece {
    pub bytes: Range<usize>,
    pub adjustment: Adjustment,
}
struct Unit {
    byte: usize,
    utf16: usize,
    c: char,
    joined: bool,
    adjustment: Adjustment,
}
#[derive(Default)]
pub(super) struct Fit {
    carry: f64,
    chars: Vec<Unit>,
    pieces: Vec<Piece>,
}
pub(super) struct Target<'a> {
    pub line: &'a Line,
    pub justified: bool,
    pub run: &'a GlyphRun,
    pub text: &'a str,
    pub face: Option<&'a FontFace>,
    pub px: f64,
    pub dpi: f64,
    pub flat: i64,
    pub gap: i64,
    pub small_caps: bool,
}

fn complex(c: char) -> bool {
    matches!(c as u32,0x600..=0xdff|0xf00..=0x109f|0x1780..=0x17ff|0x1800..=0x18af|0x200c|0x200d|0xfb50..=0xfdff|0xfe70..=0xfeff)
        || c.general_category_group() == Group::Mark
}
pub(super) fn mark(c: char) -> bool {
    c.general_category_group() == Group::Mark
}
pub(super) fn blank(c: char) -> bool {
    matches!(c as u32, 0x20 | 0xa0 | 0x2000..=0x200a | 0x202f | 0x205f | 0x3000)
}
pub(super) fn ignorable(c: char) -> bool {
    matches!(c as u32,0xad|0x34f|0x61c|0x115f|0x1160|0x17b4|0x17b5|0x180b..=0x180f|0x200b..=0x200f|0x202a..=0x202e|0x2060..=0x206f|0x3164|0xfe00..=0xfe0f|0xfeff|0xffa0|0xfff0..=0xfff8|0x1bca0..=0x1bca3|0x1d173..=0x1d17a|0xe0000..=0xe0fff)
}
fn fit(width: f64, natural: f64, carry: f64) -> (i64, f64) {
    let exact = width - natural + carry;
    let total = (exact + 1e-6).floor();
    (total as i64, (exact - total).clamp(0., 1.))
}
fn clean(chars: &[Unit], k: usize) -> bool {
    if k == 0 || k >= chars.len() {
        return true;
    }
    let (a, b) = (chars[k - 1].c, chars[k].c);
    !(a == 'f' && b.general_category_group() == Group::Letter || a == 'T' && b == 'h')
}

fn distribute(chars: &mut [Unit], total: i64, gap: i64) {
    let n = chars.len();
    let joined = chars.iter().filter(|x| x.joined).count();
    if joined > 0 && (gap == 0 || !chars[n - 1].joined) {
        let count = (n - joined) as i64;
        if count == 0 {
            return;
        }
        let each = total.div_euclid(count);
        let mut extra = total.rem_euclid(count);
        for x in chars.iter_mut().filter(|x| !x.joined) {
            x.adjustment.spacing = each + i64::from(extra > 0);
            extra -= 1;
        }
        chars[n - 1].adjustment.spacing += gap;
        return;
    }
    let each = total.div_euclid(n as i64);
    let extra = total.rem_euclid(n as i64) as usize;
    let last = n - usize::from(gap != 0);
    // Keep an extra twip away from split points inside common ligatures.
    let start = if extra == 0 || extra >= last {
        0
    } else {
        (0..=last - extra).find(|&i| clean(chars, i) && clean(chars, i + extra)).unwrap_or(0)
    };
    for (i, u) in chars.iter_mut().enumerate() {
        u.adjustment.spacing = each + i64::from((start..start + extra).contains(&i));
    }
    chars[n - 1].adjustment.spacing += gap;
}

impl Fit {
    /// One no-proof NBSP carries the advance, including its own natural width.
    pub fn holder(&mut self, run: &GlyphRun, dpi: f64, face: Option<&FontFace>) -> Result<Adjustment> {
        let (half, scale) = size(run.size, dpi);
        let ems = if let Some(face) = face {
            let metrics = face.prepared()?;
            metrics
                .nominal_advance('\u{a0}')
                .or_else(|| metrics.nominal_advance(' '))
                .map(|w| f64::from(w) / f64::from(face.metrics().units_per_em))
        } else {
            None
        };
        let natural = ems.unwrap_or(0.25) * half as f64 * 10. * (scale as f64 / 100.);
        let (spacing, carry) = fit(run.advance * 1440. / dpi, natural, self.carry);
        self.carry = carry;
        Ok(Adjustment { spacing, ..Default::default() })
    }

    pub fn pieces(&mut self, t: Target<'_>) -> Result<&[Piece]> {
        self.pieces.clear();
        let fallback = Adjustment { spacing: t.flat, small_caps: t.small_caps, ..Default::default() };
        if t.text.is_empty() {
            return Ok(&[]);
        }
        let Some(face) = t.face else {
            if t.gap != 0
                && let Some((cut, _)) = t.text.char_indices().next_back()
            {
                if cut != 0 {
                    self.pieces.push(Piece { bytes: 0..cut, adjustment: fallback });
                }
                self.pieces.push(Piece {
                    bytes: cut..t.text.len(),
                    adjustment: Adjustment { spacing: t.flat + t.gap, ..fallback },
                });
            } else {
                self.pieces.push(Piece { bytes: 0..t.text.len(), adjustment: fallback });
            }
            return Ok(&self.pieces);
        };
        let metrics = face.prepared()?;
        let vertical = t.line.writing.vertical();
        let space = t.text.chars().all(blank);
        let measurable = !t.small_caps && !(vertical && t.run.rotation == 0) && (space || !t.text.chars().any(complex));
        let mut units = 0u64;
        let mut missing = 0;
        let mut utf16 = 0;
        self.chars.clear();
        for (byte, c) in t.text.char_indices() {
            let mut symbol = false;
            if let Some(width) = metrics.nominal_advance(c) {
                units += u64::from(width);
            } else if !ignorable(c) {
                missing += 1;
                symbol = c.general_category_group() == Group::Symbol;
            }
            self.chars.push(Unit { byte, c, utf16, joined: false, adjustment: Adjustment { symbol, ..fallback } });
            utf16 += c.len_utf16();
        }
        if measurable {
            let n = self.chars.len();
            let (half, scale) = size(t.px, t.dpi);
            let width = t.run.advance * 1440. / t.dpi;
            let em = half as f64 * 10. * (scale as f64 / 100.);
            let mut ems = units as f64 / f64::from(face.metrics().units_per_em);
            if missing > 0 {
                let missing = f64::from(missing);
                ems += missing * ((width / em - ems) / missing).max(1.);
            }
            let natural = ems * em;
            // Keep one twip per nonblank character for the reader's
            // integer rounding on justified lines.
            let room = if !space && t.justified { n as f64 } else { 0. };
            let (mut total, mut carry) = fit(width, natural + room, self.carry);
            let mut narrowed = None;
            if (space || vertical) && total < 0 && natural > 0. {
                let pct = (scale as f64 * width / natural).floor().clamp(1., 600.) as i64;
                (total, carry) = fit(width, natural * pct as f64 / scale as f64, self.carry);
                narrowed = Some(pct);
            }
            self.carry = carry;
            for x in &mut self.chars {
                x.adjustment.scale = narrowed;
                x.adjustment.fitted = true;
                x.adjustment.spacing = 0;
            }
            // Reuse the shaper's cluster boundaries. A non-BMP character
            // counts as one carrier even though it uses two UTF-16 units.
            if narrowed.is_none() && total != 0 && t.px * 72. / t.dpi >= 14. {
                let glyphs = &t.line.glyphs[t.run.glyphs.clone()];
                let start = glyphs.iter().map(|g| g.cluster).min().unwrap_or_default();
                for glyph in glyphs.iter().filter(|g| g.cluster_end > g.cluster.saturating_add(1)) {
                    let a = (glyph.cluster - start) as usize;
                    let b = (glyph.cluster_end - start) as usize;
                    let i = self.chars.partition_point(|u| u.utf16 < a);
                    let j = self.chars.partition_point(|u| u.utf16 < b);
                    if j > i + 1 {
                        for u in &mut self.chars[i..j] {
                            u.joined = true;
                        }
                    }
                }
            }
            distribute(&mut self.chars, total, t.gap);
        } else if let Some(last) = self.chars.last_mut() {
            last.adjustment.spacing += t.gap;
        }
        for u in &self.chars {
            if let Some(last) = self.pieces.last_mut() {
                if last.adjustment == u.adjustment {
                    continue;
                }
                last.bytes.end = u.byte;
            }
            self.pieces.push(Piece { bytes: u.byte..t.text.len(), adjustment: u.adjustment });
        }
        Ok(&self.pieces)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn chars(text: &str) -> Vec<Unit> {
        text.char_indices()
            .map(|(byte, c)| Unit { byte, c, utf16: 0, joined: false, adjustment: Adjustment::default() })
            .collect()
    }
    #[test]
    fn spacing_carries_only_rounding_loss_and_keeps_ligatures() {
        let mut carry = 0.;
        let mut produced = 0;
        let mut width = 0.;
        for i in 0..127 {
            let target = (i % 7) as f64 * 1.1 + 162.231;
            let nominal = 164.131;
            let (total, rest) = fit(target, nominal, carry);
            carry = rest;
            width += target - nominal;
            produced += total;
            assert_eq!(produced, (width + 1e-6).floor() as i64);
            assert!((0.0..1.0).contains(&carry));
            let mut u = chars("office 🏮");
            for cell in &mut u[1..4] {
                cell.joined = true;
            }
            distribute(&mut u, total, 7);
            assert_eq!(u.iter().map(|c| c.adjustment.spacing).sum::<i64>(), total + 7);
            assert!(u[1..4].iter().all(|c| c.adjustment.spacing == 0));
        }
    }
    #[test]
    fn negative_and_positive_widths_share_the_same_rounding_rule() {
        for value in -171..=171 {
            for gap in [0, 5] {
                for text in ["A", "l", "fifi", "Theatre", "灯光", "🏮"] {
                    let mut u = chars(text);
                    distribute(&mut u, value, gap);
                    assert_eq!(u.iter().map(|c| c.adjustment.spacing).sum::<i64>(), value + gap);
                }
            }
        }
        assert!(["مَرْحَبًا", "क्ष", "क", "a\u{301}", "👩‍🚀"].iter().all(|s| s.chars().any(complex)));
        assert!(["WAVE", "灯光", "Bête"].iter().all(|s| !s.chars().any(complex)));
        assert_eq!(size(13., 96.), (20, 97));
    }
}
