//! What every input language is read into and every painter draws from.
//! Flowcharts, states, classes and entities share one graph. Sequences,
//! charts, plans and trees have models of their own.
use std::collections::BTreeMap;
mod charts;
pub(crate) use charts::*;

/// Kinds of diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
#[serde(rename_all = "lowercase")]
#[allow(missing_docs)]
pub enum Kind {
    Flowchart,
    Sequence,
    State,
    Class,
    Er,
    Pie,
    XyChart,
    Quadrant,
    Gantt,
    Timeline,
    Mindmap,
    GitGraph,
    Journey,
}

impl Kind {
    /// Name used by `diagrams.types`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Flowchart => "flowchart",
            Self::Sequence => "sequence",
            Self::State => "state",
            Self::Class => "class",
            Self::Er => "er",
            Self::Pie => "pie",
            Self::XyChart => "xychart",
            Self::Quadrant => "quadrant",
            Self::Gantt => "gantt",
            Self::Timeline => "timeline",
            Self::Mindmap => "mindmap",
            Self::GitGraph => "gitgraph",
            Self::Journey => "journey",
        }
    }
}

/// Which way the ranks of a graph run.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "UPPERCASE")]
pub(crate) enum Direction {
    #[default]
    Tb,
    Bt,
    Lr,
    Rl,
}

impl Direction {
    pub fn sideways(self) -> bool {
        matches!(self, Self::Lr | Self::Rl)
    }
}

/// The outline of a node.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Shape {
    #[default]
    Rect,
    Round,
    Stadium,
    Subroutine,
    Cylinder,
    Circle,
    DoubleCircle,
    Diamond,
    Hexagon,
    Parallelogram,
    ParallelogramAlt,
    Trapezoid,
    TrapezoidAlt,
    Asymmetric,
    Document,
    Note,
    /// Default outline of Graphviz.
    Ellipse,
    /// Start dot of a state diagram.
    Start,
    /// End bullseye.
    End,
    /// Fork or join.
    Bar,
    /// Class and entity boxes: a title over rows.
    Compartments,
}

/// What an edge ends in. The last ones are cardinalities of entities.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Tip {
    #[default]
    None,
    Arrow,
    OpenArrow,
    Triangle,
    Circle,
    Cross,
    Diamond,
    OpenDiamond,
    One,
    ZeroOne,
    Many,
    OneMany,
    ZeroMany,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Line {
    #[default]
    Solid,
    Dotted,
    Thick,
    Invisible,
}

/// Colours and strokes written in the source.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SourceStyle {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fill: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stroke_width: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub dash: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_weight: Option<String>,
}

impl SourceStyle {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A row of a class or entity box.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Row {
    pub text: String,
    /// Entities: type, name, keys and comment as columns.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cells: Option<Vec<String>>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub italic: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub underline: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Node {
    pub id: String,
    /// Lines split at `\n`. Empty for the dots of a state diagram.
    pub label: String,
    pub shape: Shape,
    pub classes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<SourceStyle>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub compartments: Option<Vec<Vec<Row>>>,
    /// Stereotype above the title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub annotation: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tooltip: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_target: Option<String>,
    /// Innermost group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Order in the source.
    pub order: usize,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Edge {
    pub from: String,
    pub to: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub line: Line,
    pub start: Tip,
    pub end: Tip,
    /// Ranks that the edge spans at least.
    pub min_len: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub start_label: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub end_label: Option<String>,
    pub classes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<SourceStyle>,
    pub order: usize,
}

/// A subgraph, a composite state or a namespace.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Group {
    pub id: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub parent: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub direction: Option<Direction>,
    pub classes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub style: Option<SourceStyle>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Side {
    Left,
    #[default]
    Right,
    Top,
    Bottom,
    /// Over a participant. Sequences only.
    Over,
}

/// A note beside a node.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Note {
    pub text: String,
    pub target: String,
    pub side: Side,
}

/// A flowchart, a state, class or entity diagram.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Graph {
    pub kind: Kind,
    pub direction: Direction,
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub groups: Vec<Group>,
    pub notes: Vec<Note>,
}

impl Graph {
    pub fn new(kind: Kind) -> Self {
        Self { kind, direction: Direction::Tb, nodes: vec![], edges: vec![], groups: vec![], notes: vec![] }
    }
    pub fn node(&self, id: &str) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Head {
    None,
    #[default]
    Arrow,
    Open,
    Cross,
    Async,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Participant {
    pub id: String,
    pub label: String,
    pub actor: bool,
    /// Box that groups it with others.
    #[serde(rename = "box")]
    #[serde(skip_serializing_if = "Option::is_none")]
    pub frame: Option<usize>,
    pub classes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Fragment {
    Loop,
    Alt,
    Opt,
    Par,
    Critical,
    Break,
    Rect,
    Group,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Branch {
    Else,
    And,
    Option,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase", tag = "type")]
pub(crate) enum Event {
    Message {
        from: String,
        to: String,
        text: String,
        /// `Solid` or `Dotted`.
        line: Line,
        head: Head,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        activate: bool,
        #[serde(skip_serializing_if = "std::ops::Not::not")]
        deactivate: bool,
        #[serde(skip_serializing_if = "Option::is_none")]
        number: Option<f64>,
    },
    Note {
        over: Vec<String>,
        side: Side,
        text: String,
    },
    Activate {
        id: String,
    },
    Deactivate {
        id: String,
    },
    Open {
        kind: Fragment,
        text: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        color: Option<String>,
    },
    Else {
        kind: Branch,
        text: String,
    },
    Close,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Frame {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Sequence {
    pub participants: Vec<Participant>,
    pub events: Vec<Event>,
    pub boxes: Vec<Frame>,
    pub autonumber: bool,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(untagged)]
pub(crate) enum Model {
    Graph(Graph),
    Sequence(Sequence),
    Pie(Pie),
    XyChart(XyChart),
    Quadrant(Quadrant),
    Gantt(Gantt),
    Timeline(Timeline),
    GitGraph(GitGraph),
    Journey(Journey),
    // Last: every object reads as a map without a root.
    Mindmap(Mindmap),
}

impl Model {
    pub fn kind(&self) -> Kind {
        match self {
            Self::Graph(g) => g.kind,
            Self::Sequence(_) => Kind::Sequence,
            Self::Pie(_) => Kind::Pie,
            Self::XyChart(_) => Kind::XyChart,
            Self::Quadrant(_) => Kind::Quadrant,
            Self::Gantt(_) => Kind::Gantt,
            Self::Timeline(_) => Kind::Timeline,
            Self::Mindmap(_) => Kind::Mindmap,
            Self::GitGraph(_) => Kind::GitGraph,
            Self::Journey(_) => Kind::Journey,
        }
    }
}

/// Class definitions of the source.
pub(crate) type ClassDefs = BTreeMap<String, SourceStyle>;

/// A line that could not be read, counted from 1.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Skipped {
    pub line: usize,
    pub text: String,
}

/// The `%%{init}%%` directive.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Init {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub theme_variables: Option<BTreeMap<String, String>>,
}

/// A diagram read from its source.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Parsed {
    pub model: Model,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acc_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub acc_descr: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub class_defs: ClassDefs,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub init: Option<Init>,
    pub skipped: Vec<Skipped>,
    /// Looks that the style of the book sets instead.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ignored_styles: Option<Vec<String>>,
}

impl Parsed {
    pub fn new(model: Model) -> Self {
        Self {
            model,
            acc_title: None,
            acc_descr: None,
            title: None,
            class_defs: ClassDefs::new(),
            init: None,
            skipped: vec![],
            ignored_styles: None,
        }
    }
}

/// Distinguish an empty editor from a malformed or unsupported header.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Reason {
    Empty,
    Unknown,
    Unsupported,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Failure {
    pub reason: Reason,
    pub name: Option<String>,
    pub line: Option<usize>,
}

impl Failure {
    pub fn empty() -> Self {
        Self { reason: Reason::Empty, name: None, line: None }
    }

    pub fn header(name: Option<String>, line: Option<usize>, unsupported: bool) -> Self {
        let reason = if unsupported { Reason::Unsupported } else { Reason::Unknown };
        Self { reason, name, line }
    }
}

pub(crate) type Reading = Result<Parsed, Failure>;
