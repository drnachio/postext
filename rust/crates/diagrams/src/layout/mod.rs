//! The layered layout of graph diagrams. Cycles are broken, nodes ranked,
//! ranks ordered to cut crossings, and edges routed between them.
use crate::{drawing::Pt, model::Direction};
use std::{cmp::Ordering, collections::BTreeMap};

mod compound;
mod cross;
mod layered;
mod order;
mod rank;
mod route;
mod straighten;

/// How far a node reaches along the ranks away from its middle.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum Extent {
    #[default]
    Box,
    Diamond,
    Round,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct NodeIn {
    pub id: String,
    pub w: f64,
    pub h: f64,
    pub cluster: Option<String>,
    pub extent: Extent,
    /// Room kept free on both sides across the ranks.
    pub margin: f64,
    /// A decision: with several ways out, the outer ones leave from its
    /// side corners.
    pub side_ports: bool,
}

/// An edge. Its number is its place in the list.
#[derive(Clone, Debug, Default)]
pub(crate) struct EdgeIn {
    pub from: String,
    pub to: String,
    pub min_len: usize,
    /// Width and height of the label.
    pub label: Option<(f64, f64)>,
    /// Ranks and orders its ends but takes no room and is not routed.
    pub invisible: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct ClusterIn {
    pub id: String,
    pub parent: Option<String>,
    pub direction: Option<Direction>,
    pub title_w: f64,
    pub title_h: f64,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LayoutOptions {
    pub direction: Direction,
    pub node_sep: f64,
    pub rank_sep: f64,
    pub cluster_pad: f64,
    /// Nodes moved by hand, in pixels of the final drawing.
    pub nudge: BTreeMap<String, Pt>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Area {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

/// An edge in the final drawing.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Routed {
    /// Where it leaves its source and enters its target.
    pub start: Pt,
    pub end: Pt,
    /// Unit vectors of travel there.
    pub start_dir: Pt,
    pub end_dir: Pt,
    /// Points it passes in the ranks between.
    pub via: Vec<Pt>,
    /// The orthogonal route: start, corners and end.
    pub ortho: Vec<Pt>,
    pub label: Option<Pt>,
    /// The direction it was laid out in, when a group sets its own.
    pub direction: Option<Direction>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct LayoutOut {
    pub width: f64,
    pub height: f64,
    /// Centres and sizes, in the order of the reference's map.
    pub nodes: Vec<(String, Area)>,
    /// Boxes from their top left corner.
    pub clusters: Vec<(String, Area)>,
    /// By number of the edge. An invisible one has none.
    pub edges: BTreeMap<usize, Routed>,
}

/// Order two places. Both zeros are the same, and what is no number stands
/// last.
fn places(a: f64, b: f64) -> Ordering {
    (a + 0.).total_cmp(&(b + 0.))
}

/// Place a graph. A group with a direction of its own is laid out in it.
pub(crate) fn layered_compound(
    nodes: &[NodeIn],
    edges: &[EdgeIn],
    clusters: &[ClusterIn],
    options: &LayoutOptions,
) -> LayoutOut {
    let named = |ids: &mut dyn Iterator<Item = &str>| -> BTreeMap<String, usize> {
        ids.enumerate().map(|(i, id)| (id.to_owned(), i)).collect()
    };
    let node_at = named(&mut nodes.iter().map(|n| n.id.as_str()));
    let cluster_at = named(&mut clusters.iter().map(|c| c.id.as_str()));
    let cluster = |id: &Option<String>| id.as_ref().and_then(|id| cluster_at.get(id).copied());
    let graph = compound::Graph {
        nodes: nodes
            .iter()
            .enumerate()
            .map(|(i, n)| compound::Node {
                w: n.w,
                h: n.h,
                cluster: cluster(&n.cluster),
                extent: n.extent,
                margin: n.margin,
                side_ports: n.side_ports,
                nameless: n.id.is_empty(),
                nudge: options.nudge.get(&n.id).copied().filter(|_| node_at[&n.id] == i),
            })
            .collect(),
        edges: edges
            .iter()
            .enumerate()
            .filter_map(|(id, e)| {
                let (from, to) = (*node_at.get(&e.from)?, *node_at.get(&e.to)?);
                let min_len = e.min_len.clamp(1, 1000);
                let label = e.label.filter(|_| !e.invisible);
                (from != to).then_some(compound::Edge { id, from, to, min_len, label, invisible: e.invisible })
            })
            .collect(),
        clusters: clusters
            .iter()
            .map(|c| compound::Cluster {
                parent: cluster(&c.parent),
                direction: c.direction,
                title_w: c.title_w,
                title_h: c.title_h,
            })
            .collect(),
    };
    let spacing = compound::Spacing { node: options.node_sep, rank: options.rank_sep, pad: options.cluster_pad };
    let placed = compound::place(&graph, options.direction, spacing);
    LayoutOut {
        width: placed.width,
        height: placed.height,
        nodes: placed.nodes.into_iter().map(|(i, a)| (nodes[i].id.clone(), a)).collect(),
        clusters: placed.clusters.into_iter().map(|(i, a)| (clusters[i].id.clone(), a)).collect(),
        edges: placed.edges.into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn graph(
        count: usize,
        edges: &[(usize, usize)],
        group: impl Fn(usize) -> Option<usize>,
    ) -> (Vec<NodeIn>, Vec<EdgeIn>) {
        let name = |i: usize| format!("n{i}");
        let node = |i| NodeIn { id: name(i), w: 60., h: 30., cluster: group(i).map(name), ..NodeIn::default() };
        let edge = |&(a, b)| EdgeIn { from: name(a), to: name(b), min_len: 1, ..EdgeIn::default() };
        ((0..count).map(node).collect(), edges.iter().map(edge).collect())
    }

    fn options() -> LayoutOptions {
        LayoutOptions { node_sep: 40., rank_sep: 50., cluster_pad: 10., ..LayoutOptions::default() }
    }

    #[test]
    fn deep_and_circular_groups_end() {
        let (nodes, edges) = graph(200, &[(0, 199), (199, 3), (3, 0), (100, 7)], Some);
        for circle in [false, true] {
            let parent = |i: usize| if i == 0 { circle.then_some(150) } else { Some(i - 1) };
            let direction = |i: usize| [Direction::Lr, Direction::Tb][i % 2];
            let cluster = |i: usize| ClusterIn {
                id: format!("n{i}"),
                parent: parent(i).map(|p| format!("n{p}")),
                direction: Some(direction(i)),
                title_w: 20.,
                title_h: 10.,
            };
            let clusters: Vec<ClusterIn> = (0..200).map(cluster).collect();
            let out = layered_compound(&nodes, &edges, &clusters, &options());
            assert_eq!(out.nodes.len(), 200);
        }
    }

    #[test]
    fn odd_sizes_and_long_paths_end() {
        let path: Vec<(usize, usize)> = (0..3000).map(|i| (i, i + 1)).chain([(3000, 0)]).collect();
        let (mut nodes, mut edges) = graph(3001, &path, |_| None);
        nodes[5].w = f64::NAN;
        nodes[9].h = f64::INFINITY;
        nodes[2].id = "n1".into();
        edges[4].min_len = usize::MAX;
        assert_eq!(layered_compound(&nodes, &edges, &[], &options()).nodes.len(), 3001);
        assert!(layered_compound(&[], &edges, &[], &options()).nodes.is_empty());
    }
}
