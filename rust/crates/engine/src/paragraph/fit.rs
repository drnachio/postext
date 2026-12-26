//! Fit an overwide plain word as in measure/plain/prepare.ts. A fitted
//! interval is shaped afresh when it is painted. Its reserved width can
//! differ from that shaped advance, especially in the presence of kerning.
use super::ink::{Context, Ink, Piece};
use crate::utf16::Utf16 as _;
use crate::{Error, Result, Typesetter};
use postext_measure::rich::tokenize::joining_script_in;
use unicode_properties::{GeneralCategory, UnicodeGeneralCategory};
use unicode_segmentation::UnicodeSegmentation;

const PREFIX_MIN: f64 = 80.;
const PREFIX_MAX: usize = 96;
pub(super) const EPSILON: f64 = 0.005;

pub(super) fn numeric(c: char) -> bool {
    matches!(c, ':' | '-' | '/' | '×' | ',' | '.' | '+' | '–' | '—')
        || c.general_category() == GeneralCategory::DecimalNumber
}

struct Step {
    end: usize,
    alone: f64,
    advance: f64,
}

pub(super) struct Word {
    steps: Vec<Step>,
    cursor: usize,
    restart: bool,
}

fn matches_word(steps: &[Step], width: f64) -> bool {
    let total: f64 = steps.iter().map(|g| g.advance).sum();
    (total - width).abs() <= width / 131072.
}

impl Word {
    pub(super) fn prepare(
        worker: &mut Typesetter,
        ink: &mut Ink,
        ctx: &Context<'_>,
        piece: &Piece,
    ) -> Result<Option<Self>> {
        let units = &ctx.input.units[piece.units.clone()];
        if units.len() < 2 || joining_script_in(units) || units.iter().any(|u| matches!(u, 0xa0 | 0x202f | 0xfeff)) {
            return Ok(None);
        }
        let text = String::from_utf16(units).map_err(|_| Error::InvalidPosition)?;
        // For covered horizontal Latin words the shared cache already
        // has exactly this script, direction, size, language and feature
        // set. Reuse its scalar advances. Final ink is still shaped as
        // a complete run in the output line.
        let spec = &ctx.faces.specs[piece.slot];
        let cached = piece.level == 0
            && piece.slot < postext_measure::rich::tokenize::NATIVE_FONT_SLOTS
            && !ctx.style.writing.vertical()
            && text.bytes().all(|c| c.is_ascii_alphabetic())
            && (spec.face_count == 1
                || units.iter().all(|u| worker.registry.has_glyph(spec.faces[0].font_id, (*u).into())));
        let mut part = piece.clone();
        let mut measure = |a: usize, b: usize| -> Result<f64> {
            if cached
                && let Some(m) = worker.words.measure(&mut worker.registry, spec, &ctx.input.units[a..b], false, false)
            {
                return Ok(m.advance);
            }
            part.units = a..b;
            ink.measure(worker, ctx, &part)
        };
        let start = piece.units.start;
        let mut at = start;
        let mut steps = Vec::with_capacity(text.len().min(units.len()));
        for g in text.graphemes(true) {
            let end = at + g.utf16_len();
            let alone = measure(at, end)?;
            steps.push(Step { end, alone, advance: alone });
            at = end;
        }
        if steps.len() < 2 {
            return Ok(None);
        }
        let pairs = text.chars().all(numeric);
        let restart = !pairs && piece.width >= PREFIX_MIN && !matches_word(&steps, piece.width);
        if pairs || restart {
            for i in 1..steps.len() {
                let from = if i < 2 { start } else { steps[i - 2].end };
                steps[i].advance = measure(from, steps[i].end)? - steps[i - 1].alone;
            }
            if restart && steps.len() <= PREFIX_MAX && !matches_word(&steps, piece.width) {
                let mut previous = 0.;
                for step in &mut steps {
                    let prefix = measure(start, step.end)?;
                    step.advance = prefix - previous;
                    previous = prefix;
                }
            }
        }
        Ok(Some(Self { steps, cursor: 0, restart }))
    }

    /// Take at least one complete grapheme. Remove any kerning from
    /// the previous line when restarting a wide word on a new line.
    pub(super) fn take(&mut self, width: f64) -> (usize, f64) {
        let first = &self.steps[self.cursor];
        let mut total = if self.restart { first.alone } else { first.advance };
        self.cursor += 1;
        while let Some(step) = self.steps.get(self.cursor) {
            if total + step.advance > width + EPSILON {
                break;
            }
            total += step.advance;
            self.cursor += 1;
        }
        (self.steps[self.cursor - 1].end, total.max(0.))
    }
}
