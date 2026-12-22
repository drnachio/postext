//! Multi-item improvements. A trial replaces an indexed placement,
//! leaving the source layout available to compare against further moves.
use super::{
    super::{cost::ORDER_BASE, segments::gap},
    Entry, Layout, Search,
    choose::{ORDER_OVER_AVOID, better},
};
use crate::{
    Result,
    comics::{Role, polygon::length},
};

impl Search<'_> {
    fn movable(&self, e: Entry) -> bool {
        let u = &self.c.units[e.index()];
        u.pin.is_none() && u.position.is_none()
    }

    fn crossing(&self, a: Entry, b: Entry) -> bool {
        let (Some(left), Some(right)) = (a.footprint.tail, b.footprint.tail) else { return false };
        let em = self.c.units[a.index()].em.min(self.c.units[b.index()].em);
        length(left.target - right.target) > em && gap(left.segment, right.segment) < 0.6 * em
    }

    pub(super) fn has_crossing(&self, layout: &[Entry]) -> bool {
        layout.iter().enumerate().any(|(i, &a)| layout[i + 1..].iter().any(|&b| self.crossing(a, b)))
    }

    fn replace(&mut self, layout: &[Entry], first: usize, second: usize) -> Result<Layout> {
        let mut out = layout.to_vec();
        out[first] = self.best(layout[first].index(), layout, Some(layout[second].index()), None)?;
        out[second] = self.best(layout[second].index(), &out, None, None)?;
        Ok(out)
    }

    fn exchanged(&self, layout: &[Entry], i: usize, j: usize) -> Layout {
        let mut raw = layout.to_vec();
        for (k, other) in [(i, j), (j, i)] {
            let mut p = layout[k].pose();
            let b = self.c.units[p.unit].variants[p.variant].bounds;
            let at = layout[other].footprint.bounds.center() - b.center();
            p.at = at;
            raw[k].footprint = self.c.placed(p);
        }
        raw
    }

    pub(super) fn swap_crossing(&mut self, layout: &[Entry]) -> Result<Option<Layout>> {
        let c = self.c;
        let eligible = |e: Entry| {
            let u = &c.units[e.index()];
            u.role == Role::Speech && u.pin.is_none() && u.position.is_none()
        };
        // A single accepted pair ends the pass. Try pairs in the supplied order.
        let mut base = None;
        for (i, &a) in layout.iter().enumerate() {
            if !eligible(a) {
                continue;
            }
            for (j, &b) in layout.iter().enumerate().skip(i + 1) {
                if !eligible(b) || !self.crossing(a, b) {
                    continue;
                }
                let mut cost = match base {
                    Some(x) => x,
                    None => {
                        let x = self.total(layout)?;
                        base = Some(x);
                        x
                    }
                };
                let raw = self.exchanged(layout, i, j);
                let mut settled = raw.clone();
                for k in [i, j] {
                    let p = settled[k];
                    let best = self.best(p.index(), &settled, None, Some(p.pose()))?;
                    let now = self.score(p.footprint, &settled, None)?;
                    if better(best.score, now) {
                        settled[k] = best;
                    }
                }
                let mut trial = None;
                for t in [raw, settled, self.replace(layout, j, i)?, self.replace(layout, i, j)?] {
                    let value = self.total(&t)?;
                    if value < cost - 1e-6 {
                        cost = value;
                        trial = Some(t)
                    }
                }
                if trial.is_some() {
                    return Ok(trial);
                }
            }
        }
        Ok(None)
    }

    pub(super) fn improve(&mut self, layout: &mut Layout) -> Result<()> {
        for _ in 0..self.options.passes {
            let mut changed = false;
            if let Some(next) = self.swap_crossing(layout)? {
                *layout = next;
                changed = true
            }
            for i in 0..layout.len() {
                let p = layout[i];
                if !self.movable(p) {
                    continue;
                }
                let now = self.score(p.footprint, layout, None)?;
                let best = self.best(p.index(), layout, None, Some(p.pose()))?;
                if better(best.score, now) && best.pose().at != p.pose().at {
                    layout[i] = best;
                    changed = true;
                } else {
                    layout[i].score = now
                }
            }
            if !changed {
                break;
            }
        }
        Ok(())
    }

    pub(super) fn replace_pair(&mut self, layout: &[Entry]) -> Result<Option<Layout>> {
        let mut best = None;
        let mut cost = self.total(layout)?;
        for (i, &a) in layout.iter().enumerate() {
            if !self.movable(a) || self.c.units[a.index()].role == Role::Sound {
                continue;
            }
            for (j, &b) in layout.iter().enumerate().skip(i + 1) {
                if !self.movable(b) || self.c.units[b.index()].role == Role::Sound {
                    continue;
                }
                for (first, second) in [(i, j), (j, i)] {
                    let trial = self.replace(layout, first, second)?;
                    let value = self.total(&trial)?;
                    if value < cost - 1e-6 {
                        cost = value;
                        best = Some(trial)
                    }
                }
            }
        }
        Ok(best)
    }

    pub(super) fn reorder(&mut self, layout: &[Entry]) -> Result<Option<Layout>> {
        let mut best = None;
        let mut cost = self.total(layout)?;
        for (i, &e) in layout.iter().enumerate() {
            if !self.movable(e) || self.c.units[e.index()].role == Role::Sound || e.score.order < ORDER_BASE {
                continue;
            }
            let Some(next) = self.in_order(e.index(), layout)? else { continue };
            let mut trial = layout.to_vec();
            trial[i] = next;
            let value = self.total(&trial)? + if next.score.cover > 0. { ORDER_OVER_AVOID } else { 0. };
            if value < cost - 1e-6 {
                cost = value;
                best = Some(trial)
            }
        }
        Ok(best)
    }
}
