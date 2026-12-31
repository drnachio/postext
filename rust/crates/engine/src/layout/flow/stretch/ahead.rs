//! The paragraphs of a round, tried by several workers before the segments
//! propose them.
//!
//! A segment tries the paragraphs of a column in reading order until it has
//! the lines it needs. The columns that will ask for some are known before,
//! so each worker takes the next column and goes through its paragraphs in
//! the same way. The segments then propose one after another, as they do
//! alone, and find the settings here. What they do not find they set, and
//! what nobody asks for is neither counted nor recorded, so the result does
//! not depend on the number of workers.
use super::{Driver, gaps::Gap, propose::Lines};
use crate::{
    Composer, Paragraph, ParsedChapter, Result, Statistics, Styles,
    exercises::Exercises,
    layout::{
        Item, Labels, Outline, Plan, Working,
        flow::Content,
        reuse::{Limits, Measured, Trial, Tried},
    },
    markup::Text,
    parallel,
    vdt::Role,
};
use std::{
    borrow::Cow,
    collections::HashMap,
    sync::{Arc, Mutex, OnceLock, PoisonError},
};

#[cfg(test)]
mod tests;

/// UTF-16 units under which threads cost more than they give. Each
/// paragraph is divided up to three times.
const ENOUGH: usize = 12_000;

/// Paragraphs that a column can set a line longer or shorter.
pub(super) struct Wanted {
    pub picks: Vec<usize>,
    pub width: f64,
    pub extra: i8,
    /// How many of them have to give a line.
    pub need: usize,
}

/// What the words of a paragraph are read from.
#[derive(Clone, Copy)]
pub(super) struct Source<'a> {
    chapters: &'a [Arc<ParsedChapter>],
    outline: &'a Outline,
    labels: &'a Labels,
    exercises: &'a Exercises,
    styles: &'a Styles,
    work: &'a Working<'a>,
}

impl<'a> Source<'a> {
    pub fn new(plan: &Plan<'a>, work: &'a Working<'a>) -> Self {
        let Plan { chapters, outline, labels, exercises, styles, .. } = *plan;
        Self { chapters, outline, labels, exercises, styles, work }
    }
}

/// One paragraph to try, with what its setting depends on.
pub(super) struct Ask<'a> {
    text: Cow<'a, Text>,
    units: usize,
    item: &'a Item,
    paragraph: &'a Paragraph,
    source: Option<&'a Measured>,
    pub limits: Limits,
    pub width: f64,
    extra: i8,
    /// Where its record keeps this trial. None when the lines at hand are
    /// not those of the record.
    pub slot: Option<&'a OnceLock<Box<Trial>>>,
}

impl<'a> Ask<'a> {
    /// None for a paragraph that keeps its lines in any case.
    pub fn new(from: Source<'a>, item: &'a Item, (extra, width): (i8, f64)) -> Option<Self> {
        let b = from.chapters[item.id.chapter].block(item.id.index)?;
        let entry = item.closing_text();
        let Content::Text { paragraph, generated, .. } = &item.content else { return None };
        if b.verse || generated.is_some() && entry.is_none() {
            return None;
        }
        // A note is set with its number, which its block does not have.
        let known = from.work.measured[item.id.chapter][item.id.index].as_deref();
        let numbered = known.filter(|_| matches!(item.role, Role::Note(_)) && entry.is_none());
        let text = match entry.map(|e| &e.text).or(numbered.map(|r| &r.text)) {
            Some(text) => Cow::Borrowed(text),
            None => Cow::Owned(from.outline.text(item.id, b, from.labels, from.exercises, &mut vec![])),
        };
        let units = if entry.is_some() { text.units() } else { b.length.utf16 };
        // An edit elsewhere leaves this paragraph and its trials as they were.
        let limits = Limits::new(from.styles, &text, &item.style, paragraph);
        let source = known.filter(|_| entry.is_none());
        let record = source.filter(|r| r.stands(paragraph, &item.style));
        let slot = record.map(|r| r.trial(extra));
        Some(Self { text, units, item, paragraph, source, limits, width, extra, slot })
    }

    /// What an earlier round, pass or revision found.
    pub fn known(&self) -> Option<&'a Trial> {
        let trial = self.slot?.get()?;
        (trial.limits == self.limits && trial.width == self.width).then_some(trial)
    }

    pub fn set(
        &self,
        worker: &mut Composer,
        stats: &mut Statistics,
        cancel: &crate::CancellationToken,
    ) -> Result<Option<Paragraph>> {
        let of = Tried {
            text: &self.text,
            units: self.units,
            style: &self.item.style,
            paragraph: self.paragraph,
            opening: self.source.and_then(|r| r.opening.as_deref()),
        };
        of.set(worker, stats, cancel, (self.limits, self.width), self.extra)
    }
}

/// A paragraph that was tried before its segment asks for it.
struct Found {
    limits: Limits,
    width: f64,
    paragraph: Option<Paragraph>,
    measured: usize,
}

#[derive(Default)]
pub(super) struct Ahead {
    found: HashMap<(usize, i8), Found>,
    /// Their workers keep the words that they have met.
    crew: Vec<Composer>,
}

impl Ahead {
    /// The setting of `item`, and how many times it was divided for it.
    pub fn take(&mut self, item: usize, ask: &Ask<'_>) -> Option<(Option<Paragraph>, usize)> {
        if self.found.is_empty() {
            return None;
        }
        let found = self.found.remove(&(item, ask.extra))?;
        (found.limits == ask.limits && found.width == ask.width).then_some((found.paragraph, found.measured))
    }
}

fn record<'a>(work: &'a Working<'_>, item: &Item) -> Option<&'a Measured> {
    work.measured[item.id.chapter].get(item.id.index)?.as_deref()
}

/// The length of what a column has to try if each trial gives a line, as far
/// as the records tell.
fn untried(work: &Working<'_>, items: &[Item], wanted: &Wanted) -> usize {
    let (mut need, mut units) = (wanted.need, 0);
    for record in wanted.picks.iter().filter_map(|&item| record(work, &items[item])) {
        if need == 0 {
            break;
        }
        // After an edit most columns find their lines among the known trials.
        if let Some(known) = record.trial(wanted.extra).get() {
            need -= usize::from(known.paragraph.is_some());
        } else {
            units += record.length;
            need -= 1;
        }
    }
    units
}

impl Driver<'_, '_, '_, '_, '_> {
    /// Try what the segments are about to propose, when there is enough of it.
    pub(super) fn ahead(&mut self, lines: &Lines, grid: f64) -> Result<()> {
        self.ahead.found.clear();
        let workers = self.on.fit.work.workers;
        if workers < 2 || self.policy.loose == 0 {
            return Ok(());
        }
        // A letter typed ends here.
        let (work, items) = (self.on.fit.work, &*self.on.items);
        let open = || self.segments.iter().filter(|s| !s.done);
        let loose = open().flat_map(|s| s.gaps.iter()).flat_map(Gap::texts);
        let mut units = 0;
        let new = |record: &&Measured| record.trial(1).get().is_none();
        if !loose.filter_map(|item| record(work, &items[item])).filter(new).any(|r| {
            units += r.length;
            units >= ENOUGH
        }) {
            return Ok(());
        }
        let mut lines = lines.clone();
        let mut tasks = vec![];
        units = 0;
        let mut boxes = Vec::new();
        for segment in open() {
            boxes.clear();
            for run in self.spaces(&segment.gaps, &mut lines, grid, &mut boxes) {
                let gap = &segment.gaps[run.gap];
                let remaining = self.rest(gap, &run, grid, &mut lines, &mut boxes);
                if remaining <= 0. {
                    continue;
                }
                let Some(wanted) = self.wanted(gap, remaining as usize) else { continue };
                let length = untried(work, items, &wanted);
                if length > 0 {
                    units += length;
                    tasks.push(wanted);
                }
            }
        }
        if units < ENOUGH {
            return Ok(());
        }
        let fit = &mut self.on.fit;
        let (from, cancel) = (Source::new(fit.plan, work), self.on.job.cancel);
        let crew = &mut self.ahead.crew;
        while crew.len() + 1 < workers.min(tasks.len()) {
            crew.push(fit.worker.beside());
        }
        let hands: Mutex<Vec<&mut Composer>> = Mutex::new(crew.iter_mut().chain([&mut *fit.worker]).collect());
        let hand = || hands.lock().unwrap_or_else(PoisonError::into_inner).pop();
        let found = parallel::map(&tasks, workers, hand, |worker, task: &Wanted| {
            let mut found = vec![];
            let Some(worker) = worker else { return found };
            let mut need = task.need;
            for &item in &task.picks {
                if need == 0 || cancel.is_cancelled() {
                    break;
                }
                let Some(ask) = Ask::new(from, &items[item], (task.extra, task.width)) else { continue };
                if let Some(known) = ask.known() {
                    need -= usize::from(known.paragraph.is_some());
                    continue;
                }
                let mut stats = Statistics::default();
                // The segment meets the error in its turn.
                let Ok(paragraph) = ask.set(worker, &mut stats, cancel) else { break };
                need -= usize::from(paragraph.is_some());
                let (limits, width) = (ask.limits, ask.width);
                found.push(((item, task.extra), Found { limits, width, paragraph, measured: stats.measured }));
            }
            found
        });
        cancel.check()?;
        #[cfg(test)]
        tests::STARTS.with_borrow_mut(|starts| starts.push(found.iter().map(Vec::len).sum()));
        self.ahead.found.extend(found.into_iter().flatten());
        Ok(())
    }
}
