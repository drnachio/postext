//! A graph while it is being read, shared by the languages whose diagrams
//! are nodes and edges.
use super::common::{SourceLine, lay_style, read_class_def, read_style_list};
use crate::{
    model::{ClassDefs, Edge, Graph, Kind, Model, Node, Parsed, Skipped, SourceStyle},
    pattern::re,
};
use std::collections::HashMap;

pub(super) struct Draft {
    pub graph: Graph,
    class_defs: ClassDefs,
    skipped: Vec<Skipped>,
    /// Place of each node by its id.
    places: HashMap<String, usize>,
}

impl Draft {
    pub fn new(kind: Kind) -> Self {
        Self { graph: Graph::new(kind), class_defs: ClassDefs::new(), skipped: vec![], places: HashMap::new() }
    }

    /// The node of that id. `make` gives a new one its looks, `id` and
    /// `order` being set here.
    pub fn node(&mut self, id: &str, make: impl FnOnce() -> Node) -> &mut Node {
        let nodes = &mut self.graph.nodes;
        let at = match self.places.get(id) {
            Some(at) => *at,
            None => {
                let order = nodes.len();
                nodes.push(Node { id: id.into(), order, ..make() });
                self.places.insert(id.into(), order);
                order
            }
        };
        &mut nodes[at]
    }

    /// Add an edge after the others.
    pub fn connect(&mut self, edge: Edge) {
        let order = self.graph.edges.len();
        self.graph.edges.push(Edge { order, ..edge });
    }

    pub fn class_def(&mut self, text: &str) -> bool {
        read_class_def(text, &mut self.class_defs)
    }

    pub fn skip(&mut self, line: usize, text: &str) {
        self.skipped.push(Skipped { line, text: text.into() });
    }

    pub fn finish(self) -> Parsed {
        Parsed { class_defs: self.class_defs, skipped: self.skipped, ..Parsed::new(Model::Graph(self.graph)) }
    }
}

/// The id and the settings of a `style` line.
pub(super) fn style_line(text: &str) -> Option<(&str, SourceStyle)> {
    let m = re!(r"^style\s+(\S+)\s+(.+)$").find(text)?;
    Some((m.at(1), read_style_list(m.at(2))))
}

pub(super) fn restyle(old: &mut Option<SourceStyle>, new: SourceStyle) {
    lay_style(old.get_or_insert_default(), new);
}

/// Words that are there, `None` when empty.
pub(super) fn said(words: &str) -> Option<String> {
    Some(words.to_owned()).filter(|w| !w.is_empty())
}

/// Read every line with `read`, which tells whether it knew the line.
pub(super) fn read_lines(draft: &mut Draft, lines: &[SourceLine], mut read: impl FnMut(&mut Draft, &str) -> bool) {
    for SourceLine { line, text } in lines {
        if !read(draft, text) {
            draft.skip(*line, text);
        }
    }
}
