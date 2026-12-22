//! Constrained dynamic programming for one prepared line and font.
//! Search heights in ascending order, preserving the first predecessor
//! for equal costs and the first occurrence of a break signature.
use super::{LineChoice, LineSettings, RankedLine, check, table::Table};
use crate::{CancellationToken, Error, Result};
use std::{ops::Range, sync::OnceLock};

const HEIGHTS: usize = 16;
const FACTORS: [f64; 5] = [0.85, 0.95, 1.05, 1.15, 1.3];
const MAX_VISITS: usize = 1 << 25;
fn square(x: f64) -> f64 {
    x * x
}

fn profile(i: usize, n: usize) -> f64 {
    if n <= 1 {
        return 1.;
    }
    let y = ((i as f64 + 0.5) / n as f64) * 2. - 1.;
    let k = n as f64 / (n as f64 + 0.8);
    pxfm::f_pow((1. - pxfm::f_pow((y * k).abs(), 2.2)).max(0.), 1. / 2.2)
}

fn bands(n: usize) -> &'static [f64] {
    static PROFILES: OnceLock<[[f64; HEIGHTS]; HEIGHTS]> = OnceLock::new();
    let cache = PROFILES
        .get_or_init(|| std::array::from_fn(|r| std::array::from_fn(|i| if i <= r { profile(i, r + 1) } else { 0. })));
    &cache[n - 1][..n]
}

#[derive(Default)]
pub(super) struct Scratch {
    current: Vec<f64>,
    next: Vec<f64>,
    previous: Vec<u16>,
    cuts: Vec<usize>,
    visits: usize,
}

#[derive(Clone, Copy)]
struct Trial<'a> {
    bands: &'a [f64],
    width: f64,
    limit: f64,
    weight: f64,
    cancel: Option<&'a CancellationToken>,
}

impl Scratch {
    fn best<M: FnMut(Range<usize>) -> Result<f64>>(
        &mut self,
        table: &mut Table<'_, M>,
        trial: Trial<'_>,
    ) -> Result<bool> {
        let Trial { bands, width, limit, weight, cancel } = trial;
        let n = bands.len();
        let p = table.points.len();
        let stride = p + 1;
        self.current.resize(stride, f64::INFINITY);
        self.current.fill(f64::INFINITY);
        self.current[0] = 0.;
        self.next.resize(stride, f64::INFINITY);
        self.previous.resize(n * stride, 0);
        let factor = 12. / n as f64;
        for (i, &fraction) in bands.iter().enumerate() {
            check(cancel)?;
            let target = width * fraction;
            let last = i + 1 == n;
            let available = p - (n - i - 1);
            self.next.fill(f64::INFINITY);
            for j in i..available {
                let base = self.current[j];
                if !base.is_finite() {
                    continue;
                }
                let until = table.until(j).min(available);
                if last && until != p {
                    continue;
                }
                // On an unbounded last line, no earlier width can stop
                // this row before the final break.
                let first = if last && limit.is_infinite() { p - 1 } else { j };
                for k in first..until {
                    self.visits += 1;
                    if self.visits > MAX_VISITS {
                        return Err(Error::Limit("balloon line search"));
                    }
                    if self.visits.is_multiple_of(256) {
                        check(cancel)?
                    }
                    let w = table.width(j, k)?;
                    let length = w.pixels;
                    if !last || k + 1 == p {
                        let mut cost =
                            factor * square((length - target) / width) + table.points[k].penalty * weight + w.lone;
                        if length > width * 1.15 {
                            cost += 5. * (length / width - 1.15) + 1.
                        }
                        if length > limit {
                            cost += 20. * ((length - limit) / limit) + 20.
                        }
                        if last && n >= 2 {
                            let ratio = length / target;
                            if ratio < 0.5 {
                                cost += 6. * (0.5 - ratio)
                            }
                        }
                        let value = base + cost;
                        if value < self.next[k + 1] {
                            self.next[k + 1] = value;
                            self.previous[i * stride + k + 1] = j as u16;
                        }
                    }
                    if length > width * 2.6 && length > limit {
                        break;
                    }
                }
            }
            std::mem::swap(&mut self.current, &mut self.next);
        }
        if !self.current[p].is_finite() {
            return Ok(false);
        }
        self.cuts.resize(n, 0);
        let mut k = p;
        for i in (0..n).rev() {
            self.cuts[i] = k - 1;
            k = self.previous[i * stride + k] as usize;
        }
        Ok(true)
    }
}

// Cached terms are kept separate to preserve the published order of
// floating-point additions when the aspect target changes.
pub(super) struct Group {
    choice: LineChoice,
    peak: f64,
    deviation: f64,
    penalty: f64,
}

impl Group {
    fn same(&self, cuts: &[usize]) -> bool {
        self.choice.lines.len() == cuts.len() && self.choice.lines.iter().zip(cuts).all(|(line, &k)| line.boundary == k)
    }

    fn from_cuts<M: FnMut(Range<usize>) -> Result<f64>>(
        table: &mut Table<'_, M>,
        cuts: &[usize],
        s: LineSettings,
        profile: &[f64],
        cancel: Option<&CancellationToken>,
    ) -> Result<Self> {
        let n = cuts.len();
        let mut j = 0;
        let mut penalty = 0.;
        let mut alone = 0.;
        let mut word_cuts = 0;
        let mut peak = 1e-6_f64;
        let mut lines = Vec::with_capacity(n);
        for (i, &k) in cuts.iter().enumerate() {
            if i.is_multiple_of(32) {
                check(cancel)?;
            }
            let w = table.width(j, k)?;
            let point = table.points[k];
            lines.push(RankedLine {
                units: table.start(j)..point.end,
                width: w.pixels,
                boundary: k,
                lone_penalty: w.lone,
            });
            if i + 1 < n {
                penalty += point.penalty;
                word_cuts += usize::from(point.in_word);
            }
            alone += w.lone;
            peak = peak.max(w.pixels);
            j = k + 1;
        }
        penalty *= s.weight();
        let aspect = peak / ((n - 1) as f64 * s.pitch + s.em);
        let middle = profile[(n - 1) / 2];
        let mut deviation = 0.;
        for (line, &fraction) in lines.iter().zip(profile) {
            deviation += square(line.width / peak - (fraction / middle).min(1.));
        }
        let choice = LineChoice { lines: lines.into(), aspect, score: 0., break_cost: penalty + alone, word_cuts };
        Ok(Self { choice, peak, deviation: 8. * deviation / n as f64, penalty })
    }

    fn score(&self, s: LineSettings, cjk: bool, aspect: f64, limit: f64) -> f64 {
        let lines = &self.choice.lines;
        let n = lines.len();
        let short = n == 1
            && if s.vertical { self.peak <= limit } else { self.peak <= if cjk { 5.5 * s.em } else { 7. * s.em } };
        let mut score = if short { 0.15 } else { 4. } * square(super::ratio::log(self.choice.aspect / aspect));
        score += self.deviation;
        if n >= 2 {
            let last = lines[n - 1].width / self.peak;
            if last < 0.45 {
                score += 6. * (0.45 - last)
            }
            let first = lines[0].width / self.peak;
            if first < 0.3 {
                score += 3. * (0.3 - first)
            }
        }
        if n == 1 && self.peak > 10. * s.em {
            score += 0.5
        }
        if n > 5 {
            score += 0.3 * (n - 5) as f64
        }
        score += self.penalty;
        for line in lines.iter() {
            if line.width > limit + 0.5 {
                score += 20. * ((line.width - limit) / s.em)
            }
            score += line.lone_penalty;
        }
        score
    }
}

pub(super) fn generate<M: FnMut(Range<usize>) -> Result<f64>>(
    table: &mut Table<'_, M>,
    s: LineSettings,
    work: &mut Scratch,
    limit: f64,
    cancel: Option<&CancellationToken>,
) -> Result<Vec<Group>> {
    let total = table.total(cancel)?;
    if total == 0. {
        return Ok(Vec::new());
    }
    let forced = table.forced;
    let bound = ((total / (1.5 * s.em)).ceil() as usize).saturating_add(forced);
    let maximum = forced.max(HEIGHTS.min(table.points.len()).min(bound));
    let mut groups = Vec::new();
    work.visits = 0;
    for n in forced..=maximum {
        check(cancel)?;
        let extra;
        let profile = if n <= HEIGHTS {
            bands(n)
        } else {
            extra = (0..n).map(|i| profile(i, n)).collect::<Vec<_>>();
            &extra
        };
        let mean = profile.iter().sum::<f64>() / n as f64;
        let base = total / n as f64 / mean;
        if !base.is_finite() || base <= 0. {
            return Err(Error::Layout("invalid dialogue width".into()));
        }
        if n == forced {
            // The only possible arrangement uses every forced break
            // and no other break. It survives if the widest trial can
            // reach each one before the oversize-prefix stop condition.
            let width = (base * FACTORS[FACTORS.len() - 1]).min(limit);
            let mut j = 0;
            work.cuts.clear();
            for k in 0..table.points.len() {
                if k % 64 == 0 {
                    check(cancel)?
                }
                if table.points[k].forced {
                    work.cuts.push(k);
                    j = k + 1;
                } else if limit.is_finite() {
                    let advance = table.width(j, k)?.pixels;
                    if advance > width * 2.6 && advance > limit {
                        break;
                    }
                }
            }
            if work.cuts.len() == n {
                groups.push(Group::from_cuts(table, &work.cuts, s, profile, cancel)?)
            }
            continue;
        }
        let start = groups.len();
        let mut last = 0.;
        for factor in FACTORS {
            let width = (base * factor).min(limit);
            if width == last {
                continue;
            }
            last = width;
            let trial = Trial { bands: profile, width, limit, weight: s.weight(), cancel };
            if work.best(table, trial)? && !groups[start..].iter().any(|g| g.same(&work.cuts)) {
                groups.push(Group::from_cuts(table, &work.cuts, s, profile, cancel)?)
            }
        }
    }
    Ok(groups)
}

pub(super) fn rescore(
    output: &mut Vec<LineChoice>,
    groups: &[Group],
    s: LineSettings,
    cjk: bool,
    aspect: f64,
    limit: f64,
) -> Result<()> {
    let mut scores = [0.; HEIGHTS * FACTORS.len()];
    for (group, value) in groups.iter().zip(&mut scores) {
        *value = group.score(s, cjk, aspect, limit);
        if !value.is_finite() {
            return Err(Error::Layout("invalid dialogue cost".into()));
        }
    }
    output.clear();
    output.extend(groups.iter().zip(scores).map(|(g, score)| LineChoice { score, ..g.choice.clone() }));
    // Stable sort preserves discovery order for exact ties.
    output.sort_by(|a, b| a.score.partial_cmp(&b.score).unwrap().then(a.lines.len().cmp(&b.lines.len())));
    Ok(())
}

#[cfg(test)]
mod tests;
