//! What a reader needs to know about a diagram beside its drawing.
use crate::Rect;
use std::sync::Arc;

/// A node of a graph, for its links and for moving it by hand.
#[derive(Clone, Debug, PartialEq)]
pub struct DiagramNode {
    /// Name in the source.
    pub id: Arc<str>,
    /// Its place as fractions of the drawing.
    pub area: Rect,
    /// Its words on one line.
    pub label: Arc<str>,
    /// A safe address or a fragment.
    pub link: Option<Arc<str>>,
    /// Words shown when the pointer rests on it.
    pub tooltip: Option<Arc<str>>,
    /// Window that the link opens in.
    pub target: Option<Arc<str>>,
}

/// A diagram drawn from its source.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Diagram {
    /// `flowchart`, `sequence`, `pie`… `None` when the source was not read.
    pub kind: Option<&'static str>,
    /// The language of its source: `mermaid`, `dot`, `d2` or `plantuml`.
    pub format: &'static str,
    /// How its parts connect, for screen readers.
    pub description: Arc<str>,
    /// Nodes of a graph.
    pub nodes: Vec<DiagramNode>,
    /// Width of the drawing in its own size. The lengths below are in it.
    pub width: f64,
    /// Size of the labels: the unit of a move by hand.
    pub em: f64,
    /// The thinnest stroke.
    pub min_stroke: f64,
    /// The smallest words.
    pub min_text: f64,
    /// Messages and notes of a sequence.
    pub steps: usize,
    /// The steps are shown one by one where the output allows it.
    pub reveal: bool,
}
