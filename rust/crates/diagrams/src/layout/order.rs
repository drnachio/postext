//! The order of each rank. Sweeps down and up sort every rank by where its
//! neighbours stand, and two side by side trade places while that cuts
//! crossings. A group keeps together in every rank and the groups keep one
//! order among themselves. The best order seen stays.
use super::{
    layered::{Item, Kind},
    places,
};

struct Orders<'a> {
    items: &'a [Item],
    /// The groups around each group and itself, from the outside in.
    chains: &'a [Vec<usize>],
    up: Vec<Vec<usize>>,
    down: Vec<Vec<usize>>,
    /// Place of each item in its rank.
    place: Vec<usize>,
    /// One order of the groups for all ranks.
    turn: Vec<f64>,
}

/// What is sorted as one: a loose item, or a group and what it holds.
struct Entry {
    key: f64,
    part: Part,
}

enum Part {
    Loose([usize; 1]),
    Group(usize, Vec<usize>),
}

impl Part {
    fn items(&self) -> &[usize] {
        match self {
            Self::Loose(item) => item,
            Self::Group(_, items) => items,
        }
    }
}

/// Sort `ranks` in place.
pub(super) fn order_ranks(ranks: &mut [Vec<usize>], items: &[Item], links: &[(usize, usize)], chains: &[Vec<usize>]) {
    let mut up = vec![Vec::new(); items.len()];
    let mut down = vec![Vec::new(); items.len()];
    for &(high, low) in links {
        down[high].push(low);
        up[low].push(high);
    }
    let (place, turn) = (vec![0; items.len()], vec![0.; chains.len()]);
    let mut o = Orders { items, chains, up, down, place, turn };
    o.take_turns(ranks, true);
    let mut keys = vec![None; items.len()];
    for rank in ranks.iter_mut() {
        for (i, &it) in rank.iter().enumerate() {
            let own = if let Kind::Node(n) = items[it].kind { n as f64 } else { (1000 + i) as f64 };
            let above = &o.up[it];
            let sum: usize = above.iter().map(|&p| o.place[p]).sum();
            keys[it] = Some(if above.is_empty() { own } else { sum as f64 / above.len() as f64 + own * 1e-4 });
        }
        o.sort(rank, &keys);
    }
    o.take_turns(ranks, false);
    let mut best = ranks.to_vec();
    let mut fewest = o.crossings(ranks);
    o.trade(ranks);
    let mut keep = |o: &Orders<'_>, ranks: &[Vec<usize>]| {
        let crossed = o.crossings(ranks);
        if crossed < fewest {
            fewest = crossed;
            best.clone_from_slice(ranks);
        }
        fewest
    };
    let mut left = keep(&o, ranks);
    for sweep in 0..24 {
        if left == 0 {
            break;
        }
        let count = ranks.len();
        for i in 1..count {
            let downward = sweep % 2 == 0;
            let rank = &mut ranks[if downward { i } else { count - 1 - i }];
            for &it in rank.iter() {
                keys[it] = o.median(if downward { &o.up[it] } else { &o.down[it] });
            }
            o.sort(rank, &keys);
        }
        o.trade(ranks);
        o.take_turns(ranks, false);
        left = keep(&o, ranks);
    }
    ranks.clone_from_slice(&best);
}

impl Orders<'_> {
    fn chain(&self, item: usize) -> &[usize] {
        self.items[item].cluster.map_or(&[], |c| &self.chains[c])
    }

    /// Order the groups by where their items stand on the average, at
    /// `first` by where the source names their nodes.
    fn take_turns(&mut self, ranks: &[Vec<usize>], first: bool) {
        let mut sums = vec![(0., 0.); self.chains.len()];
        for rank in ranks {
            for (i, &it) in rank.iter().enumerate() {
                let at = match self.items[it].kind {
                    Kind::Node(n) if first => n as f64,
                    _ if first => continue,
                    _ if rank.len() > 1 => i as f64 / (rank.len() - 1) as f64,
                    _ => 0.5,
                };
                for &g in self.chain(it) {
                    sums[g].0 += at;
                    sums[g].1 += 1.;
                }
            }
        }
        for (turn, (sum, count)) in self.turn.iter_mut().zip(sums) {
            if count > 0. {
                *turn = sum / count;
            }
        }
    }

    /// The median place, the mean of the middle two of an even number.
    fn median(&self, items: &[usize]) -> Option<f64> {
        if let &[one] = items {
            return Some(self.place[one] as f64);
        }
        let mut all: Vec<usize> = items.iter().map(|&n| self.place[n]).collect();
        all.sort_unstable();
        let half = all.len() / 2;
        match all.len() {
            0 => None,
            n if n % 2 == 1 => Some(all[half] as f64),
            _ => Some((all[half - 1] + all[half]) as f64 / 2.),
        }
    }

    /// Sort a rank by `keys`. An item without one keeps to its place.
    fn sort(&mut self, rank: &mut [usize], keys: &[Option<f64>]) {
        self.sort_level(rank, keys, 0);
        for (i, &it) in rank.iter().enumerate() {
            self.place[it] = i;
        }
    }

    fn sort_level(&self, list: &mut [usize], keys: &[Option<f64>], depth: usize) {
        let group = |it: usize| self.chain(it).get(depth).copied();
        let key = |it: usize| keys[it].unwrap_or(self.place[it] as f64);
        if list.iter().all(|&it| group(it).is_none()) {
            list.sort_by(|&a, &b| places(key(a), key(b)));
            return;
        }
        let mut entries: Vec<Entry> = Vec::with_capacity(list.len());
        // The groups met and their entries.
        let mut met: Vec<(usize, usize)> = Vec::new();
        for &it in list.iter() {
            let Some(g) = group(it) else {
                entries.push(Entry { key: key(it), part: Part::Loose([it]) });
                continue;
            };
            let at = met.iter().rev().find(|m| m.0 == g).map(|m| m.1);
            if let Some(Part::Group(_, items)) = at.map(|e| &mut entries[e].part) {
                items.push(it);
            } else {
                met.push((g, entries.len()));
                entries.push(Entry { key: 0., part: Part::Group(g, vec![it]) });
            }
        }
        for e in &mut entries {
            let Part::Group(_, items) = &mut e.part else { continue };
            let (sum, known) =
                items.iter().filter_map(|&it| keys[it]).fold((0., 0), |(sum, n), key| (sum + key, n + 1));
            e.key = if known == 0 {
                items.iter().map(|&it| self.place[it]).sum::<usize>() as f64 / items.len() as f64
            } else {
                sum / f64::from(known)
            };
            self.sort_level(items, keys, depth + 1);
        }
        entries.sort_by(|a, b| places(a.key, b.key));
        // The slots of the groups are dealt out again in their one order.
        let of_group = |e: &Entry| if let Part::Group(g, _) = e.part { Some(self.turn[g]) } else { None };
        let mut groups: Vec<(f64, &Entry)> = entries.iter().filter_map(|e| Some((of_group(e)?, e))).collect();
        groups.sort_by(|a, b| places(a.0, b.0));
        let mut groups = groups.into_iter().map(|(_, e)| e);
        let sorted = entries.iter().flat_map(|e| {
            let dealt = if let Part::Group(..) = e.part { groups.next() } else { None };
            dealt.unwrap_or(e).part.items()
        });
        for (slot, &it) in list.iter_mut().zip(sorted) {
            *slot = it;
        }
    }

    /// How many pairs of links cross.
    fn crossings(&self, ranks: &[Vec<usize>]) -> usize {
        let mut total = 0;
        let mut tree: Vec<usize> = Vec::new();
        for pair in ranks.windows(2) {
            // Upper ends met so far, counted in a Fenwick tree.
            tree.clear();
            tree.resize(pair[0].len() + 1, 0);
            let mut met = 0;
            for &it in &pair[1] {
                for &p in &self.up[it] {
                    let mut at = self.place[p] + 1;
                    total += met;
                    while at > 0 {
                        total -= tree[at];
                        at &= at - 1;
                    }
                }
                for &p in &self.up[it] {
                    let mut at = self.place[p] + 1;
                    met += 1;
                    while at < tree.len() {
                        tree[at] += 1;
                        at = (at | (at - 1)) + 1;
                    }
                }
            }
        }
        total
    }

    /// Whether the links of two neighbours cross less the other way round.
    fn better_traded(&self, left: usize, right: usize) -> bool {
        let (mut now, mut then) = (0, 0);
        for side in [&self.up, &self.down] {
            for &a in &side[left] {
                for &b in &side[right] {
                    now += usize::from(self.place[b] < self.place[a]);
                    then += usize::from(self.place[a] < self.place[b]);
                }
            }
        }
        then < now
    }

    /// Neighbours of one group trade places while that cuts crossings.
    fn trade(&mut self, ranks: &mut [Vec<usize>]) {
        // A rank is looked at again once it or one beside it has changed.
        let mut stale = vec![true; ranks.len()];
        for _ in 0..12 {
            for r in 0..ranks.len() {
                if !std::mem::take(&mut stale[r]) {
                    continue;
                }
                let rank = &mut ranks[r];
                let mut improved = false;
                for i in 1..rank.len() {
                    let (u, v) = (rank[i - 1], rank[i]);
                    if self.items[u].cluster == self.items[v].cluster && self.better_traded(u, v) {
                        rank.swap(i - 1, i);
                        self.place[v] = i - 1;
                        self.place[u] = i;
                        improved = true;
                    }
                }
                if improved {
                    let end = stale.len().min(r + 2);
                    stale[r.saturating_sub(1)..end].fill(true);
                }
            }
            if !stale.contains(&true) {
                break;
            }
        }
    }
}
