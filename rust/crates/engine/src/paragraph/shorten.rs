//! Quality gates for an automatic one-line reduction. Every nonempty
//! measured row contributes exactly one line, including an authored end.
use super::{Line, Paragraph, Result, forced};
use crate::Alignment;
use postext_measure::rich::Measured;
use std::sync::Arc;

#[derive(Clone, Copy)]
pub(super) enum Spacing {
    Ragged,
    Ratio(f64),
}

impl Spacing {
    fn placed(line: &Arc<Line>) -> Self {
        if line.last {
            Self::Ratio(0.)
        } else if line.ragged_space_ratio.is_some() {
            Self::Ragged
        } else {
            Self::Ratio(line.space_ratio.unwrap_or(0.))
        }
    }
}

#[derive(Clone, Copy, Default)]
pub(super) struct Profile {
    count: usize,
    ragged: usize,
    widest: f64,
}

impl Profile {
    fn collect(values: impl Iterator<Item = Spacing>) -> Self {
        let mut result = Self::default();
        for value in values {
            result.count += 1;
            match value {
                Spacing::Ragged => result.ragged += 1,
                Spacing::Ratio(r) => result.widest = result.widest.max(r),
            }
        }
        result
    }

    pub fn target(p: &Paragraph, max_space: f64) -> Self {
        let mut goal = Self::collect(p.lines.iter().map(Spacing::placed));
        goal.count -= 1;
        goal.widest = max_space.max(goal.widest) + 1e-9;
        goal
    }

    fn accepts(self, lines: impl Iterator<Item = Spacing>, runt: bool) -> bool {
        if runt {
            return false;
        }
        let p = Self::collect(lines);
        p.count == self.count && p.ragged <= self.ragged && p.widest <= self.widest
    }
}

pub(super) enum Trial<'a> {
    Paint,
    Whole(Profile),
    Segment(&'a mut Vec<Spacing>),
}

impl Trial<'_> {
    /// Called only after the rich measurer has accepted the input.
    /// No shape, cluster or source buffer is needed to score a trial.
    pub fn paint(self, measured: &Measured<'_>, align: Alignment) -> bool {
        let rows = measured.lines.iter().filter(|l| l.seg_count != 0).map(|l| {
            if Line::loose_ratio(align, l.is_last_line, l.space_ratio).is_some() {
                Spacing::Ragged
            } else {
                Spacing::Ratio(if l.is_last_line { 0. } else { l.space_ratio.unwrap_or(0.) })
            }
        });
        match self {
            Self::Paint => true,
            Self::Whole(goal) => goal.accepts(rows, measured.runt),
            Self::Segment(scores) => {
                scores.extend(rows);
                false
            }
        }
    }
}

pub(super) fn set(
    text: &str,
    looseness: i32,
    target: Option<Profile>,
    mut compose: impl FnMut(forced::Segment<'_>, &mut Vec<Arc<Line>>, Trial<'_>) -> Result<(bool, bool)>,
) -> Result<Option<forced::Outcome<Arc<Line>>>> {
    let Some(goal) = target else {
        return forced::set(text, looseness, |part, lines| compose(part, lines, Trial::Paint)).map(Some);
    };
    let segmented = text.contains(forced::BREAKS);
    if segmented {
        // The last segment may need a different first inset after an
        // earlier line disappears. Use the same search and replacement
        // logic for scores as for placed lines. Specialized paths that
        // need final ink contribute their actual spacing.
        let forecast = forced::set(text, looseness, |part, scores| {
            let mut placed = vec![];
            let status = compose(part, &mut placed, Trial::Segment(scores))?;
            scores.extend(placed.iter().map(Spacing::placed));
            Ok(status)
        })?;
        if !goal.accepts(forecast.lines.into_iter(), forecast.runt) {
            return Ok(None);
        }
    }
    let output = forced::set(text, looseness, |part, lines| {
        compose(part, lines, if segmented { Trial::Paint } else { Trial::Whole(goal) })
    })?;
    // Check fully placed fallbacks too. A declined whole trial produced
    // no lines and can never meet the positive target count.
    Ok(goal.accepts(output.lines.iter().map(Spacing::placed), output.runt).then_some(output))
}

/// Keep prepared text private to one automatic search. Automatic
/// trials change tracking and widths only. Neither affects dictionary
/// breaks, span boundaries or the UTF-16 projection. Start with a
/// cold key and never assume the worker still holds the natural input.
/// Keep at most two other segments even for a long sequence of breaks.
#[derive(Default)]
pub(super) struct Inputs {
    plain: bool,
    current: Option<usize>,
    others: Vec<(usize, super::Input)>,
}

impl Inputs {
    // At zero tracking an otherwise plain passage can use different
    // slash opportunities, fixed spaces and CJK boundaries.
    pub fn set_plain(&mut self, plain: bool) {
        if plain != self.plain {
            self.plain = plain;
            self.current = None;
            self.others.clear();
        }
    }

    pub fn select(&mut self, at: usize, active: &mut super::Input) -> bool {
        let Some(previous) = self.current.replace(at) else {
            return false;
        };
        if previous == at {
            return true;
        }
        if let Some((key, other)) = self.others.iter_mut().find(|(offset, _)| *offset == at) {
            *key = previous;
            std::mem::swap(active, other);
            return true;
        }
        if self.others.len() < 2 {
            self.others.reserve_exact(1);
            self.others.push((previous, std::mem::take(active)));
        }
        false
    }
}
