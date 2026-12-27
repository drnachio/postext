//! One round of adjustments for the columns of a segment that end short.
use super::{Boxes, Driver, Reset, Trial, gaps::*};
use crate::{
    Paragraph, Result,
    layout::{
        flow::{BTreeMap, Content},
        reuse,
    },
    vdt::{Influence, Role},
};
use std::sync::{Arc, OnceLock};

struct Run {
    gap: usize,
    remaining: f64,
    headings: Vec<Key>,
}

type Lines = BTreeMap<Key, f64>;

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
    fn frame(&self, gap: &Gap, used: f64, grid: f64, lines: &mut Lines) -> bool {
        let mut took = false;
        for c in &gap.candidates {
            let Kind::Box(room) = c.kind else { continue };
            let px = room - used * grid;
            if px > grid * 0.1 && !self.refused.lines.contains(&c.key) {
                *lines.entry(c.key).or_default() += px / grid;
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
        let gaps = std::mem::take(&mut self.segments[at].gaps);
        let trial = self.offer(&gaps, lines, grid);
        let mut keys: Vec<Key> = gaps.iter().flat_map(|g| &g.candidates).map(|c| c.key).collect();
        keys.sort_unstable();
        keys.dedup();
        self.segments[at].gaps = gaps;
        let mut trial = trial?;
        keys.retain(|k| lines.get(k).copied().unwrap_or(0.) > before.get(k).copied().unwrap_or(0.));
        trial.lines = keys;
        if trial.lines.is_empty() && trial.offered.is_empty() {
            self.segments[at].done = true;
            return Ok(None);
        }
        Ok(Some(trial))
    }

    fn offer(&mut self, gaps: &[Gap], lines: &mut Lines, grid: f64) -> Result<Trial> {
        let mut runs = Vec::with_capacity(gaps.len());
        for (index, gap) in gaps.iter().enumerate() {
            let mut remaining = gap.lines as f64;
            if self.policy.boxes == Boxes::First && self.frame(gap, 0., grid, lines) {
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
        let mut trial = Trial::default();
        for run in runs {
            let gap = &gaps[run.gap];
            let mut remaining = run.remaining;
            if self.policy.boxes == Boxes::Last && self.frame(gap, gap.lines as f64 - remaining, grid, lines) {
                remaining = 0.;
            }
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
        let mut groups: BTreeMap<usize, (usize, Vec<(usize, Key)>)> = BTreeMap::new();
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
        // Those that brought a figure back keep their lines.
        let tight: Vec<usize> = self.on.pulled.tight.keys().copied().collect();
        let all = || {
            let loose = gap.candidates.iter().filter(|c| c.kind == Kind::Loose).map(|c| c.item);
            loose.filter(|i| !tight.contains(i))
        };
        let changed = all().filter(|i| self.applied.loose.contains_key(i)).count();
        let need = self.policy.loose.saturating_sub(changed).min(remaining);
        let width = gap.measure.unwrap_or_else(|| {
            let page = &self.on.fit.plan.styles.page;
            page.writing.measure(page.frames(0, self.on.fit.plan.styles.body.rtl)[gap.column])
        });
        if need > 0 {
            let picks: Vec<_> =
                all().filter(|i| !self.applied.loose.contains_key(i) && !self.refused.loose.contains(i)).collect();
            if self.attempt((&picks, width), 1, need, trial)? {
                return Ok(true);
            }
        }
        if self.policy.tight && !all().any(|i| self.applied.loose.get(&i).is_some_and(|r| r.lines < 0)) {
            let picks: Vec<_> =
                all().filter(|i| !self.applied.loose.contains_key(i) && !self.refused.tight.contains(i)).collect();
            return self.attempt((&picks, width), -1, 1, trial);
        }
        Ok(false)
    }

    fn attempt(
        &mut self,
        (picks, width): (&[usize], f64),
        extra: i8,
        mut need: usize,
        trial: &mut Trial,
    ) -> Result<bool> {
        for &item in picks {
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
                self.applied.loose.insert(item, Reset { lines: extra, width, paragraph: base.unwrap_or(former) });
                trial.won.push((item, extra));
                need -= 1;
            } else {
                trial.failed.push((item, extra));
            }
        }
        Ok(!picks.is_empty())
    }

    /// The first setting on the tracking ladder with the lines asked for,
    /// no runt and no line looser than the style allows.
    fn measure(&mut self, index: usize, extra: i8, width: f64) -> Result<Option<Paragraph>> {
        let round = &mut *self.on;
        let fit = &mut round.fit;
        let (plan, styles) = (fit.plan, fit.plan.styles);
        let item = &round.items[index];
        let Some(b) = plan.chapters[item.id.chapter].block(item.id.index) else { return Ok(None) };
        let entry = item.closing_text();
        let Content::Text { paragraph, generated, .. } = &item.content else { return Ok(None) };
        if b.verse || generated.is_some() && entry.is_none() {
            return Ok(None);
        }
        // A note is set with its number, which its block does not have.
        let known = fit.work.measured[item.id.chapter][item.id.index].as_deref();
        let numbered = known.filter(|_| matches!(item.role, Role::Note(_)) && entry.is_none());
        let text = entry.map(|e| &e.text).or(numbered.map(|r| &r.text)).cloned();
        let text = text.unwrap_or_else(|| plan.outline.text(item.id, b, plan.labels, plan.exercises, &mut vec![]));
        let units = if entry.is_some() { text.units() } else { b.length.utf16 };
        // An edit elsewhere leaves this paragraph and its trials as they were.
        let limits = reuse::Limits::new(styles, &text, &item.style, paragraph);
        let source = known.filter(|_| entry.is_none());
        let record = source.filter(|r| {
            Arc::ptr_eq(&r.paragraph.lines, &paragraph.lines)
                && (Arc::ptr_eq(&r.style, &item.style) || r.style == item.style)
        });
        self.read.entry(item.id).or_insert(Influence::Offered);
        let kept = record.map(|r| if extra > 0 { &r.longer } else { &r.shorter });
        if let Some(trial) = kept.and_then(OnceLock::get)
            && trial.limits == limits
            && trial.width == width
        {
            return Ok(trial.paragraph.clone());
        }
        let of = reuse::Tried {
            text: &text,
            units,
            style: &item.style,
            paragraph,
            opening: source.and_then(|r| r.opening.as_deref()),
        };
        let found = of.set(fit.worker, fit.stats, round.job.cancel, (limits, width), extra)?;
        // Other limits only miss the record. They never replace it.
        let trial = Box::new(reuse::Trial { limits, width, paragraph: found.clone() });
        if kept.is_none_or(|kept| kept.set(trial).is_err()) {
            self.read.insert(item.id, Influence::Pinned);
        }
        Ok(found)
    }
}
