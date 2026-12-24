//! What every input language is read into and every painter draws from.
//! Flowcharts, states, classes and entities share one graph. Sequences,
//! charts, plans and trees have models of their own.
use std::collections::BTreeMap;

/// Kinds of diagram.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "lowercase"))]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "UPPERCASE"))]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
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
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) enum Line {
    #[default]
    Solid,
    Dotted,
    Thick,
    Invisible,
}

/// Colours and strokes written in the source.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct SourceStyle {
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width: Option<f64>,
    pub color: Option<String>,
    pub dash: bool,
    pub font_weight: Option<String>,
}

impl SourceStyle {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

/// A row of a class or entity box.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Row {
    pub text: String,
    /// Entities: type, name, keys and comment as columns.
    pub cells: Option<Vec<String>>,
    pub italic: bool,
    pub underline: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Node {
    pub id: String,
    /// Lines split at `\n`. Empty for the dots of a state diagram.
    pub label: String,
    pub shape: Shape,
    pub classes: Vec<String>,
    pub style: Option<SourceStyle>,
    pub compartments: Option<Vec<Vec<Row>>>,
    /// Stereotype above the title.
    pub annotation: Option<String>,
    pub icon: Option<String>,
    pub link: Option<String>,
    pub tooltip: Option<String>,
    pub link_target: Option<String>,
    /// Innermost group.
    pub group: Option<String>,
    /// Order in the source.
    pub order: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Edge {
    pub from: String,
    pub to: String,
    pub label: Option<String>,
    pub line: Line,
    pub start: Tip,
    pub end: Tip,
    /// Ranks that the edge spans at least.
    pub min_len: usize,
    pub start_label: Option<String>,
    pub end_label: Option<String>,
    pub classes: Vec<String>,
    pub style: Option<SourceStyle>,
    pub order: usize,
}

/// A subgraph, a composite state or a namespace.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Group {
    pub id: String,
    pub label: String,
    pub parent: Option<String>,
    pub direction: Option<Direction>,
    pub classes: Vec<String>,
    pub style: Option<SourceStyle>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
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
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Note {
    pub text: String,
    pub target: String,
    pub side: Side,
}

/// A flowchart, a state, class or entity diagram.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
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

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) enum Head {
    None,
    #[default]
    Arrow,
    Open,
    Cross,
    Async,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Participant {
    pub id: String,
    pub label: String,
    pub actor: bool,
    /// Box that groups it with others.
    #[cfg_attr(test, serde(rename = "box"))]
    pub frame: Option<usize>,
    pub classes: Vec<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) enum Branch {
    Else,
    And,
    Option,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", tag = "type"))]
pub(crate) enum Event {
    Message {
        from: String,
        to: String,
        text: String,
        /// `Solid` or `Dotted`.
        line: Line,
        head: Head,
        #[cfg_attr(test, serde(default))]
        activate: bool,
        #[cfg_attr(test, serde(default))]
        deactivate: bool,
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
        color: Option<String>,
    },
    Else {
        kind: Branch,
        text: String,
    },
    Close,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Frame {
    pub label: String,
    pub color: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Sequence {
    pub participants: Vec<Participant>,
    pub events: Vec<Event>,
    pub boxes: Vec<Frame>,
    pub autonumber: bool,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Slice {
    pub label: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Pie {
    pub title: Option<String>,
    pub show_data: bool,
    pub slices: Vec<Slice>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Series {
    /// `bar` or `line`.
    #[cfg_attr(test, serde(rename = "type"))]
    pub form: SeriesForm,
    pub label: Option<String>,
    pub values: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) enum SeriesForm {
    Bar,
    Line,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct XyChart {
    pub title: Option<String>,
    pub horizontal: bool,
    pub x_title: Option<String>,
    pub categories: Option<Vec<String>>,
    pub x_range: Option<[f64; 2]>,
    pub y_title: Option<String>,
    pub y_range: Option<[f64; 2]>,
    pub series: Vec<Series>,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Spot {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Quadrant {
    pub title: Option<String>,
    pub x_low: Option<String>,
    pub x_high: Option<String>,
    pub y_low: Option<String>,
    pub y_high: Option<String>,
    #[cfg_attr(test, serde(with = "written"))]
    pub quadrants: [Option<String>; 4],
    pub points: Vec<Spot>,
}

/// Quadrants up to the last one with a name, as the reference stores them.
#[cfg(test)]
mod written {
    use serde::{Deserialize, Deserializer, Serialize, Serializer};

    type Quadrants = [Option<String>; 4];

    pub fn serialize<S: Serializer>(all: &Quadrants, to: S) -> Result<S::Ok, S::Error> {
        let named = all.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        all[..named].serialize(to)
    }

    pub fn deserialize<'d, D: Deserializer<'d>>(from: D) -> Result<Quadrants, D::Error> {
        let mut all = Vec::deserialize(from)?.into_iter();
        Ok(std::array::from_fn(|_| all.next().flatten()))
    }
}

/// Times are milliseconds of UTC since 1970.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Task {
    pub id: Option<String>,
    pub label: String,
    pub section: Option<usize>,
    pub start: f64,
    pub end: f64,
    pub milestone: bool,
    pub done: bool,
    pub active: bool,
    pub crit: bool,
}

/// Days without work: weekdays, Sunday being 0, and single dates.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Excludes {
    pub weekdays: Vec<u8>,
    pub dates: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Gantt {
    pub title: Option<String>,
    pub sections: Vec<String>,
    pub tasks: Vec<Task>,
    pub axis_format: Option<String>,
    pub tick_interval: Option<String>,
    pub excludes: Excludes,
    /// The dates hold a time of day.
    pub has_time: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Period {
    pub label: String,
    pub section: Option<usize>,
    pub events: Vec<String>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Timeline {
    pub title: Option<String>,
    pub sections: Vec<String>,
    pub periods: Vec<Period>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) enum TopicShape {
    #[default]
    Default,
    Rect,
    Round,
    Circle,
    Bang,
    Cloud,
    Hexagon,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Topic {
    pub label: String,
    pub shape: TopicShape,
    pub classes: Vec<String>,
    pub icon: Option<String>,
    pub children: Vec<Topic>,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Mindmap {
    pub root: Option<Topic>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) enum CommitForm {
    #[default]
    Normal,
    Reverse,
    Highlight,
    Merge,
    CherryPick,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Commit {
    pub id: String,
    /// The source wrote the id, so it is printed.
    pub named: bool,
    pub branch: String,
    pub parents: Vec<String>,
    #[cfg_attr(test, serde(rename = "type"))]
    pub form: CommitForm,
    pub tags: Vec<String>,
    /// The commit that a cherry-pick copies.
    pub source: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Lane {
    pub name: String,
    pub order: Option<f64>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct GitGraph {
    /// `Lr`, `Tb` or `Bt`.
    pub direction: Direction,
    pub branches: Vec<Lane>,
    pub commits: Vec<Commit>,
}

#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Step {
    pub label: String,
    pub score: f64,
    pub actors: Vec<String>,
    pub section: Option<usize>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Journey {
    pub title: Option<String>,
    pub sections: Vec<String>,
    pub actors: Vec<String>,
    pub tasks: Vec<Step>,
}

#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(untagged))]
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
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Skipped {
    pub line: usize,
    pub text: String,
}

/// The `%%{init}%%` directive.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase", default))]
pub(crate) struct Init {
    pub theme: Option<String>,
    pub theme_variables: Option<BTreeMap<String, String>>,
}

/// A diagram read from its source.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(test, derive(serde::Serialize, serde::Deserialize), serde(rename_all = "camelCase"))]
pub(crate) struct Parsed {
    pub model: Model,
    pub acc_title: Option<String>,
    pub acc_descr: Option<String>,
    pub title: Option<String>,
    pub class_defs: ClassDefs,
    pub init: Option<Init>,
    pub skipped: Vec<Skipped>,
    /// Looks that the style of the book sets instead.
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

/// Why a source is no diagram.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Failure {
    /// A known kind that is not drawn, instead of a source that is not read.
    pub unsupported: bool,
    pub name: Option<String>,
    pub line: Option<usize>,
}

pub(crate) type Reading = Result<Parsed, Failure>;
