//! One round of adjustments for the columns of a segment that end short.
use super::{
    Boxes, Driver, Reset,
    ahead::{Ask, Source, Wanted},
    gaps::*,
};
use crate::{
    Paragraph, Result,
    layout::{
        flow::{BTreeMap, Content},
        reuse,
    },
    vdt::Influence,
};
use std::collections::BTreeSet;

/// What one segment asks of the next placement.
#[derive(Default)]
pub(super) struct Trial {
    pub lines: Vec<Key>,
    pub boxes: Vec<(Key, f64)>,
    /// Paragraphs offered, tried or not, and the lines asked of each.
    pub offered: Vec<(usize, i8)>,
    pub won: Vec<(usize, i8)>,
    pub failed: Vec<(usize, i8)>,
}

/// What is left of a gap after the white that goes before any text.
pub(super) struct Run {
    pub gap: usize,
    remaining: f64,
    headings: Vec<Key>,
}

pub(super) type Lines = BTreeMap<Key, f64>;

impl Driver<'_, '_, '_, '_, '_> {
    /// One line at a time over `keys`, until the gap is full or each of
    /// them has as many as it may take.
    fn share(&self, keys: &[Key], mut remaining: f64, cap: f64, lines: &mut Lines) -> f64 {
        let mut progress = true;
        while remaining > 0. && progress {
            progress = false;
            for key in keys {
                if remaining <= 0. {
                    break;
                }
                if self.refused.lines.contains(key) || lines.get(key).copied().unwrap_or(0.) >= cap {
                    continue;
                }
                *lines.entry(*key).or_default() += 1.;
                remaining -= 1.;
                progress = true;
            }
        }
        remaining
    }

    /// A box that ends its column takes the exact room below it, less what
    /// the lines above it have already used.
    fn frame(&self, gap: &Gap, used: f64, grid: f64, lines: &mut Lines, boxes: &mut Vec<(Key, f64)>) -> bool {
        let mut took = false;
        for c in &gap.candidates {
            let Kind::Box(room) = c.kind else { continue };
            let px = room - used * grid;
            if px > grid * 0.1 && !self.refused.lines.contains(&c.key) {
                *lines.entry(c.key).or_default() += px / grid;
                boxes.push((c.key, px / grid));
                took = true;
            }
        }
        took
    }

    /// Levers in editorial order. None of them has anything left to give
    /// when the result is empty.
    pub(super) fn propose(&mut self, at: usize, lines: &mut Lines, grid: f64) -> Result<Option<Trial>> {
        let before: Lines = self.segments[at]
            .gaps
            .iter()
            .flat_map(|g| &g.candidates)
            .filter_map(|c| lines.get(&c.key).map(|n| (c.key, *n)))
            .collect();
        let gaps = self.segments[at].gaps.clone();
        let trial = self.offer(&gaps, lines, grid);
        let mut keys: Vec<Key> = gaps.iter().flat_map(|g| &g.candidates).map(|c| c.key).collect();
        keys.sort_unstable();
        keys.dedup();
        let mut trial = trial?;
        keys.retain(|k| lines.get(k).copied().unwrap_or(0.) > before.get(k).copied().unwrap_or(0.));
        trial.lines = keys;
        if trial.lines.is_empty() && trial.offered.is_empty() {
            self.segments[at].done = true;
            return Ok(None);
        }
        Ok(Some(trial))
    }

    /// The white that each gap takes before a paragraph is set again.
    pub(super) fn spaces(&self, gaps: &[Gap], lines: &mut Lines, grid: f64, boxes: &mut Vec<(Key, f64)>) -> Vec<Run> {
        let mut runs = Vec::with_capacity(gaps.len());
        for (index, gap) in gaps.iter().enumerate() {
            let mut remaining = gap.lines as f64;
            if self.policy.boxes == Boxes::First && self.frame(gap, 0., grid, lines, boxes) {
                remaining = 0.;
            }
            // Pictures go first, each by as much as its crop still allows.
            for c in &gap.candidates {
                if let Kind::Picture(rows) = c.kind
                    && remaining > 0.
                    && !self.refused.lines.contains(&c.key)
                {
                    let take = rows.min(remaining);
                    *lines.entry(c.key).or_default() += take;
                    remaining -= take;
                }
            }
            let of = |wanted: fn(&Kind) -> bool| -> Vec<Key> {
                gap.candidates.iter().filter(|c| wanted(&c.kind)).map(|c| c.key).collect()
            };
            let mut headings: Vec<_> = gap
                .candidates
                .iter()
                .filter_map(|c| if let Kind::Heading(level) = c.kind { Some((level, c.key)) } else { None })
                .collect();
            headings.sort_by_key(|h| h.0);
            let headings: Vec<Key> = headings.into_iter().map(|h| h.1).collect();
            remaining = self.share(&headings, remaining, self.policy.heading_first, lines);
            remaining = self.share(&of(|k| *k == Kind::List), remaining, self.policy.list, lines);
            remaining = self.share(&of(|k| *k == Kind::Display), remaining, self.policy.display, lines);
            runs.push(Run { gap: index, remaining, headings });
        }
        if self.policy.float > 0. {
            self.under_floats(gaps, &mut runs, lines);
        }
        runs
    }

    /// The lines that the paragraphs of a gap have to give.
    pub(super) fn rest(&self, gap: &Gap, run: &Run, grid: f64, lines: &mut Lines, boxes: &mut Vec<(Key, f64)>) -> f64 {
        let boxed =
            self.policy.boxes == Boxes::Last && self.frame(gap, gap.lines as f64 - run.remaining, grid, lines, boxes);
        if boxed { 0. } else { run.remaining }
    }

    fn offer(&mut self, gaps: &[Gap], lines: &mut Lines, grid: f64) -> Result<Trial> {
        let mut trial = Trial::default();
        for run in self.spaces(gaps, lines, grid, &mut trial.boxes) {
            let gap = &gaps[run.gap];
            let remaining = self.rest(gap, &run, grid, lines, &mut trial.boxes);
            if remaining <= 0. {
                continue;
            }
            // Show first what the paragraphs gain. The headings take the
            // rest of their lines only when no paragraph is on offer.
            if !self.paragraphs(gap, remaining as usize, &mut trial)? {
                self.share(&run.headings, remaining, self.policy.heading, lines);
            }
        }
        Ok(trial)
    }

    /// Under a float over several columns one head moves alone only when
    /// that fills its column. Otherwise all of them move together.
    fn under_floats(&self, gaps: &[Gap], runs: &mut [Run], lines: &mut Lines) {
        let cap = self.policy.float;
        let mut groups: BTreeMap<_, (usize, Vec<(usize, Key)>)> = BTreeMap::new();
        for (index, run) in runs.iter_mut().enumerate() {
            let mut narrow = vec![];
            for c in &gaps[run.gap].candidates {
                match c.kind {
                    Kind::Float(Some(w)) if self.policy.flush => {
                        groups.entry(w.slice).or_insert((w.under, vec![])).1.push((index, c.key));
                    }
                    Kind::Float(_) => narrow.push(c.key),
                    _ => (),
                }
            }
            run.remaining = self.share(&narrow, run.remaining, cap, lines);
        }
        for (under, members) in groups.into_values() {
            let room = |runs: &[Run], lines: &Lines, (i, key): (usize, Key)| {
                if self.refused.lines.contains(&key) {
                    return 0.;
                }
                runs[i].remaining.min(cap - lines.get(&key).copied().unwrap_or(0.)).max(0.)
            };
            let take = |runs: &mut [Run], (i, key): (usize, Key), n: f64, lines: &mut Lines| {
                *lines.entry(key).or_default() += n;
                runs[i].remaining -= n;
            };
            if members.len() == under {
                let shared = members.iter().map(|&m| room(runs, lines, m)).fold(f64::INFINITY, f64::min);
                if shared > 0. {
                    members.iter().for_each(|&m| take(runs, m, shared, lines));
                }
            }
            for &m in &members {
                let rest = runs[m.0].remaining;
                if rest > 0. && rest <= room(runs, lines, m) {
                    take(runs, m, rest, lines);
                }
            }
        }
    }

    /// Set paragraphs of the column a line longer, in reading order, until
    /// it has the lines it needs. Failing that, try one a line shorter: the
    /// split after it can then take a line that the widow rule held back.
    fn paragraphs(&mut self, gap: &Gap, remaining: usize, trial: &mut Trial) -> Result<bool> {
        let Some(Wanted { picks, width, extra, mut need }) = self.wanted(gap, remaining) else { return Ok(false) };
        for item in picks {
            trial.offered.push((item, extra));
            if need == 0 {
                continue;
            }
            if let Some(setting) = self.measure(item, extra, width)? {
                // In a side column the paragraph at hand has the measure of
                // that column. Return to its first measurement instead.
                let base = self.on.fit.original.remove(&item);
                let Content::Text { paragraph, .. } = &mut self.on.items[item].content else { continue };
                let former = std::mem::replace(paragraph, setting);
                self.kept.change(item);
                self.applied.loose.insert(item, Reset { lines: extra, width, paragraph: base.unwrap_or(former) });
                trial.won.push((item, extra));
                need -= 1;
            } else {
                trial.failed.push((item, extra));
            }
        }
        Ok(true)
    }

    /// The paragraphs of a gap that nothing has decided about.
    pub(super) fn wanted(&self, gap: &Gap, remaining: usize) -> Option<Wanted> {
        // Those that brought a figure back keep their lines.
        let loose: Vec<usize> = gap.texts().filter(|i| !self.on.pulled.tight.contains_key(i)).collect();
        let all = || loose.iter().copied();
        let changed = all().filter(|i| self.applied.loose.contains_key(i)).count();
        let need = self.policy.loose.saturating_sub(changed).min(remaining);
        let ask = |need, extra, refused: &BTreeSet<usize>| {
            let picks: Vec<_> = all().filter(|i| !self.applied.loose.contains_key(i) && !refused.contains(i)).collect();
            let width = || {
                gap.measure.unwrap_or_else(|| {
                    let page = &self.on.fit.plan.styles.page;
                    page.writing.measure(page.frames(0, self.on.fit.plan.styles.body.rtl)[gap.column])
                })
            };
            (need > 0 && !picks.is_empty()).then(|| Wanted { picks, width: width(), extra, need })
        };
        ask(need, 1, &self.refused.loose).or_else(|| {
            let tight = self.policy.tight && !all().any(|i| self.applied.loose.get(&i).is_some_and(|r| r.lines < 0));
            ask(usize::from(tight), -1, &self.refused.tight)
        })
    }

    /// The first setting on the tracking ladder with the lines asked for,
    /// no runt and no line looser than the style allows.
    fn measure(&mut self, index: usize, extra: i8, width: f64) -> Result<Option<Paragraph>> {
        let round = &mut *self.on;
        let fit = &mut round.fit;
        let item = &round.items[index];
        let Some(ask) = Ask::new(Source::new(fit.plan, fit.work), item, (extra, width)) else { return Ok(None) };
        self.read.entry(item.id).or_insert(Influence::Offered);
        if let Some(trial) = ask.known() {
            return Ok(trial.paragraph.clone());
        }
        let found = if let Some((found, measured)) = self.ahead.take(index, &ask) {
            fit.stats.measured += measured;
            found
        } else {
            ask.set(fit.worker, fit.stats, round.job.cancel)?
        };
        // Other limits only miss the record. They never replace it.
        let trial = Box::new(reuse::Trial { limits: ask.limits, width, paragraph: found.clone() });
        if ask.slot.is_none_or(|slot| slot.set(trial).is_err()) {
            self.read.insert(item.id, Influence::Pinned);
        }
        Ok(found)
    }
}
