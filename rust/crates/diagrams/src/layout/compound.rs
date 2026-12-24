//! Groups with a direction of their own. Such a group is laid out alone and
//! stands in its parent's layout as one node of its size. What it holds then
//! moves to where that node stands, and an edge that ends inside goes on
//! from the rim of the group to its node.
use super::{Area, Extent, Routed, layered::layered};
use crate::{
    drawing::{Pt, pt},
    model::Direction,
};

/// Groups that are followed upwards from one inside.
const DEEPEST: usize = 64;

/// A graph whose parts refer to each other by their places in the lists.
pub(super) struct Graph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub clusters: Vec<Cluster>,
}

#[derive(Clone, Default)]
pub(super) struct Node {
    pub w: f64,
    pub h: f64,
    pub cluster: Option<usize>,
    pub extent: Extent,
    pub margin: f64,
    pub side_ports: bool,
    pub nudge: Option<Pt>,
    /// Its name is empty. The drawing does not widen for it.
    pub nameless: bool,
}

/// An edge between two different nodes.
#[derive(Clone)]
pub(super) struct Edge {
    /// Its number in the whole graph.
    pub id: usize,
    pub from: usize,
    pub to: usize,
    pub min_len: usize,
    pub label: Option<(f64, f64)>,
    pub invisible: bool,
}

#[derive(Clone)]
pub(super) struct Cluster {
    pub parent: Option<usize>,
    pub direction: Option<Direction>,
    pub title_w: f64,
    pub title_h: f64,
}

#[derive(Clone, Copy)]
pub(super) struct Spacing {
    pub node: f64,
    pub rank: f64,
    pub pad: f64,
}

/// Where the parts of a graph stand, by their places in its lists. Edges go
/// by their number in the whole graph.
#[derive(Default)]
pub(super) struct Placed {
    pub width: f64,
    pub height: f64,
    pub nodes: Vec<(usize, Area)>,
    pub clusters: Vec<(usize, Area)>,
    pub edges: Vec<(usize, Routed)>,
}

impl Graph {
    /// A group and those around it, from the inside out.
    pub fn around(&self, cluster: Option<usize>) -> impl Iterator<Item = usize> {
        std::iter::successors(cluster, |&c| self.clusters[c].parent).take(DEEPEST)
    }

    /// The part of the graph that `nodes` and `clusters` name. Clusters
    /// that stay out are forgotten by what they held.
    fn part(&self, nodes: &[usize], clusters: &[usize]) -> Self {
        let mut place = vec![None; self.clusters.len()];
        for (i, &c) in clusters.iter().enumerate() {
            place[c] = Some(i);
        }
        let kept = |c: Option<usize>| c.and_then(|c| place[c]);
        Self {
            nodes: nodes
                .iter()
                .map(|&n| Node { cluster: kept(self.nodes[n].cluster), ..self.nodes[n].clone() })
                .collect(),
            edges: vec![],
            clusters: clusters
                .iter()
                .map(|&c| Cluster { parent: kept(self.clusters[c].parent), ..self.clusters[c].clone() })
                .collect(),
        }
    }
}

/// A group laid out alone.
struct Block {
    cluster: usize,
    direction: Direction,
    /// Places in the whole graph of the nodes and clusters it holds.
    nodes: Vec<usize>,
    clusters: Vec<usize>,
    inner: Placed,
}

/// Lay a graph out, with each group that turns laid out in its direction.
pub(super) fn place(graph: &Graph, direction: Direction, spacing: Spacing) -> Placed {
    let turned = |c: usize| graph.clusters[c].direction.filter(|&d| d != direction);
    let mut blocks: Vec<Block> = Vec::new();
    let mut block_at = vec![None; graph.clusters.len()];
    for (c, group) in graph.clusters.iter().enumerate() {
        let outermost = !graph.around(group.parent).any(|c| turned(c).is_some());
        if let Some(direction) = turned(c).filter(|_| outermost) {
            block_at[c] = Some(blocks.len());
            blocks.push(Block { cluster: c, direction, nodes: vec![], clusters: vec![], inner: Placed::default() });
        }
    }
    if blocks.is_empty() {
        return layered(graph, direction, spacing);
    }
    let block_of = |c: Option<usize>| graph.around(c).filter_map(|c| block_at[c]).last();

    let mut outer_clusters = Vec::new();
    for c in (0..graph.clusters.len()).filter(|&c| block_at[c].is_none()) {
        match block_of(Some(c)) {
            Some(b) => blocks[b].clusters.push(c),
            None => outer_clusters.push(c),
        }
    }
    // The place of each node in the part that holds it.
    let node_block: Vec<Option<usize>> = graph.nodes.iter().map(|n| block_of(n.cluster)).collect();
    let mut outer_nodes = Vec::new();
    let mut place_in = vec![0; graph.nodes.len()];
    for (n, block) in node_block.iter().enumerate() {
        let list = block.map_or(&mut outer_nodes, |b| &mut blocks[b].nodes);
        place_in[n] = list.len();
        list.push(n);
    }

    let mut parent = graph.part(&outer_nodes, &outer_clusters);
    let ends = |e: &Edge| {
        let end = |n: usize| node_block[n].map_or(place_in[n], |b| outer_nodes.len() + b);
        (end(e.from), end(e.to))
    };
    let mut crossing = Vec::new();
    for e in &graph.edges {
        let (from, to) = ends(e);
        if from != to {
            parent.edges.push(Edge { from, to, ..e.clone() });
            crossing.push(e);
        }
    }
    for (i, block) in blocks.iter_mut().enumerate() {
        let mut own = graph.part(&block.nodes, &block.clusters);
        own.edges = graph
            .edges
            .iter()
            .filter(|e| node_block[e.from] == Some(i) && node_block[e.to] == Some(i))
            .map(|e| Edge { from: place_in[e.from], to: place_in[e.to], ..e.clone() })
            .collect();
        block.inner = place(&own, block.direction, spacing);
        let title = &graph.clusters[block.cluster];
        parent.nodes.push(Node {
            w: block.inner.width.max(title.title_w) + 2. * spacing.pad,
            h: block.inner.height + 2. * spacing.pad + title.title_h,
            cluster: title.parent.and_then(|p| outer_clusters.iter().position(|&c| c == p)),
            ..Node::default()
        });
    }
    let outer = layered(&parent, direction, spacing);

    let mut out = Placed { width: outer.width, height: outer.height, ..Placed::default() };
    out.clusters.extend(outer.clusters.iter().map(|&(c, area)| (outer_clusters[c], area)));
    let mut areas = vec![Area::default(); graph.nodes.len()];
    let mut rims = vec![Area::default(); blocks.len()];
    for &(n, area) in &outer.nodes {
        match outer_nodes.get(n) {
            Some(&n) => {
                areas[n] = area;
                out.nodes.push((n, area));
            }
            None => rims[n - outer_nodes.len()] = area,
        }
    }
    for (block, rim) in blocks.iter_mut().zip(&mut rims) {
        let (left, top) = (rim.x - rim.w / 2., rim.y - rim.h / 2.);
        let inner = std::mem::take(&mut block.inner);
        let dx = left + spacing.pad + (rim.w - 2. * spacing.pad - inner.width) / 2.;
        let dy = top + spacing.pad + graph.clusters[block.cluster].title_h;
        *rim = Area { x: left, y: top, ..*rim };
        out.clusters.push((block.cluster, *rim));
        let shift = |a: Area| Area { x: a.x + dx, y: a.y + dy, ..a };
        out.clusters.extend(inner.clusters.into_iter().map(|(c, a)| (block.clusters[c], shift(a))));
        for (n, area) in inner.nodes {
            areas[block.nodes[n]] = shift(area);
            out.nodes.push((block.nodes[n], shift(area)));
        }
        for (id, mut r) in inner.edges {
            let ends = [&mut r.start, &mut r.end].into_iter();
            for p in ends.chain(&mut r.label).chain(&mut r.via).chain(&mut r.ortho) {
                *p = pt(p.x + dx, p.y + dy);
            }
            r.direction = r.direction.or(Some(block.direction));
            out.edges.push((id, r));
        }
    }
    let mut routes = outer.edges.into_iter().peekable();
    for e in crossing {
        let Some((id, mut r)) = routes.next_if(|(id, _)| *id == e.id) else { continue };
        if let Some(b) = node_block[e.to] {
            r = enter(r, areas[e.to], rims[b], false);
        }
        if let Some(b) = node_block[e.from] {
            r = enter(r, areas[e.from], rims[b], true);
        }
        out.edges.push((id, r));
    }
    out
}

/// A route that meets the rim of a group carried on to a node inside. The
/// last run of the orthogonal one moves across to the line of the node, so
/// it turns outside the group and goes straight in, clear of the title.
/// With `start` the edge leaves the node.
fn enter(mut r: Routed, node: Area, block: Area, start: bool) -> Routed {
    let tip = if start { r.start } else { r.end };
    let way = if start { pt(-r.start_dir.x, -r.start_dir.y) } else { r.end_dir };
    let vertical = way.y.abs() >= way.x.abs();
    let sign = if (if vertical { way.y } else { way.x }) < 0. { -1. } else { 1. };
    let along = |p: Pt| if vertical { p.y } else { p.x };
    let side = |p: Pt| if vertical { p.x } else { p.y };
    let at = |along: f64, side: f64| if vertical { pt(side, along) } else { pt(along, side) };
    let near = |a: f64, b: f64| (a - b).abs() < 0.5;
    let (middle, depth, across) = if vertical { (node.y, node.h, node.x) } else { (node.x, node.w, node.y) };
    let face = middle - sign * depth / 2.;
    let end = at(face, across);
    // Walked toward the group.
    let mut line = std::mem::take(&mut r.ortho);
    if start {
        line.reverse();
    }
    let last = line.len().saturating_sub(1);
    let turns = |line: &[Pt]| {
        last >= 2 && near(side(line[last - 1]), side(tip)) && near(along(line[last - 2]), along(line[last - 1]))
    };
    if near(side(tip), across) {
        line.truncate(last);
    } else if turns(&line) {
        line[last - 1] = at(along(line[last - 1]), across);
        line.truncate(last);
    } else if last == 1 {
        let turn = (along(line[0]) + along(tip)) / 2.;
        line.truncate(1);
        line.extend([at(turn, side(line[0])), at(turn, across)]);
    } else {
        // Halfway between the rim and the node, inside the group.
        let (low, room) = if vertical { (block.y, block.h) } else { (block.x, block.w) };
        let turn = ((along(tip) + face) / 2.).max(low).min(low + room);
        line.extend([at(turn, side(tip)), at(turn, across)]);
    }
    line.push(end);
    let rim = at(along(tip), across);
    if start {
        line.reverse();
        r.via.insert(0, rim);
        r.start = end;
        r.start_dir = at(-sign, 0.);
    } else {
        r.via.push(rim);
        r.end = end;
        r.end_dir = at(sign, 0.);
    }
    r.ortho = line;
    r
}
