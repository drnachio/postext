//! Quality gates for a paragraph that has to end in a given number of
//! lines. Every nonempty measured row contributes exactly one line,
//! including an authored end.
use super::{Line, Paragraph, Result, forced};
use crate::{ParagraphStyle, markup::Text};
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

    /// Any lines, as long as there are `count` of them.
    pub fn exactly(count: usize) -> Self {
        Self { count, ragged: usize::MAX, widest: f64::INFINITY }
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
    Unplaced(&'a mut super::standalone::Capture),
    Paint,
    Whole(Profile),
    Segment(&'a mut Vec<Spacing>),
}

impl Trial<'_> {
    /// Called only after the rich measurer has accepted the input.
    /// No shape, cluster or source buffer is needed to score a trial.
    pub fn paint(
        self,
        measured: &Measured<'_>,
        ctx: &super::Context<'_>,
        marked_spaces: bool,
        undivided: bool,
    ) -> bool {
        let align = ctx.style.align;
        let rows = measured.lines.iter().filter(|l| l.seg_count != 0).map(|l| {
            if Line::loose_ratio(align, l.is_last_line, l.space_ratio).is_some() {
                Spacing::Ragged
            } else {
                Spacing::Ratio(if l.is_last_line { 0. } else { l.space_ratio.unwrap_or(0.) })
            }
        });
        match self {
            Self::Unplaced(output) => !output.record(measured, ctx, marked_spaces, undivided),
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
pub(crate) struct Inputs {
    tracked: bool,
    /// The setting of the text decides which breaks it has.
    sensitive: bool,
    current: Option<usize>,
    others: Vec<(usize, super::Input)>,
}

impl Inputs {
    /// None for a text whose inline objects, leaders, readings or formulae
    /// can depend on the tracking, or use the worker for another label.
    pub fn of(text: &Text) -> Option<Self> {
        let reusable = !text.value.contains('\t')
            && text.spans.iter().all(|span| {
                matches!(span.role, crate::Inline::Text | crate::Inline::Link(_))
                    && (span.attrs.is_empty() || !span.attrs.contains_key(crate::style::annotations::FOLD))
            });
        let sensitive = !text.value.is_ascii() || text.value.contains('/');
        reusable.then(|| Self { sensitive, ..Self::default() })
    }

    /// The next trial has this style.
    pub(super) fn turn(&mut self, style: &ParagraphStyle) {
        // Only tracking changes across trials at a given measure. Crossing
        // zero can affect slash breaks, fixed spaces and CJK quotations,
        // even if another setting already rules out the plain solver.
        let tracked = style.text.tracking != 0.;
        if self.sensitive && tracked != self.tracked {
            self.tracked = tracked;
            self.current = None;
            self.others.clear();
        }
    }

    pub(super) fn select(&mut self, at: usize, active: &mut super::Input) -> bool {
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

#[cfg(test)]
mod tests {
    use super::Inputs;
    use crate::{Composer, FontDescriptor, FontLibrary, Measures, Styles, markup::Text};

    #[test]
    fn a_paragraph_is_given_only_in_the_lines_asked_for() {
        let mut fonts = FontLibrary::default();
        let font = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
        fonts.register(FontDescriptor::new("EB Garamond"), font.to_vec()).unwrap();
        let mut worker = Composer::new(fonts);
        let mut style = Styles::resolve(&serde_json::json!({}), "en").unwrap().body.as_ref().clone();
        style.tighten = None;
        let words = "The river carries fine sand along the bank where the older houses stand. ";
        for (text, lines) in [("A few words", 1), (words.repeat(6).trim_end(), 0)] {
            let text = Text::plain(text, 0);
            let measures = Measures::uniform(&700.);
            let whole = worker.again(&text, text.units(), &style, &measures).unwrap();
            assert!(!whole.runt && (lines == 0 || whole.lines.len() == lines), "{} lines", whole.lines.len());
            // Another worker has nothing at hand.
            for mut worker in [worker.beside(), worker.beside()] {
                let mut inputs = Inputs::of(&text);
                for count in [0, whole.lines.len() + 1, whole.lines.len(), whole.lines.len() - 1, 0] {
                    let set = worker.exactly(count, (&text, text.units()), &style, &measures, &mut inputs).unwrap();
                    assert!(set.as_ref() == (count == whole.lines.len()).then_some(&whole), "{count}");
                }
            }
        }
    }
}
