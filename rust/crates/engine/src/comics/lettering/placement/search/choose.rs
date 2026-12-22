//! Local candidate choice. A feasible early level wins, subject to
//! the original trade between reading order and limited art coverage.
use super::{
    super::{
        Level, Pose, Reason, Score,
        cost::{ORDER_BASE, OTHER_FACE},
    },
    Entry, Search,
};
use crate::{Error, Result};

const LEVELS: [Level; 3] = [Level::Strict, Level::Border, Level::Cover];
pub(super) const ORDER_OVER_AVOID: f64 = 4.;

#[derive(Clone, Copy)]
struct Choice {
    entry: Entry,
    cost: f64,
}

pub(super) fn better(a: Score, b: Score) -> bool {
    a.cost() < b.cost() - 1e-9
}

fn keeps_order(s: Score) -> bool {
    s.hard == 0. && s.order < ORDER_BASE && s.cover <= 16. && s.cover_art <= 6. && s.other_face < OTHER_FACE
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Policy {
    Standard,
    PreserveOrder,
    RestoreOrder,
}

impl Search<'_> {
    fn candidates(
        &mut self,
        index: usize,
        layout: &[Entry],
        skip: Option<usize>,
        level: Level,
        variant: Option<usize>,
        policy: Policy,
    ) -> Result<(Option<Choice>, bool)> {
        let mut met_avoid = false;
        let mut best: Option<Choice> = None;
        let variants = variant.map_or_else(|| 0..self.count(index), |v| v..v + 1);
        for vi in variants {
            let penalty = if self.c.units[index].variants[vi].reshaped { 1.5 } else { 0. };
            let span = self.pool.span(self.c, index, vi)?;
            for i in span {
                let option = self.pool.points[i];
                let pose = Pose { unit: index, variant: vi, at: option.at, level };
                let footprint = self.c.placed(pose);
                let score = self.score(footprint, layout, skip)?;
                met_avoid |= score.violates(Reason::Avoid);
                if policy != Policy::Standard && !keeps_order(score) {
                    continue;
                }
                let extra = match policy {
                    Policy::Standard => option.extra,
                    Policy::RestoreOrder if score.cover == 0. => 0.,
                    _ => ORDER_OVER_AVOID,
                };
                let cost = score.cost() + penalty + extra;
                if best.is_none_or(|b| cost < b.cost - 1e-9) {
                    best = Some(Choice { entry: Entry { footprint, score }, cost });
                }
            }
        }
        Ok((best, met_avoid))
    }

    pub(super) fn best(
        &mut self,
        index: usize,
        layout: &[Entry],
        skip: Option<usize>,
        fixed: Option<Pose>,
    ) -> Result<Entry> {
        let u = &self.c.units[index];
        let mut fallback: Option<Entry> = None;
        let mut before = None;
        for level in LEVELS {
            if let Some(p) = fixed {
                if level != p.level {
                    continue;
                }
            } else if level == Level::Border && !u.break_border {
                continue;
            }
            let crossing = level != Level::Strict && u.break_border;
            if level == Level::Cover && before == Some((crossing, false)) {
                continue;
            }
            let (best, met) =
                self.candidates(index, layout, skip, level, fixed.map(|p| p.variant), Policy::Standard)?;
            before = Some((crossing, met));
            let Some(chosen) = best else { continue };
            let e = chosen.entry;
            if e.score.hard == 0. {
                if fixed.is_none()
                    && level == Level::Strict
                    && e.score.order >= ORDER_BASE
                    && u.pin.is_none()
                    && u.position.is_none()
                {
                    let (alternative, _) =
                        self.candidates(index, layout, skip, Level::Cover, None, Policy::PreserveOrder)?;
                    if let Some(alt) = alternative
                        && alt.cost < chosen.cost - 1e-9
                    {
                        return Ok(alt.entry);
                    }
                }
                return Ok(e);
            }
            if fallback.is_none_or(|f| better(e.score, f.score)) {
                fallback = Some(e)
            }
        }
        fallback.ok_or_else(|| Error::Layout("no lettering candidates".into()))
    }

    pub(super) fn in_order(&mut self, index: usize, layout: &[Entry]) -> Result<Option<Entry>> {
        let mut best: Option<Choice> = None;
        for level in LEVELS {
            if level == Level::Border && !self.c.units[index].break_border {
                continue;
            }
            let (choice, _) = self.candidates(index, layout, None, level, None, Policy::RestoreOrder)?;
            if let Some(c) = choice
                && best.is_none_or(|b| c.cost < b.cost - 1e-9)
            {
                best = Some(c)
            }
        }
        Ok(best.map(|c| c.entry))
    }
}
