//! A last pass across the ranks. An item moves onto the line of one it is
//! linked to when that lines up more of its edges and the room beside it
//! allows. It keeps its place in the rank and stays inside its groups and
//! out of the others.
use super::layered::{Item, Kind};

pub(super) struct Straighten<'a> {
    pub ranks: &'a [Vec<usize>],
    pub linked: &'a [Vec<usize>],
    pub chains: &'a [Vec<usize>],
    pub node_sep: f64,
    pub pad: f64,
}

impl Straighten<'_> {
    /// `adapts` tells whether the port of the first item, a node, slides
    /// toward the second on its own. Lining up with such a node counts less.
    pub fn run(&self, items: &mut [Item], adapts: impl Fn(&Item, &Item) -> bool) {
        for _ in 0..4 {
            let spans = self.spans(items);
            let mut moved = false;
            for rank in self.ranks {
                for (at, &i) in rank.iter().enumerate() {
                    if items[i].kind == Kind::Room || self.linked[i].is_empty() {
                        continue;
                    }
                    if let Some(x) = self.better(items, &spans, rank, at, &adapts) {
                        items[i].x = x;
                        moved = true;
                    }
                }
            }
            if !moved {
                break;
            }
        }
    }

    fn chain(&self, it: &Item) -> &[usize] {
        it.cluster.map_or(&[], |c| &self.chains[c])
    }

    /// What each group holds across all its ranks.
    fn spans(&self, items: &[Item]) -> Vec<Option<(f64, f64)>> {
        let mut spans: Vec<Option<(f64, f64)>> = vec![None; self.chains.len()];
        for it in self.ranks.iter().flatten().map(|&i| &items[i]).filter(|it| it.kind != Kind::Room) {
            let (a, b) = (it.x - it.cross / 2. - it.margin, it.x + it.cross / 2. + it.margin);
            for &g in self.chain(it) {
                spans[g] = Some(spans[g].map_or((a, b), |(low, high)| (low.min(a), high.max(b))));
            }
        }
        spans
    }

    /// A line for the item at a place of its rank that straightens more.
    fn better(
        &self,
        items: &[Item],
        spans: &[Option<(f64, f64)>],
        rank: &[usize],
        at: usize,
        adapts: impl Fn(&Item, &Item) -> bool,
    ) -> Option<f64> {
        let it = &items[rank[at]];
        let own = self.chain(it);
        // The outermost group of a neighbour that does not hold the item.
        let other = |n: &Item| self.chain(n).iter().find(|g| !own.contains(g)).and_then(|&g| spans[g]);
        let solid = |i: &&usize| items[**i].kind != Kind::Room;
        let half = it.half(self.node_sep);
        let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
        if let Some(n) = rank[..at].iter().rev().find(solid).map(|&i| &items[i]) {
            let wall = match other(n) {
                Some((_, right)) => right + self.pad + self.node_sep / 2.,
                None => n.x + n.cross / 2. + n.half(self.node_sep),
            };
            low = wall + it.cross / 2. + half;
        }
        if let Some(n) = rank[at + 1..].iter().find(solid).map(|&i| &items[i]) {
            let wall = match other(n) {
                Some((left, _)) => left - self.pad - self.node_sep / 2.,
                None => n.x - n.cross / 2. - n.half(self.node_sep),
            };
            high = wall - it.cross / 2. - half;
        }
        for (left, right) in own.iter().filter_map(|&g| spans[g]) {
            low = low.max(left + it.cross / 2. + it.margin);
            high = high.min(right - it.cross / 2. - it.margin);
        }
        let ends = || self.linked[rank[at]].iter().map(|&o| &items[o]);
        let lined = |x: f64| {
            ends()
                .filter(|o| (o.x - x).abs() < 0.5)
                .fold(0., |sum, o| sum + if matches!(o.kind, Kind::Node(_)) && adapts(o, it) { 0.4 } else { 1. })
        };
        let now = lined(it.x);
        let (mut best, mut most) = (it.x, now);
        for x in ends().map(|o| o.x) {
            let step = (x - it.x).abs();
            if step < 0.5 || step > self.node_sep * 3. || x < low - 0.01 || x > high + 0.01 {
                continue;
            }
            let n = lined(x);
            if n > most {
                (best, most) = (x, n);
            }
        }
        (best != it.x && most > now + 0.01).then_some(best)
    }
}
