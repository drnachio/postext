//! Ranks. Edges that close a cycle turn round, then every node stands as
//! high as the longest path to it lets it, and lower where its edges get
//! shorter so.
use super::compound::{Edge, Graph};

/// An edge from the higher of its nodes down to the lower.
pub(super) struct Flow<'a> {
    pub edge: &'a Edge,
    pub from: usize,
    pub to: usize,
    /// It runs against the edge it stands for.
    pub reversed: bool,
}

impl Flow<'_> {
    /// Ranks between its ends at least. Lengths are doubled so that a label
    /// has a rank of its own.
    fn len(&self) -> usize {
        self.edge.min_len * 2
    }
}

/// The edges of each node, by place in the list.
fn lists(nodes: usize, ends: impl Iterator<Item = usize>) -> Vec<Vec<usize>> {
    let mut out = vec![Vec::new(); nodes];
    for (i, n) in ends.enumerate() {
        out[n].push(i);
    }
    out
}

/// Every edge downwards. Those that lead back to a node still open in a
/// depth-first walk are turned round.
pub(super) fn flows(graph: &Graph) -> Vec<Flow<'_>> {
    #[derive(Clone, Copy, PartialEq)]
    enum Seen {
        No,
        Open,
        Done,
    }
    let count = graph.nodes.len();
    let out = lists(count, graph.edges.iter().map(|e| e.from));
    let mut reversed = vec![false; graph.edges.len()];
    let mut seen = vec![Seen::No; count];
    let mut path: Vec<(usize, usize)> = Vec::new();
    for root in 0..count {
        if seen[root] == Seen::No {
            seen[root] = Seen::Open;
            path.push((root, 0));
        }
        while let Some((node, next)) = path.last_mut() {
            let Some(&e) = out[*node].get(*next) else {
                seen[*node] = Seen::Done;
                path.pop();
                continue;
            };
            *next += 1;
            let to = graph.edges[e].to;
            match seen[to] {
                Seen::No => {
                    seen[to] = Seen::Open;
                    path.push((to, 0));
                }
                Seen::Open => reversed[e] = true,
                Seen::Done => {}
            }
        }
    }
    let turned = |(edge, reversed): (_, bool)| {
        let &Edge { from, to, .. } = edge;
        let (from, to) = if reversed { (to, from) } else { (from, to) };
        Flow { edge, from, to, reversed }
    };
    graph.edges.iter().zip(reversed).map(turned).collect()
}

/// The rank of each node.
pub(super) fn ranks(graph: &Graph, flows: &[Flow<'_>]) -> Vec<usize> {
    let count = graph.nodes.len();
    let above = lists(count, flows.iter().map(|f| f.to));
    let below = lists(count, flows.iter().map(|f| f.from));
    let mut waits: Vec<usize> = above.iter().map(Vec::len).collect();
    let mut sorted: Vec<usize> = (0..count).filter(|&n| waits[n] == 0).collect();
    let mut rank = vec![0; count];
    let mut next = 0;
    while let Some(&node) = sorted.get(next) {
        next += 1;
        for f in below[node].iter().map(|&f| &flows[f]) {
            rank[f.to] = rank[f.to].max(rank[node] + f.len());
            waits[f.to] -= 1;
            if waits[f.to] == 0 {
                sorted.push(f.to);
            }
        }
    }
    // As low as what follows allows.
    let lowest = |rank: &[usize], node: usize| {
        below[node].iter().map(|&f| rank[flows[f].to].saturating_sub(flows[f].len())).min()
    };
    let mut lower = |only: &dyn Fn(usize) -> bool| {
        let mut moved = false;
        for &node in sorted.iter().rev().filter(|&&n| only(n)) {
            if let Some(r) = lowest(&rank, node).filter(|&r| r > rank[node]) {
                rank[node] = r;
                moved = true;
            }
        }
        moved
    };
    lower(&|n| above[n].is_empty());
    // A node with more edges out than in shortens them by moving down.
    for _ in 0..8 {
        if !lower(&|n| above[n].len() < below[n].len()) {
            break;
        }
    }
    // A node without edges stands in the first linked rank of its group.
    let linked = |n: usize| !above[n].is_empty() || !below[n].is_empty();
    let mut first = vec![usize::MAX; graph.clusters.len()];
    let members = || graph.nodes.iter().enumerate().filter_map(|(n, node)| Some((n, node.cluster?)));
    for (n, c) in members().filter(|&(n, _)| linked(n)) {
        first[c] = first[c].min(rank[n]);
    }
    for (n, c) in members().filter(|&(n, c)| !linked(n) && first[c] < usize::MAX) {
        rank[n] = first[c];
    }
    rank
}
