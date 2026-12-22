//! Deterministic panel search and repairs. Trials retain small indexed
//! placements. All shape geometry stays borrowed from the contest.
mod choose;
mod refine;

const BIASES: [f64; 3] = [1., 3., 7.];
use super::{Contest, Level, Pose, Reason, Score, cost::Footprint, pool::Pool};
use crate::{CancellationToken, Error, Result, comics::Role};
use std::ops::Range;

/// Controls for an independent panel job.
#[derive(Clone, Copy, Debug)]
pub struct SearchOptions<'a> {
    /// Improvement passes after each sequential placement. Defaults to three.
    pub passes: usize,
    /// Number of immediately available variants in each unit. A costly
    /// first layout enables one retry using all remaining alternatives.
    pub primary: Option<&'a [usize]>,
    /// Maximum number of cost evaluations across all passes and repairs.
    pub max_evaluations: usize,
    /// Optional cancellation request shared with the host.
    pub cancel: Option<&'a CancellationToken>,
}

impl Default for SearchOptions<'_> {
    fn default() -> Self {
        Self { passes: 3, primary: None, max_evaluations: 8_388_608, cancel: None }
    }
}

/// A concession used in the chosen layout.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Fallback {
    /// Permit the outline to cross a panel border.
    BreakBorder,
    /// Allow coverage of protected zones.
    CoverAvoid,
    /// Use a fallback shape.
    Reshape,
}
impl Fallback {
    /// Stable spelling in panel diagnostics.
    pub fn name(self) -> &'static str {
        match self {
            Self::BreakBorder => "breakBorder",
            Self::CoverAvoid => "coverAvoid",
            Self::Reshape => "reshape",
        }
    }
}

/// A constraint violation in the final layout. Earlier attempts never
/// report diagnostics. Reasons use stable lexical order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Conflict {
    /// Index into the original units.
    pub unit: usize,
    /// Physical panel number.
    pub panel: usize,
    /// Caller-supplied UTF-16 range.
    pub source: Range<usize>,
    /// Constraints that could not all be satisfied.
    pub reasons: Vec<Reason>,
    /// Concessions used by this unit, in policy order.
    pub fallbacks: Vec<Fallback>,
}

/// Immutable outcome of a complete search. Coordinates refer to the
/// input page. All indices into units and variants retain their meaning.
#[derive(Clone, Debug, PartialEq)]
pub struct Solution {
    /// Chosen alternatives sorted by script order.
    pub placed: Vec<Pose>,
    /// Outstanding violations in the order of the final placement pass.
    pub conflicts: Vec<Conflict>,
    /// Cost of all chosen items after final evaluation.
    pub cost: f64,
    /// True if the retry threshold was reached, including when there
    /// were no spare shapes or the first layout was kept.
    pub requested_more: bool,
    /// Number of candidate and final cost evaluations.
    pub evaluations: usize,
}

#[derive(Clone, Copy)]
struct Entry {
    footprint: Footprint,
    score: Score,
}
impl Entry {
    fn pose(&self) -> Pose {
        self.footprint.pose
    }
    fn index(&self) -> usize {
        self.pose().unit
    }
}

type Layout = Vec<Entry>;

struct Search<'a> {
    c: &'a Contest<'a>,
    options: SearchOptions<'a>,
    pool: Pool,
    memo: Vec<choose::Record>,
    cache: super::cache::Cache,
    bias: f64,
    expanded: bool,
    evaluations: usize,
}

impl Contest<'_> {
    /// Run the full search, including optional shape expansion, crossing
    /// repair and order correction. Cancellation returns no partial result.
    pub fn solve(&self, options: SearchOptions<'_>) -> Result<Solution> {
        let mut job = Search::new(self, options)?;
        let mut order: Vec<_> = (0..self.units.len()).collect();
        order.sort_by(|&a, &b| {
            let (a, b) = (&self.units[a], &self.units[b]);
            a.order.cmp(&b.order).then_with(|| a.id.encode_utf16().cmp(b.id.encode_utf16()))
        });
        let (mut layout, mut cost) = job.search(&order)?;
        let requested_more = cost >= 1000.;
        if requested_more
            && options.primary.is_some_and(|counts| counts.iter().zip(self.units).any(|(&n, u)| n < u.variants.len()))
        {
            job.expanded = true;
            let (again, next) = job.search(&order)?;
            if next < cost - 1e-9 {
                layout = again;
                cost = next;
            }
        }
        let mut conflicts = Vec::new();
        for entry in &layout {
            let score = job.score(entry.footprint, &layout, None)?;
            if score.hard > 0. {
                let p = entry.pose();
                let u = &self.units[p.unit];
                let mut fallbacks = Vec::new();
                if p.level != Level::Strict && u.break_border {
                    fallbacks.push(Fallback::BreakBorder)
                }
                if p.level == Level::Cover {
                    fallbacks.push(Fallback::CoverAvoid)
                }
                if u.variants[p.variant].reshaped {
                    fallbacks.push(Fallback::Reshape)
                }
                conflicts.push(Conflict {
                    unit: p.unit,
                    panel: self.scene.panel.index,
                    source: u.source.clone(),
                    reasons: score.reasons().collect(),
                    fallbacks,
                });
            }
        }
        layout.sort_by_key(|e| self.units[e.index()].order);
        job.check()?;
        Ok(Solution {
            placed: layout.iter().map(Entry::pose).collect(),
            conflicts,
            cost,
            requested_more,
            evaluations: job.evaluations,
        })
    }

    /// Repair a supplied layout without running a new initial placement.
    /// The input must contain one pose per unit. Evaluate from the strict
    /// level and try at most four pair repairs. Preserve the supplied order.
    pub fn uncross(&self, poses: &[Pose], options: SearchOptions<'_>) -> Result<Vec<Pose>> {
        let mut job = Search::new(self, options)?;
        if poses.len() != self.units.len() {
            return Err(Error::Layout("incomplete lettering layout".into()));
        }
        let mut layout = Vec::with_capacity(poses.len());
        for (i, &p) in poses.iter().enumerate() {
            self.validate(p)?;
            if poses[..i].iter().any(|q| q.unit == p.unit) || p.variant >= job.count(p.unit) {
                return Err(Error::Layout("invalid lettering layout".into()));
            }
            let footprint = self.placed(Pose { level: Level::Strict, ..p });
            layout.push(Entry { footprint, score: Score::default() });
        }
        for i in 0..layout.len() {
            layout[i].score = job.score(layout[i].footprint, &layout, None)?;
        }
        for _ in 0..4 {
            let Some(next) = job.swap_crossing(&layout)? else { break };
            layout = next;
        }
        job.check()?;
        Ok(layout.iter().map(Entry::pose).collect())
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Sequence {
    Reading,
    Big,
    Speaker,
}

impl<'a> Search<'a> {
    fn new(c: &'a Contest<'a>, options: SearchOptions<'a>) -> Result<Self> {
        if let Some(cancel) = options.cancel {
            cancel.check()?
        }
        if options.primary.is_some_and(|p| {
            p.len() != c.units.len() || p.iter().zip(c.units).any(|(&n, u)| n == 0 || n > u.variants.len())
        }) {
            return Err(Error::Layout("invalid primary lettering alternatives".into()));
        }
        let pool = Pool::new(c)?;
        Ok(Self {
            c,
            options,
            pool,
            memo: Vec::new(),
            cache: super::cache::Cache::default(),
            bias: 1.,
            expanded: false,
            evaluations: 0,
        })
    }

    fn count(&self, index: usize) -> usize {
        if !self.expanded
            && let Some(p) = self.options.primary
        {
            return p[index];
        }
        self.c.units[index].variants.len()
    }
    // Three or more independent items lead to many combinations
    // of the same neighbours. Keep small searches allocation-light.
    fn heavy(&self) -> bool {
        self.evaluations >= if self.c.units.len() >= 3 { 512 } else { 2048 }
    }

    fn check(&self) -> Result<()> {
        if let Some(cancel) = self.options.cancel {
            cancel.check()?
        }
        Ok(())
    }

    fn score(&mut self, here: Footprint, layout: &[Entry], skip: Option<usize>) -> Result<Score> {
        Ok(self.scores(here, layout, skip, [self.bias], None, None)?[0])
    }

    fn scores<const N: usize>(
        &mut self,
        here: Footprint,
        layout: &[Entry],
        skip: Option<usize>,
        biases: [f64; N],
        cutoffs: Option<[f64; N]>,
        scan: Option<(&super::cache::Scan, usize)>,
    ) -> Result<[Score; N]> {
        if self.evaluations >= self.options.max_evaluations {
            return Err(Error::Limit("lettering evaluations"));
        }
        if self.evaluations.is_multiple_of(128) {
            self.check()?
        }
        self.evaluations += 1;
        let others =
            layout.iter().filter(|e| e.index() != here.pose.unit && Some(e.index()) != skip).map(|p| p.footprint);
        let heavy = self.heavy();
        let candidate = scan.map(|(table, i)| self.cache.candidate(table, i, here.pose.level, heavy));
        let score = self.c.evaluate(here, others, biases, cutoffs, None, candidate);
        if !score.iter().all(|s| s.cost().is_finite()) {
            return Err(Error::Layout("non-finite lettering cost".into()));
        }
        Ok(score)
    }

    fn total(&mut self, layout: &[Entry]) -> Result<f64> {
        let mut hard = 0.;
        let mut soft = 0.;
        for e in layout {
            let s = self.score(e.footprint, layout, None)?;
            hard += s.hard;
            soft += s.soft;
        }
        let total = hard * 1000. + soft;
        if !total.is_finite() {
            return Err(Error::Layout("non-finite lettering layout cost".into()));
        }
        Ok(total)
    }

    fn sequence(&self, order: &[usize], mode: Sequence) -> Vec<usize> {
        let c = self.c;
        let rank = |i: usize| {
            let u = &c.units[i];
            if u.position.is_some() {
                0
            } else if u.pin.is_some() {
                1
            } else if u.role == Role::Sound && u.near.is_none() {
                3
            } else {
                2
            }
        };
        let size = |i: usize| {
            let b = c.units[i].variants[0].bounds;
            b.width * b.height
        };
        let standing = |i: usize| c.units[i].target.point(c.scene).map_or(f64::INFINITY, |p| c.scene.forward() * p.x);
        let mut seq = order.to_vec();
        seq.sort_by(|&a, &b| {
            rank(a)
                .cmp(&rank(b))
                .then_with(|| {
                    match mode {
                        Sequence::Reading => None,
                        Sequence::Big => size(b).partial_cmp(&size(a)),
                        Sequence::Speaker => standing(a).partial_cmp(&standing(b)),
                    }
                    .unwrap_or(std::cmp::Ordering::Equal)
                })
                .then_with(|| c.units[a].order.cmp(&c.units[b].order))
        });
        seq
    }

    fn search(&mut self, order: &[usize]) -> Result<(Layout, f64)> {
        let mut best = Vec::new();
        let mut cost = f64::INFINITY;
        for mode in [Sequence::Reading, Sequence::Big, Sequence::Speaker] {
            if mode == Sequence::Big && (order.len() < 2 || cost < 1000.) {
                continue;
            }
            if mode == Sequence::Speaker && (order.len() < 2 || !self.has_crossing(&best)) {
                continue;
            }
            let sequence = self.sequence(order, mode);
            for bias in BIASES {
                self.bias = bias;
                let mut run = Vec::with_capacity(order.len());
                for &index in &sequence {
                    run.push(self.best(index, &run, None, None)?)
                }
                self.improve(&mut run)?;
                if bias != 1. {
                    self.bias = 1.;
                    self.improve(&mut run)?
                }
                let score = self.total(&run)?;
                if score < cost - 1e-9 {
                    cost = score;
                    best = run;
                }
            }
        }
        if order.len() > 1 {
            for _ in 0..3 {
                let Some(next) = self.replace_pair(&best)? else { break };
                best = next;
                self.improve(&mut best)?;
            }
            for _ in 0..2 {
                let Some(next) = self.reorder(&best)? else { break };
                best = next;
                self.improve(&mut best)?;
            }
        }
        let cost = self.total(&best)?;
        Ok((best, cost))
    }
}
