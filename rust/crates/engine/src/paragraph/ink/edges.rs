//! Sparse caret corrections. Shaping a whole word preserves its GSUB/GPOS
//! sequence. The interchange layout also allocates widths to discretionary
//! segments inside that word, and assigns a position inside ligatures.
use super::{Context, Form, Ink, Part, Piece, joined::Sides};
use crate::utf16::Utf16 as _;
use crate::{Result, Typesetter, source::byte_of};
use std::sync::Arc;

pub(super) struct Segment<'a> {
    pub piece: &'a Piece,
    pub part: &'a Part,
    pub text: &'a str,
    pub x: f64,
    pub cluster: usize,
}

/// For each character, the width of the word through it and its own.
pub(super) type Widths = Arc<[[f64; 2]]>;

impl Ink {
    fn widths(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        (piece, part): (&Piece, &Part),
        segment: &str,
        cuts: &[usize],
    ) -> Result<Widths> {
        let scale = ctx.scale(worker, part.font, piece.slot);
        // What a word has beside it, or another sign in its place, is not in the key.
        let alone = piece.form == Form::Ordinary
            && piece.paint_as.is_none()
            && !piece.combined
            && Sides::of(ctx, piece, part).is_empty();
        let key = (Self::key(ctx, piece, part, piece.form).0, scale.to_bits());
        if alone && let Some(known) = self.letters.get(&key).and_then(|words| words.get(segment)) {
            return Ok(known.clone());
        }
        let mut width = |s: &str| -> Result<f64> {
            let shape = self.shape(worker, ctx, piece, part, s)?;
            Ok(shape.iter().map(|g| f64::from(g.x_advance) * scale).sum::<f64>())
        };
        let edges = cuts.windows(2).map(|w| Ok([width(&segment[..w[1]])?, width(&segment[w[0]..w[1]])?]));
        let widths: Widths = edges.collect::<Result<Vec<_>>>()?.into();
        if alone {
            self.letters.entry(key).or_default().insert(segment.into(), widths.clone());
            self.count += 1;
        }
        Ok(widths)
    }

    pub(super) fn letters(
        &mut self,
        worker: &mut Typesetter,
        ctx: &Context<'_>,
        word: Segment<'_>,
        out: &mut Vec<(u32, f64)>,
    ) -> Result<()> {
        let Segment { piece, part, text, x, cluster } = word;
        let mut start = 0;
        let mut before_width = 0.0;
        let final_cut = (text.utf16_len(), piece.width);
        for &(end, after_width) in piece.cuts.iter().chain(std::iter::once(&final_cut)) {
            let Some(from) = byte_of(text, start) else { break };
            let Some(to) = byte_of(text, end) else { break };
            let segment = &text[from..to];
            let advance = after_width - before_width;
            let cuts = crate::graphemes::graphemes(segment)
                .map(|p| p.0)
                .chain(std::iter::once(segment.len()))
                .collect::<Vec<_>>();
            let count = cuts.len() - 1;
            if start > 0 {
                out.push(((cluster + start) as u32, x + before_width))
            }
            // Bound prefix work for pathological unbroken tokens. The
            // shaper's exact glyph edges remain available on every run.
            if count > 1 && count <= 32 {
                let widths = self.widths(worker, ctx, (piece, part), segment, &cuts)?;
                let full = widths[count - 1][0];
                let tracking = advance - full;
                let mut last: f64 = 0.0;
                let mut previous: f64 = 0.0;
                let mut before = widths[0][0];
                for g in 1..count {
                    // A discretionary hyphen shares the preceding
                    // character's last edge. It has no separate caret.
                    if piece.hyphen && end == final_cut.0 && g + 1 == count {
                        break;
                    }
                    let [through, own] = widths[g];
                    let kerned = through - own;
                    let edge = if (kerned - before).abs() <= 0.35 * own.min(before - last) { kerned } else { before };
                    last = edge.max(last).min(full);
                    let at = if tracking.abs() < 0.01 && full > 0.0 {
                        last / full * advance
                    } else {
                        last + tracking * g as f64 / count as f64
                    };
                    previous = at.min(advance).max(previous);
                    let offset = cluster + start + segment[..cuts[g]].utf16_len();
                    out.push((offset as u32, x + before_width + previous));
                    before = through;
                }
            }
            start = end;
            before_width = after_width;
        }
        Ok(())
    }
}
