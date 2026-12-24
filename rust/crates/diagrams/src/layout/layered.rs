//! One graph in one direction. The work runs with ranks going down and
//! their order going across, and turns to the direction at the end.
use super::{
    Area, Extent, Routed,
    compound::{Graph, Placed, Spacing},
    cross::{Across, Band},
    order::order_ranks,
    rank::{Flow, flows, ranks},
    route::{Paths, room_for_tracks},
    straighten::Straighten,
};
use crate::{
    drawing::{Pt, pt},
    model::Direction,
};
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Kind {
    Node(usize),
    /// A point of an edge over more than one rank.
    Point,
    /// The point where the label of its edge stands.
    Label,
    /// A point of an invisible edge, there while the ranks are ordered.
    Strut,
    /// Keeps a rank that a group crosses with nothing of its own.
    Room,
}

/// What stands in a rank.
pub(super) struct Item {
    pub kind: Kind,
    pub rank: usize,
    /// Size across the ranks and along them.
    pub cross: f64,
    pub along: f64,
    pub cluster: Option<usize>,
    pub margin: f64,
    pub x: f64,
    pub y: f64,
}

impl Item {
    fn new(kind: Kind, rank: usize, cluster: Option<usize>) -> Self {
        Self { kind, rank, cross: 0., along: 0., cluster, margin: 0., x: 0., y: 0. }
    }

    /// Half the room kept free beside it.
    pub fn half(&self, node_sep: f64) -> f64 {
        self.margin
            + match self.kind {
                Kind::Node(_) | Kind::Label => node_sep / 2.,
                Kind::Point | Kind::Strut => node_sep / 4.,
                Kind::Room => 0.,
            }
    }

    /// Nothing but a point.
    pub fn is_bare(&self) -> bool {
        !matches!(self.kind, Kind::Node(_) | Kind::Label)
    }
}

/// The items in their ranks. The first ones are the nodes, in order.
pub(super) struct Grid<'a> {
    pub graph: &'a Graph,
    pub flows: Vec<Flow<'a>>,
    pub items: Vec<Item>,
    /// The points of each edge between its ends, downwards.
    pub points: Vec<Range<usize>>,
    pub ranks: Vec<Vec<usize>>,
    /// The groups around each group and itself, from the outside in.
    chains: Vec<Vec<usize>>,
    /// First and last rank of each group, and the groups as they are met.
    spans: Vec<Option<(usize, usize)>>,
    groups: Vec<usize>,
}

impl<'a> Grid<'a> {
    fn new(graph: &'a Graph, sideways: bool) -> Self {
        let chains: Vec<Vec<usize>> = (0..graph.clusters.len())
            .map(|c| {
                let mut chain: Vec<usize> = graph.around(Some(c)).collect();
                chain.reverse();
                chain
            })
            .collect();
        let flows = flows(graph);
        let rank = ranks(graph, &flows);
        let turned = |(w, h): (f64, f64)| if sideways { (h, w) } else { (w, h) };
        let mut items: Vec<Item> = Vec::with_capacity(graph.nodes.len() + 2 * flows.len());
        for (i, n) in graph.nodes.iter().enumerate() {
            let (cross, along) = turned((n.w, n.h));
            items.push(Item { cross, along, margin: n.margin, ..Item::new(Kind::Node(i), rank[i], n.cluster) });
        }
        let shared = |a: Option<usize>, b: Option<usize>| {
            let (a, b) = (&chains[a?], &chains[b?]);
            a.iter().zip(b).take_while(|(a, b)| a == b).last().map(|(&g, _)| g)
        };
        let points = flows
            .iter()
            .map(|f| {
                let first = items.len();
                let cluster = shared(items[f.from].cluster, items[f.to].cluster);
                let (top, bottom) = (rank[f.from], rank[f.to]);
                let kind = if f.edge.invisible { Kind::Strut } else { Kind::Point };
                items.extend((top + 1..bottom).map(|r| Item::new(kind, r, cluster)));
                if let Some(size) = f.edge.label {
                    let (cross, along) = turned(size);
                    let label = &mut items[first + (bottom - top).div_ceil(2) - 1];
                    *label = Item { kind: Kind::Label, cross, along, ..*label };
                }
                first..items.len()
            })
            .collect();
        let count = rank.iter().max().map_or(1, |r| r + 1);
        let spans = vec![None; chains.len()];
        let mut grid = Self { graph, flows, items, points, ranks: vec![], chains, spans, groups: vec![] };
        grid.keep_room();
        grid.ranks = vec![Vec::new(); count];
        for (i, it) in grid.items.iter().enumerate() {
            grid.ranks[it.rank].push(i);
        }
        grid
    }

    /// Find the ranks of each group and fill those where it holds nothing.
    fn keep_room(&mut self) {
        for it in self.items.iter().filter(|it| it.kind != Kind::Strut) {
            for &g in it.cluster.map_or(&[][..], |c| &self.chains[c]) {
                match &mut self.spans[g] {
                    Some((first, last)) => (*first, *last) = ((*first).min(it.rank), (*last).max(it.rank)),
                    None => {
                        self.spans[g] = Some((it.rank, it.rank));
                        self.groups.push(g);
                    }
                }
            }
        }
        let mut filled: Vec<Vec<bool>> =
            self.spans.iter().map(|s| s.map_or(vec![], |(first, last)| vec![false; last - first + 1])).collect();
        let fill = |filled: &mut Vec<Vec<bool>>, chain: &[usize], rank: usize| {
            for &g in chain {
                let place = self.spans[g].and_then(|(first, _)| rank.checked_sub(first));
                if let Some(slot) = place.and_then(|p| filled[g].get_mut(p)) {
                    *slot = true;
                }
            }
        };
        for it in &self.items {
            fill(&mut filled, self.chain(it.cluster), it.rank);
        }
        let mut rooms = Vec::new();
        for &g in &self.groups {
            let (first, last) = self.spans[g].unwrap_or_default();
            for rank in first..=last {
                if !filled[g][rank - first] {
                    rooms.push(Item::new(Kind::Room, rank, Some(g)));
                    fill(&mut filled, &self.chains[g], rank);
                }
            }
        }
        self.items.extend(rooms);
    }

    fn chain(&self, cluster: Option<usize>) -> &[usize] {
        cluster.map_or(&[], |c| &self.chains[c])
    }

    /// Order the ranks and tell what each item is linked to. The points of
    /// invisible edges leave afterwards, so that nothing keeps room for a
    /// line that is not drawn.
    fn order(&mut self) -> Vec<Vec<usize>> {
        let mut links = Vec::new();
        let mut shown = Vec::new();
        let mut hidden = Vec::new();
        for (f, points) in self.flows.iter().zip(&self.points) {
            let first = links.len();
            let mut last = f.from;
            for next in points.clone().chain([f.to]) {
                links.push((last, next));
                last = next;
            }
            if !f.edge.invisible {
                shown.extend_from_slice(&links[first..]);
            } else {
                hidden.push((f.from, f.to));
            }
        }
        order_ranks(&mut self.ranks, &self.items, &links, &self.chains);
        for rank in &mut self.ranks {
            rank.retain(|&i| self.items[i].kind != Kind::Strut);
        }
        let mut linked = vec![Vec::new(); self.items.len()];
        for (a, b) in shown.into_iter().chain(hidden) {
            linked[a].push(b);
            linked[b].push(a);
        }
        linked
    }

    /// Stand every item on the line of its rank.
    fn stand(&mut self, lines: &[f64]) {
        for it in &mut self.items {
            it.y = lines[it.rank];
        }
    }
}

/// How far an outline reaches along the ranks, `dx` off its middle.
pub(super) fn reach(extent: Extent, dx: f64, half_cross: f64, half_along: f64) -> f64 {
    let off = dx / half_cross;
    match extent {
        Extent::Box => half_along,
        Extent::Diamond => half_along * (1. - off.abs()).max(0.05),
        Extent::Round => half_along * (1. - off * off).max(0.01).sqrt(),
    }
}

/// Room that a group takes before its first rank and after its last, with
/// the groups inside that end there too.
#[derive(Clone, Copy, Default)]
struct Rims {
    before: f64,
    after: f64,
}

/// The largest extent of what is seen.
#[derive(Clone, Copy)]
struct Bounds {
    x0: f64,
    y0: f64,
    x1: f64,
    y1: f64,
}

impl Bounds {
    const NONE: Self = Self { x0: f64::INFINITY, y0: f64::INFINITY, x1: f64::NEG_INFINITY, y1: f64::NEG_INFINITY };

    fn grow(&mut self, x0: f64, y0: f64, x1: f64, y1: f64) {
        let (x0, y0) = (self.x0.min(x0), self.y0.min(y0));
        *self = Self { x0, y0, x1: self.x1.max(x1), y1: self.y1.max(y1) };
    }
}

pub(super) fn layered(graph: &Graph, direction: Direction, spacing: Spacing) -> Placed {
    let sideways = direction.sideways();
    let mut grid = Grid::new(graph, sideways);
    let linked = grid.order();
    let pad = spacing.pad;
    let mut groups = grid.groups.clone();
    groups.sort_by_key(|&g| std::cmp::Reverse(grid.chains[g].len()));
    let band = |g: usize| {
        let title = &graph.clusters[g];
        let (before, least) = if sideways { (pad + title.title_h, title.title_h) } else { (pad, title.title_w) };
        Band { before, after: pad, least: least + 2. * pad }
    };
    let (ranks, chains, node_sep) = (&grid.ranks, &grid.chains, spacing.node);
    Across { items: &mut grid.items, ranks, linked: &linked, chains, node_sep }.solve(&groups, band);
    Straighten { ranks, linked: &linked, chains, node_sep, pad }.run(&mut grid.items, |node, it| match node.kind {
        Kind::Node(n) => {
            let n = &graph.nodes[n];
            n.extent == Extent::Box || (n.side_ports && it.rank > node.rank)
        }
        _ => false,
    });

    let depth_of = |rank: &Vec<usize>| rank.iter().map(|&i| grid.items[i].along).fold(0., f64::max);
    let depths: Vec<f64> = grid.ranks.iter().map(depth_of).collect();
    let rims = rims(&grid, &groups, direction, pad);
    let mut lines = lines(&grid, &rims, &depths, spacing.rank);

    // A gap that holds legs across deepens to fit them. Where they run
    // does not depend on the depth of the ranks.
    let mut paths = Paths::new(&grid, spacing.node);
    let mut push = 0.;
    for r in 0..lines.len() {
        if r > 0 {
            let room = lines[r] - lines[r - 1] - depths[r - 1] / 2. - depths[r] / 2. + push;
            push += (room_for_tracks(paths.tracks[r - 1], spacing.rank) - room).max(0.);
        }
        lines[r] += push;
    }
    grid.stand(&lines);
    let mut nudged = false;
    for (node, it) in graph.nodes.iter().zip(&mut grid.items) {
        if let Some(by) = node.nudge {
            let by = inward(by, direction);
            it.x += by.x;
            it.y += by.y;
            nudged = true;
        }
    }
    if nudged {
        paths = Paths::new(&grid, spacing.node);
    }

    let boxes = boxes(&grid, &groups, &rims, &lines, &depths, band);
    let routes = paths.routes(&grid, &lines, &depths, spacing.rank);

    let seen = |it: &Item| match it.kind {
        Kind::Node(n) => !graph.nodes[n].nameless,
        kind => kind == Kind::Label,
    };
    let mut all = Bounds::NONE;
    for it in grid.items.iter().filter(|it| seen(it)) {
        let (dx, dy) = (it.cross / 2., it.along / 2.);
        all.grow(it.x - dx - it.margin, it.y - dy, it.x + dx + it.margin, it.y + dy);
    }
    for (_, b) in &boxes {
        all.grow(b.x, b.y, b.x + b.w, b.y + b.h);
    }
    for (_, r) in &routes {
        for p in r.ortho.iter().chain(&r.via).chain([&r.start, &r.end]) {
            all.grow(p.x, p.y, p.x, p.y);
        }
    }
    if !all.x0.is_finite() {
        all = Bounds { x0: 0., y0: 0., x1: 0., y1: 0. };
    }
    let (across, down) = (all.x1 - all.x0, all.y1 - all.y0);
    let turned = |p: Pt| {
        let (x, y) = (p.x - all.x0, p.y - all.y0);
        match direction {
            Direction::Tb => pt(x, y),
            Direction::Bt => pt(x, down - y),
            Direction::Lr => pt(y, x),
            Direction::Rl => pt(down - y, x),
        }
    };
    let turned_box = |b: Area| {
        let (a, c) = (turned(pt(b.x, b.y)), turned(pt(b.x + b.w, b.y + b.h)));
        Area { x: a.x.min(c.x), y: a.y.min(c.y), w: (c.x - a.x).abs(), h: (c.y - a.y).abs() }
    };
    let turned_route = |r: Routed| Routed {
        start: turned(r.start),
        end: turned(r.end),
        start_dir: outward(r.start_dir, direction),
        end_dir: outward(r.end_dir, direction),
        via: r.via.into_iter().map(turned).collect(),
        ortho: r.ortho.into_iter().map(turned).collect(),
        label: r.label.map(turned),
        direction: r.direction,
    };
    let (width, height) = if sideways { (down, across) } else { (across, down) };
    let nodes = graph.nodes.iter().zip(&grid.items).enumerate().map(|(i, (n, it))| {
        let at = turned(pt(it.x, it.y));
        (i, Area { x: at.x, y: at.y, w: n.w, h: n.h })
    });
    Placed {
        width,
        height,
        nodes: nodes.collect(),
        clusters: boxes.into_iter().map(|(g, b)| (g, turned_box(b))).collect(),
        edges: routes.into_iter().map(|(id, r)| (id, turned_route(r))).collect(),
    }
}

/// The room at both ends of each group. Its title stands at the top of the
/// box: before the first rank, after the last when they run up, and across
/// them when they run sideways.
fn rims(grid: &Grid<'_>, groups: &[usize], direction: Direction, pad: f64) -> Vec<Rims> {
    let mut rims = vec![Rims::default(); grid.spans.len()];
    for &g in groups {
        let title = grid.graph.clusters[g].title_h;
        let rim = &mut rims[g];
        rim.before += if direction == Direction::Tb { pad + title } else { pad };
        rim.after += if direction == Direction::Bt { pad + title } else { pad };
        let rim = *rim;
        let parent = grid.graph.clusters[g].parent.filter(|&p| p != g);
        if let Some((p, own, whole)) = parent.and_then(|p| Some((p, grid.spans[g]?, grid.spans[p]?))) {
            if own.0 == whole.0 {
                rims[p].before = rims[p].before.max(rim.before);
            }
            if own.1 == whole.1 {
                rims[p].after = rims[p].after.max(rim.after);
            }
        }
    }
    rims
}

/// The middle line of each rank.
fn lines(grid: &Grid<'_>, rims: &[Rims], depths: &[f64], rank_sep: f64) -> Vec<f64> {
    let mut room = vec![Rims::default(); depths.len()];
    for (rim, span) in rims.iter().zip(&grid.spans) {
        if let Some((first, last)) = *span {
            room[first].before = room[first].before.max(rim.before);
            room[last].after = room[last].after.max(rim.after);
        }
    }
    let mut y = room[0].before + depths[0] / 2.;
    let mut lines = vec![y];
    for r in 1..depths.len() {
        let gap = (rank_sep / 2.).max(room[r - 1].after + room[r].before + rank_sep / 4.);
        y += depths[r - 1] / 2. + gap + depths[r] / 2.;
        lines.push(y);
    }
    lines
}

/// The box of each group around what it holds.
fn boxes(
    grid: &Grid<'_>,
    groups: &[usize],
    rims: &[Rims],
    lines: &[f64],
    depths: &[f64],
    band: impl Fn(usize) -> Band,
) -> Vec<(usize, Area)> {
    let nodes = &grid.graph.nodes;
    // What a group holds, along the ranks only what was moved by hand.
    let mut held = vec![Bounds::NONE; rims.len()];
    for it in grid.ranks.iter().flatten().map(|&i| &grid.items[i]) {
        let moved = matches!(it.kind, Kind::Node(n) if nodes[n].nudge.is_some() && !nodes[n].nameless);
        let (y0, y1) =
            if moved { (it.y - it.along / 2., it.y + it.along / 2.) } else { (f64::INFINITY, f64::NEG_INFINITY) };
        for &g in grid.chain(it.cluster) {
            held[g].grow(it.x - it.cross / 2., y0, it.x + it.cross / 2., y1);
        }
    }
    let mut out = Vec::with_capacity(groups.len());
    for &g in groups {
        let (first, last) = grid.spans[g].unwrap_or_default();
        let (room, rim, inside) = (band(g), rims[g], held[g]);
        let x0 = inside.x0 - room.before;
        let mut x1 = inside.x1 + room.after;
        if x1 - x0 < room.least {
            x1 = x0 + room.least;
        }
        let y0 = (lines[first] - depths[first] / 2. - rim.before).min(inside.y0 - rim.before);
        let y1 = (lines[last] + depths[last] / 2. + rim.after).max(inside.y1 + rim.after);
        let area = Area { x: x0, y: y0, w: x1 - x0, h: y1 - y0 };
        if let Some(p) = grid.graph.clusters[g].parent {
            held[p].grow(area.x, f64::INFINITY, area.x + area.w, f64::NEG_INFINITY);
        }
        out.push((g, area));
    }
    out
}

/// A move in the final drawing as a move with the ranks going down.
fn inward(d: Pt, direction: Direction) -> Pt {
    match direction {
        Direction::Tb => d,
        Direction::Bt => pt(d.x, -d.y),
        Direction::Lr => pt(d.y, d.x),
        Direction::Rl => pt(d.y, -d.x),
    }
}

/// A unit vector turned like the points.
fn outward(d: Pt, direction: Direction) -> Pt {
    match direction {
        Direction::Tb => d,
        Direction::Bt => pt(d.x, -d.y),
        Direction::Lr => pt(d.y, d.x),
        Direction::Rl => pt(-d.y, d.x),
    }
}
