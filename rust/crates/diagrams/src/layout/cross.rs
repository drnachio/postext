//! Places across the ranks. A group is a band as wide as what it holds, the
//! same in every rank it crosses. Bands are solved from the innermost out:
//! the loose items and inner bands of a level are packed from the left, then
//! pulled toward what they are linked to, once from each side, and averaged.
use super::{layered::Item, places};
use std::collections::VecDeque;

/// Rounds that go to the mean of the pulls, and those after them that go to
/// the median, which lines a chain up with one of its ends.
const MEAN_ROUNDS: usize = 40;
const MEDIAN_ROUNDS: usize = 8;

/// Room around what a group holds.
pub(super) struct Band {
    pub before: f64,
    pub after: f64,
    pub least: f64,
}

/// A loose item or an inner band.
struct Entry {
    width: f64,
    /// Half the room kept free beside it.
    half: f64,
    left: f64,
    /// Neighbours on both sides and how far apart the left edges stay.
    before: Vec<(usize, f64)>,
    after: Vec<(usize, f64)>,
    pulls: Vec<Pull>,
    weight: f64,
}

/// A link to an item of another entry.
struct Pull {
    entry: usize,
    /// Of both ends, from the left of their entries.
    there: f64,
    here: f64,
    weight: f64,
}

pub(super) struct Across<'a> {
    pub items: &'a mut [Item],
    pub ranks: &'a [Vec<usize>],
    /// What each item is linked to.
    pub linked: &'a [Vec<usize>],
    pub chains: &'a [Vec<usize>],
    pub node_sep: f64,
}

impl Across<'_> {
    /// Set `x` of every item. `band` tells the room around a group.
    pub fn solve(&mut self, groups: &[usize], band: impl Fn(usize) -> Band) {
        let mut widths = vec![0.; self.chains.len()];
        // While the levels are solved `x` counts from the left edge of the
        // last band solved around an item.
        for &g in groups {
            let room = band(g);
            let (members, width) = self.level(Some(g), &widths);
            let whole = room.before + width + room.after;
            let mut shift = room.before;
            if whole < room.least {
                shift += (room.least - whole) / 2.;
            }
            widths[g] = whole.max(room.least);
            for (it, x) in members {
                self.items[it].x = x + shift;
            }
        }
        for (it, x) in self.level(None, &widths).0 {
            self.items[it].x = x;
        }
    }

    /// Where the items of a level stand from its left edge, and its width.
    fn level(&self, level: Option<usize>, widths: &[f64]) -> (Vec<(usize, f64)>, f64) {
        const NONE: usize = usize::MAX;
        let depth = level.map_or(0, |g| self.chains[g].len());
        let mut entries: Vec<Entry> = Vec::new();
        let mut bands = vec![NONE; self.chains.len()];
        // The entry of each item and where its middle stands in it.
        let mut held = vec![(NONE, 0.); self.items.len()];
        let mut members = Vec::new();
        for rank in self.ranks {
            let mut last = NONE;
            for &i in rank {
                let it = &self.items[i];
                let chain = it.cluster.map_or(&[][..], |c| &self.chains[c]);
                if level.is_some() && chain.get(depth - 1).copied() != level {
                    continue;
                }
                let child = chain.get(depth).copied();
                let known = child.map_or(NONE, |g| bands[g]);
                let e = if known == NONE { entries.len() } else { known };
                if known == NONE {
                    let (width, half) = match child {
                        Some(g) => (widths[g], self.node_sep / 2.),
                        None => (it.cross, it.half(self.node_sep)),
                    };
                    let (before, after, pulls) = (vec![], vec![], vec![]);
                    entries.push(Entry { width, half, left: 0., before, after, pulls, weight: 0. });
                    if let Some(g) = child {
                        bands[g] = e;
                    }
                }
                held[i] = (e, if child.is_some() { it.x } else { it.cross / 2. });
                members.push(i);
                if last != e && last != NONE {
                    let gap = entries[last].width + entries[last].half + entries[e].half;
                    entries[last].after.push((e, gap));
                    entries[e].before.push((last, gap));
                }
                last = e;
            }
        }
        for &i in &members {
            let (e, here) = held[i];
            for &other in &self.linked[i] {
                let (entry, there) = held[other];
                if entry == NONE || entry == e {
                    continue;
                }
                // The more of a link is edge, the harder it pulls.
                let weight = match (self.items[i].is_bare(), self.items[other].is_bare()) {
                    (true, true) => 8.,
                    (false, false) => 1.,
                    _ => 2.,
                };
                entries[e].pulls.push(Pull { entry, there, here, weight });
                entries[e].weight += weight;
            }
        }
        settle(&mut entries);
        let min = entries.iter().map(|e| e.left).fold(f64::INFINITY, f64::min);
        let max = entries.iter().map(|e| e.left + e.width).fold(f64::NEG_INFINITY, f64::max);
        let (min, max) = if min.is_finite() { (min, max) } else { (0., 0.) };
        let out = members.iter().map(|&i| (i, entries[held[i].0].left - min + held[i].1)).collect();
        (out, max - min)
    }
}

/// The entries from left to right. One left over by a circle comes last.
fn from_left(entries: &[Entry]) -> Vec<usize> {
    let mut waits: Vec<usize> = entries.iter().map(|e| e.before.len()).collect();
    let mut queue: VecDeque<usize> = (0..entries.len()).filter(|&e| waits[e] == 0).collect();
    let mut sorted = Vec::with_capacity(entries.len());
    while let Some(e) = queue.pop_front() {
        sorted.push(e);
        for &(next, _) in &entries[e].after {
            waits[next] -= 1;
            if waits[next] == 0 {
                queue.push_back(next);
            }
        }
    }
    sorted.extend((0..entries.len()).filter(|&e| waits[e] > 0));
    sorted
}

/// Pack the entries and pull them toward what they are linked to.
fn settle(entries: &mut [Entry]) {
    let sorted = from_left(entries);
    for &e in &sorted {
        entries[e].left = entries[e].before.iter().fold(0., |l, &(p, gap)| f64::max(l, entries[p].left + gap));
    }
    let mut wish = vec![0.; entries.len()];
    let (mut low, mut high) = (wish.clone(), wish.clone());
    let mut wanted: Vec<(f64, f64)> = Vec::new();
    for round in 0..MEAN_ROUNDS + MEDIAN_ROUNDS {
        for (wish, e) in wish.iter_mut().zip(entries.iter()) {
            let pulls = e.pulls.iter().map(|p| (entries[p.entry].left + p.there - p.here, p.weight));
            *wish = if e.pulls.is_empty() {
                e.left
            } else if round < MEAN_ROUNDS {
                pulls.fold(0., |sum, (x, w)| sum + x * w) / e.weight
            } else {
                wanted.clear();
                wanted.extend(pulls);
                wanted.sort_unstable_by(|a, b| places(a.0, b.0));
                let mut met = 0.;
                let half = wanted.iter().find(|(_, w)| {
                    met += w;
                    met * 2. >= e.weight
                });
                half.unwrap_or(&wanted[0]).0
            };
        }
        low.fill(f64::NEG_INFINITY);
        high.fill(f64::INFINITY);
        for &e in &sorted {
            low[e] = entries[e].before.iter().fold(wish[e], |l, &(p, gap)| l.max(low[p] + gap));
        }
        for &e in sorted.iter().rev() {
            high[e] = entries[e].after.iter().fold(wish[e], |l, &(s, gap)| l.min(high[s] - gap));
        }
        // Half a step, or the two ends of a chain swing past each other.
        for (i, e) in entries.iter_mut().enumerate() {
            e.left = (e.left + (low[i] + high[i]) / 2.) / 2.;
        }
    }
}
