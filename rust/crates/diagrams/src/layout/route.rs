//! The routes of the edges. An edge leaves its node through a port, spread
//! along the side in the order of where the edges go, passes its points in
//! the ranks between and enters its target likewise. A port of a box stands
//! over where its edge goes when the box reaches that far. The outer ways
//! out of a decision leave from its side corners and turn once. Legs across
//! run in the gap between two ranks, each on a track that no other shares.
use super::{
    Extent, Routed,
    layered::{Grid, Item, Kind, reach},
    places,
};
use crate::drawing::{Pt, pt};
use std::collections::VecDeque;

/// Tracks keep off the rims of their gap, so that an edge runs straight into
/// its node far enough for an arrow head.
fn clear(rank_sep: f64) -> f64 {
    rank_sep * 0.35
}

fn track_step(rank_sep: f64) -> f64 {
    rank_sep * 0.2
}

/// How deep a gap must be to hold `tracks`.
pub(super) fn room_for_tracks(tracks: usize, rank_sep: f64) -> f64 {
    if tracks == 0 { 0. } else { 2. * clear(rank_sep) + (tracks - 1) as f64 * track_step(rank_sep) }
}

/// The corner of a decision that an edge leaves from.
#[derive(Clone, Copy, PartialEq)]
enum Corner {
    Left,
    Right,
}

impl Corner {
    fn sign(self) -> f64 {
        if self == Self::Left { -1. } else { 1. }
    }
}

/// What is known of an edge across the ranks.
#[derive(Clone, Default)]
struct Path {
    /// Where it leaves the upper node and enters the lower one.
    out: f64,
    into: f64,
    corner: Option<Corner>,
    /// The track of each leg that runs across.
    tracks: Vec<Option<usize>>,
}

/// An edge at the side of a node and where it goes.
#[derive(Clone, Copy)]
struct Port {
    edge: usize,
    toward: f64,
}

/// A leg across the gap below a rank.
struct Leg {
    edge: usize,
    at: usize,
    low: f64,
    high: f64,
    from: f64,
    to: f64,
}

impl Leg {
    fn holds(&self, x: f64) -> bool {
        x > self.low + 0.5 && x < self.high - 0.5
    }

    /// Crossings when it runs above `other`.
    fn cost_above(&self, other: &Self) -> usize {
        usize::from(self.holds(other.from)) + usize::from(other.holds(self.to))
    }
}

/// The paths of all edges across the ranks.
pub(super) struct Paths {
    paths: Vec<Path>,
    /// How many tracks the gap below each rank holds.
    pub tracks: Vec<usize>,
}

impl Paths {
    pub fn new(grid: &Grid<'_>, node_sep: f64) -> Self {
        let mut paths = vec![Path::default(); grid.flows.len()];
        let mut below = vec![Vec::new(); grid.graph.nodes.len()];
        let mut above = below.clone();
        for (edge, f) in grid.flows.iter().enumerate().filter(|(_, f)| !f.edge.invisible) {
            let points = &grid.items[grid.points[edge].clone()];
            let toward = |it: Option<&Item>, end: usize| it.unwrap_or(&grid.items[end]).x;
            below[f.from].push(Port { edge, toward: toward(points.first(), f.to) });
            above[f.to].push(Port { edge, toward: toward(points.last(), f.from) });
        }
        for (node, (below, above)) in below.into_iter().zip(above).enumerate() {
            let below = corners(grid, node, sorted(below), &mut paths);
            for (edge, x) in spread(grid, node, &below, true, node_sep) {
                paths[edge].out = x;
            }
            for (edge, x) in spread(grid, node, &sorted(above), false, node_sep) {
                paths[edge].into = x;
            }
        }
        let mut legs: Vec<Vec<Leg>> = grid.ranks.iter().map(|_| vec![]).collect();
        for (edge, (f, path)) in grid.flows.iter().zip(&mut paths).enumerate().filter(|(_, (f, _))| !f.edge.invisible) {
            let mut from = path.out;
            for (at, to) in grid.items[grid.points[edge].clone()].iter().map(|it| it.x).chain([path.into]).enumerate() {
                path.tracks.push(None);
                if (from - to).abs() >= 0.5 && (at > 0 || path.corner.is_none()) {
                    let gap = grid.items[f.from].rank + at;
                    legs[gap].push(Leg { edge, at, low: from.min(to), high: from.max(to), from, to });
                }
                from = to;
            }
        }
        let tracks = legs
            .into_iter()
            .map(|mut legs| {
                legs.sort_by(|p, q| places(p.low, q.low).then(places(p.high, q.high)));
                let tracks = share_out(&legs, node_sep * 0.15);
                for (leg, &track) in legs.iter().zip(&tracks) {
                    paths[leg.edge].tracks[leg.at] = Some(track);
                }
                tracks.iter().max().map_or(0, |t| t + 1)
            })
            .collect();
        Self { paths, tracks }
    }

    /// The routes of the drawn edges by their numbers, with the middle
    /// `lines` of the ranks and their `depths`.
    pub fn routes(&self, grid: &Grid<'_>, lines: &[f64], depths: &[f64], rank_sep: f64) -> Vec<(usize, Routed)> {
        let height = |gap: usize, track: usize| {
            let (top, bottom) = (lines[gap] + depths[gap] / 2., lines[gap + 1] - depths[gap + 1] / 2.);
            let (n, t) = (self.tracks[gap] as f64, track as f64);
            let (low, high) = (top + clear(rank_sep), bottom - clear(rank_sep));
            if n > 1. && high - low >= (n - 1.) * track_step(rank_sep) - 0.01 {
                low + ((high - low) * t) / (n - 1.)
            } else {
                top + ((bottom - top) * (t + 1.)) / (n + 1.)
            }
        };
        let depth = |node: usize, x: f64| {
            let it = &grid.items[node];
            reach(grid.graph.nodes[node].extent, x - it.x, it.cross / 2., it.along / 2.)
        };
        let mut out = Vec::new();
        for (edge, (f, path)) in grid.flows.iter().zip(&self.paths).enumerate() {
            if f.edge.invisible {
                continue;
            }
            let (from, to) = (&grid.items[f.from], &grid.items[f.to]);
            let start = pt(path.out, if path.corner.is_some() { from.y } else { from.y + depth(f.from, path.out) });
            let end = pt(path.into, to.y - depth(f.to, path.into));
            let between = &grid.items[grid.points[edge].clone()];
            let mut via: Vec<Pt> = between.iter().map(|it| pt(it.x, it.y)).collect();

            let mut ortho = vec![start];
            let mut a = start;
            for (at, &b) in via.iter().chain([&end]).enumerate() {
                if at == 0 && path.corner.is_some() {
                    turn(&mut ortho, pt(b.x, a.y));
                } else if let Some(track) = path.tracks[at] {
                    let y = height(from.rank + at, track);
                    turn(&mut ortho, pt(a.x, y));
                    turn(&mut ortho, pt(b.x, y));
                }
                turn(&mut ortho, b);
                a = b;
            }
            let label = match between.iter().find(|it| it.kind == Kind::Label) {
                Some(it) => pt(it.x, it.y),
                None if via.is_empty() => pt((start.x + end.x) / 2., (start.y + end.y) / 2.),
                // The middle of all points, both ends counted.
                None => via[via.len() / 2],
            };
            let leaves = path.corner.map_or(pt(0., 1.), |c| pt(c.sign(), 0.));
            let (mut start, mut end, mut start_dir, mut end_dir) = (start, end, leaves, pt(0., 1.));
            if f.reversed {
                (start, end) = (end, start);
                (start_dir, end_dir) = (pt(0., -1.), pt(-leaves.x, -leaves.y));
                via.reverse();
                ortho.reverse();
            }
            let label = Some(label);
            out.push((f.edge.id, Routed { start, end, start_dir, end_dir, via, ortho, label, direction: None }));
        }
        out
    }
}

/// The ports of a side in the order of where their edges go.
fn sorted(mut ports: Vec<Port>) -> Vec<Port> {
    ports.sort_by(|p, q| places(p.toward, q.toward));
    ports
}

/// Let the outer ways out of a decision leave from its corners, toward what
/// stands beyond them only. Gives back the ports that stay below.
fn corners(grid: &Grid<'_>, node: usize, mut ports: Vec<Port>, paths: &mut [Path]) -> Vec<Port> {
    if !grid.graph.nodes[node].side_ports || ports.len() < 2 {
        return ports;
    }
    let it = &grid.items[node];
    for (port, corner) in [(ports[0], Corner::Left), (ports[ports.len() - 1], Corner::Right)] {
        let sign = corner.sign();
        if sign * (port.toward - it.x) <= it.cross / 2. {
            continue;
        }
        // Nothing of the rank stands between the corner and the edge.
        let rim = it.x + sign * it.cross / 2.;
        let (a, b) = (rim.min(port.toward), rim.max(port.toward));
        let free = grid.ranks[it.rank].iter().filter(|&&o| o != node).map(|&o| &grid.items[o]).all(|o| {
            let half = o.cross / 2. + o.margin;
            o.kind == Kind::Room || o.x + half <= a - 1. || o.x - half >= b + 1.
        });
        if free {
            paths[port.edge].corner = Some(corner);
            paths[port.edge].out = rim;
        }
    }
    ports.retain(|p| paths[p.edge].corner.is_none());
    ports
}

/// Where the edges of `ports` meet the side of a node.
fn spread(grid: &Grid<'_>, node: usize, ports: &[Port], below: bool, node_sep: f64) -> Vec<(usize, f64)> {
    let (it, n) = (&grid.items[node], &grid.graph.nodes[node]);
    let decision = below && n.side_ports;
    let round = n.extent != Extent::Box && !decision;
    let count = ports.len();
    if count == 0 {
        return vec![];
    }
    let room = it.cross
        * match (round, decision) {
            (true, _) => 0.3,
            (_, true) => 0.94,
            _ => 0.7,
        };
    let step = if count > 1 { (room / (count - 1) as f64).min(node_sep * 0.6) } else { 0. };
    let mut at: Vec<f64> = (0..count).map(|i| it.x + (i as f64 - (count - 1) as f64 / 2.) * step).collect();
    if !round {
        // Over where each edge goes, `step` apart, if the box is wide enough.
        let (low, high) = (it.x - room / 2., it.x + room / 2.);
        let mut want: Vec<f64> = ports.iter().map(|p| p.toward.max(low).min(high)).collect();
        for i in 1..count {
            want[i] = want[i].max(want[i - 1] + step);
        }
        for i in (0..count - 1).rev() {
            want[i] = want[i].min(want[i + 1] - step);
        }
        if want[0] >= low - 0.01 && want[count - 1] <= high + 0.01 {
            at = want;
        }
    }
    ports.iter().map(|p| p.edge).zip(at).collect()
}

/// A track for each leg of a gap, sorted from the left. Of two that overlap
/// the one that crosses less so runs above, else the one further left.
fn share_out(legs: &[Leg], near: f64) -> Vec<usize> {
    let mut below = vec![Vec::new(); legs.len()];
    let mut waits = vec![0; legs.len()];
    for (x, p) in legs.iter().enumerate() {
        for (y, q) in legs.iter().enumerate().skip(x + 1) {
            if q.low >= p.high + near {
                break;
            }
            if p.low >= q.high + near {
                continue;
            }
            let (high, low) = if q.cost_above(p) < p.cost_above(q) { (y, x) } else { (x, y) };
            below[high].push(low);
            waits[low] += 1;
        }
    }
    let mut track = vec![0; legs.len()];
    let mut done = vec![false; legs.len()];
    let mut queue: VecDeque<usize> = (0..legs.len()).filter(|&l| waits[l] == 0).collect();
    let mut first = 0;
    loop {
        let leg = match queue.pop_front() {
            Some(l) if done[l] => continue,
            Some(l) => l,
            // Wishes that go round in a circle: the first leg left is next.
            None => {
                while done.get(first) == Some(&true) {
                    first += 1;
                }
                if first == legs.len() {
                    return track;
                }
                first
            }
        };
        done[leg] = true;
        for &m in below[leg].iter().filter(|&&m| !done[m]) {
            track[m] = track[m].max(track[leg] + 1);
            waits[m] -= 1;
            if waits[m] == 0 {
                queue.push_back(m);
            }
        }
    }
}

/// Go on to `p`, without the points where the route does not turn.
fn turn(line: &mut Vec<Pt>, p: Pt) {
    let same = |a: f64, b: f64| (a - b).abs() < 0.01;
    if let Some(&b) = line.last() {
        if same(b.x, p.x) && same(b.y, p.y) {
            return;
        }
        if let Some(a) = line.len().checked_sub(2).map(|i| line[i])
            && ((same(a.x, b.x) && same(b.x, p.x)) || (same(a.y, b.y) && same(b.y, p.y)))
        {
            line.pop();
        }
    }
    line.push(p);
}
