//! The charts, plans and trees read by the four diagram languages.
use super::Direction;

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Slice {
    pub label: String,
    pub value: f64,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Pie {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub show_data: bool,
    pub slices: Vec<Slice>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Series {
    /// `bar` or `line`.
    #[serde(rename = "type")]
    pub form: SeriesForm,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    pub values: Vec<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum SeriesForm {
    Bar,
    Line,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct XyChart {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub horizontal: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub categories: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_range: Option<[f64; 2]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_range: Option<[f64; 2]>,
    pub series: Vec<Series>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Spot {
    pub label: String,
    pub x: f64,
    pub y: f64,
    pub classes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Quadrant {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_low: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub x_high: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_low: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub y_high: Option<String>,
    #[serde(with = "written")]
    pub quadrants: [Option<String>; 4],
    pub points: Vec<Spot>,
}

/// Quadrants up to the last one with a name, as the reference stores them.
mod written {
    use serde::{Serialize, Serializer};

    type Quadrants = [Option<String>; 4];

    pub fn serialize<S: Serializer>(all: &Quadrants, to: S) -> Result<S::Ok, S::Error> {
        let named = all.iter().rposition(Option::is_some).map_or(0, |i| i + 1);
        all[..named].serialize(to)
    }
}

/// Times are milliseconds of UTC since 1970.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Task {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
    pub start: f64,
    pub end: f64,
    pub milestone: bool,
    pub done: bool,
    pub active: bool,
    pub crit: bool,
}

/// Days without work: weekdays, Sunday being 0, and single dates.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Excludes {
    pub weekdays: Vec<u8>,
    pub dates: Vec<f64>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Gantt {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub sections: Vec<String>,
    pub tasks: Vec<Task>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub axis_format: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tick_interval: Option<String>,
    pub excludes: Excludes,
    /// The dates hold a time of day.
    pub has_time: bool,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Period {
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
    pub events: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Timeline {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub sections: Vec<String>,
    pub periods: Vec<Period>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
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

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Topic {
    pub label: String,
    pub shape: TopicShape,
    pub classes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub children: Vec<Topic>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Mindmap {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub root: Option<Topic>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum CommitForm {
    #[default]
    Normal,
    Reverse,
    Highlight,
    Merge,
    CherryPick,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Commit {
    pub id: String,
    /// The source wrote the id, so it is printed.
    pub named: bool,
    pub branch: String,
    pub parents: Vec<String>,
    #[serde(rename = "type")]
    pub form: CommitForm,
    pub tags: Vec<String>,
    /// The commit that a cherry-pick copies.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Lane {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub order: Option<f64>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct GitGraph {
    /// `Lr`, `Tb` or `Bt`.
    pub direction: Direction,
    pub branches: Vec<Lane>,
    pub commits: Vec<Commit>,
}

#[derive(Clone, Debug, Default, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Step {
    pub label: String,
    pub score: f64,
    pub actors: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section: Option<usize>,
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Journey {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    pub sections: Vec<String>,
    pub actors: Vec<String>,
    pub tasks: Vec<Step>,
}
