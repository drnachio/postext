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

#[derive(Clone, Copy)]
enum Policy {
    Standard,
    PreserveOrder,
    RestoreOrder(f64),
}

#[derive(Clone, Copy)]
struct Pick {
    variant: usize,
    offset: usize,
    cost: f64,
}

// A range is a complete, ordered scan. Do not combine independent
// per-variant winners. Comparisons with a tolerance are not transitive.
pub(super) struct Record {
    unit: usize,
    variants: std::ops::Range<usize>,
    level: Level,
    others: Box<[Pose]>,
    picks: [Pick; 3],
    met: bool,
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
        let variants = variant.map_or_else(|| 0..self.count(index), |v| v..v + 1);
        let selected = super::BIASES.iter().position(|&b| b == self.bias).expect("search bias");
        let neighbours = || layout.iter().filter(|e| e.index() != index && Some(e.index()) != skip).map(Entry::pose);
        let retain = matches!(policy, Policy::Standard) && layout.len() <= 16;
        if retain
            && let Some(r) = self.memo.iter().rev().find(|r| {
                r.unit == index
                    && r.variants == variants
                    && r.level == level
                    && r.others.iter().copied().eq(neighbours())
            })
        {
            let Pick { variant, offset, cost } = r.picks[selected];
            let met = r.met;
            let pose = Pose { unit: index, variant, at: self.pool.points[offset].at, level };
            let footprint = self.c.placed(pose);
            let score = self.score(footprint, layout, skip)?;
            return Ok((Some(Choice { entry: Entry { footprint, score }, cost }), met));
        }

        let mut met = false;
        let mut best = None;
        let cutoff = match policy {
            Policy::RestoreOrder(c) => c,
            _ => f64::INFINITY,
        };
        let mut picks = [Pick { variant: 0, offset: 0, cost: cutoff }; 3];
        for vi in variants.clone() {
            let penalty = if self.c.units[index].variants[vi].reshaped { 1.5 } else { 0. };
            let span = self.pool.span(self.c, index, vi)?;
            let table = (self.evaluations >= 256 && !span.is_empty() && !layout.is_empty())
                .then(|| self.cache.scan(span.clone(), neighbours()));
            for i in span {
                let option = self.pool.points[i];
                let pose = Pose { unit: index, variant: vi, at: option.at, level };
                let footprint = if self.heavy() { self.cache.placed(self.c, pose, i) } else { self.c.placed(pose) };
                let scores = self.scores(
                    footprint,
                    layout,
                    skip,
                    super::BIASES,
                    Some(picks.map(|p| p.cost)),
                    table.as_ref().map(|t| (t, i)),
                )?;
                met |= scores[0].violates(Reason::Avoid);
                if !matches!(policy, Policy::Standard) && !keeps_order(scores[0]) {
                    continue;
                }
                let extra = match policy {
                    Policy::Standard => option.extra,
                    Policy::RestoreOrder(_) if scores[0].cover == 0. => 0.,
                    _ => ORDER_OVER_AVOID,
                };
                for (j, score) in scores.into_iter().enumerate() {
                    let cost = score.cost() + penalty + extra;
                    if cost < picks[j].cost - 1e-9 {
                        picks[j] = Pick { variant: vi, offset: i, cost };
                        if j == selected {
                            best = Some(Choice { entry: Entry { footprint, score }, cost })
                        }
                    }
                }
            }
        }
        // Keep memory independent of how many repairs the caller requests.
        if retain && self.memo.len() < 256 && picks.iter().all(|p| p.cost.is_finite()) {
            self.memo.push(Record { unit: index, level, variants, others: neighbours().collect(), picks, met });
        }
        Ok((best, met))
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
            let cutoff = best.map_or(f64::INFINITY, |b| b.cost);
            let (choice, _) = self.candidates(index, layout, None, level, None, Policy::RestoreOrder(cutoff))?;
            if choice.is_some() {
                best = choice
            }
        }
        Ok(best.map(|c| c.entry))
    }
}
