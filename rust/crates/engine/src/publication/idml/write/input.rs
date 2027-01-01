//! Writer input in physical pixels. Keep placement distinct from story
//! membership. A page may mix flowing columns and independent objects.
use crate::{Point, Rect};
use serde::Deserialize;
use serde_json::Value;
use std::sync::Arc;

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Sheet {
    pub index: usize,
    pub width: f64,
    pub height: f64,
    pub dpi: f64,
    pub trim: Option<Rect>,
    pub label: Option<String>,
    pub area: Option<Rect>,
    pub background: Option<String>,
    pub rtl: bool,
    pub vertical: bool,
    pub columns: Vec<Column>,
    pub floats: Vec<Block>,
    pub frames: Option<Vec<Frame>>,
    pub start: Option<usize>,
    pub blocks: Vec<Furniture>,
    pub items: Vec<Item>,
    /// Items of the halves of frames that cross the spine. The page that
    /// owns the frame holds its story.
    #[serde(skip)]
    pub copies: Vec<std::ops::Range<usize>>,
    /// Items below the frames of a page that shares a frame with the
    /// facing one.
    #[serde(skip)]
    pub under: Option<usize>,
    #[serde(skip)]
    pub die: Option<Arc<crate::vdt::DieCut>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Column {
    pub kind: String,
    pub bbox: Rect,
    pub band: Option<usize>,
    pub forced_break: bool,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Block {
    pub id: String,
    pub bbox: Rect,
    #[serde(rename = "type")]
    pub kind: String,
    pub container_id: Option<usize>,
    pub callout_path: Vec<usize>,
    pub content_index: Option<usize>,
    pub footnote_note: Option<String>,
    pub style_id: Option<String>,
    pub hidden: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Frame {
    pub id: String,
    pub name: String,
    pub style_id: Option<String>,
    pub rect: Rect,
    pub rotate: f64,
    pub scale: Option<f64>,
    pub writing_mode: Option<String>,
    /// The box is told on the axes of its lines, as the text is, and not
    /// on those of a vertical page.
    #[serde(skip)]
    pub placed: bool,
    pub continued_from: Option<String>,
    pub continues_to: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Furniture {
    pub bbox: Rect,
    pub kind: String,
    pub config_path: Option<String>,
    pub element_id: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Text {
    pub bbox: Rect,
    pub clip: Option<Rect>,
    pub role: String,
    pub level: Option<u32>,
    pub frame: Option<String>,
    pub rotate: f64,
    pub source: Option<Source>,
    pub paragraph_style: Option<String>,
    pub lines: Vec<Line>,
    pub halo: Option<Halo>,
    /// Alternative for an editable, all-conditions classroom master.
    #[serde(skip)]
    pub alternate: Option<Arc<super::audience::Alternative>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Source {
    pub block_key: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Halo {
    pub color: String,
    pub width_px: f64,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Line {
    pub text: String,
    pub x: f64,
    pub width: f64,
    pub baseline: f64,
    pub line_height: f64,
    pub align: String,
    pub runs: Vec<Run>,
    pub map: Vec<i64>,

    pub last: bool,
    pub rtl: bool,
    pub vertical: bool,
    pub hard_break: bool,
    pub added_hyphen: bool,
    pub repeated_hyphen: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Run {
    pub text: String,
    pub x: f64,
    pub width: f64,
    pub font_string: Arc<str>,
    pub color: Arc<str>,
    pub text_start: Option<usize>,
    pub bold: bool,
    pub italic: bool,

    pub rtl: bool,
    pub tracking: f64,
    pub baseline_shift: f64,
    pub small_caps: bool,
    pub script: Option<String>,
    pub underline: bool,
    pub strike: bool,
    pub href: Option<String>,
    pub page_link: Option<usize>,
    pub named_style: Option<Box<Value>>,
    pub orientation: Option<String>,
    pub leader: bool,
    pub tcy: bool,
    pub warichu: Option<Box<Value>>,
    pub kunten: Option<Box<Value>>,
    pub pad_start: f64,
    pub pad_end: f64,
    pub inline: Option<Box<Inline>>,
    /// Where its conditions or its variable change.
    #[serde(skip)]
    pub cuts: Vec<super::conditions::Cut>,
    pub ruby: Option<Box<Ruby>>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Ruby {
    pub text: String,
    pub font_string: String,
    pub position: String,
    pub group: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Inline {
    pub kind: String,
    pub svg: Option<Arc<str>>,
    pub width_px: f64,
    pub height_px: f64,
    pub ascent_px: Option<f64>,
    #[serde(rename = "box")]
    pub paint: Option<Value>,
    pub field: Option<Value>,
    pub swatch: Option<Value>,
}

#[derive(PartialEq, Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Rule {
    #[serde(skip)]
    pub link: Option<super::sections::Target>,
    pub x1: f64,
    pub x2: f64,
    pub y1: f64,
    pub y2: f64,
    pub color: String,
    pub width_px: f64,
    pub dash: Vec<f64>,
}

#[derive(PartialEq, Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Rectangle {
    #[serde(skip)]
    pub link: Option<super::sections::Target>,
    pub rect: Rect,
    pub fill: Option<String>,
    pub stroke: Option<String>,
    pub stroke_width_px: f64,
    pub radius: f64,
    pub rotate: f64,
    pub frame: Option<String>,
    #[serde(rename = "box")]
    pub paint: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Table {
    pub rect: Rect,
    pub cells: Vec<Cell>,
    pub row_edges: Vec<f64>,
    pub column_edges: Vec<f64>,
    pub border_width_px: f64,
    pub border_color: Option<String>,
    pub rules: Option<String>,
    pub frame_radii: Vec<f64>,
    pub rotate: f64,
    /// Its first column is the one at the right.
    pub rtl: bool,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Cell {
    pub row: usize,
    pub col: usize,
    pub row_span: usize,
    pub col_span: usize,
    pub rect: Rect,

    pub item: Option<Text>,
    pub image: Option<Picture>,
    pub background: Option<String>,
}

#[derive(PartialEq, Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Picture {
    #[serde(skip)]
    pub link: Option<super::sections::Target>,
    pub rect: Rect,
    pub file_id: String,
    pub pdf_file_id: Option<String>,
    pub original: Option<String>,
    pub image_kind: String,
    pub alt: String,
    /// Decorative or synthesized text belongs only in the frame name.
    pub alt_is_label: bool,
    pub crop: Option<Rect>,
    pub rotate: f64,
    pub flip_h: bool,
}

#[derive(PartialEq, Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Path {
    #[serde(skip)]
    pub link: Option<super::sections::Target>,
    pub bbox: Rect,
    pub fill: Option<String>,
    pub stroke: Option<Stroke>,
    pub subpaths: Vec<Vec<Command>>,
}

#[derive(PartialEq, Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Command {
    pub op: String,
    pub x: f64,
    pub y: f64,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
}

#[derive(PartialEq, Debug, Clone, Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub(super) struct Stroke {
    pub width_px: f64,
    pub color: String,
    pub dash: Vec<f64>,
    pub cap: String,
    pub join: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub(super) enum Item {
    Text(Text),
    Rule(Rule),
    Rect(Rectangle),
    Table(Table),
    Image(Picture),
    Path(Path),
}

impl Sheet {
    pub fn trim(&self) -> Rect {
        self.trim.unwrap_or(Rect::new(0., 0., self.width, self.height))
    }
}
impl Item {
    pub fn text(&self) -> Option<&Text> {
        if let Self::Text(t) = self { Some(t) } else { None }
    }
    pub fn center(&self) -> Point {
        match self {
            Self::Text(t) => t.bbox.center(),
            Self::Rect(r) => r.rect.center(),
            Self::Table(t) => t.rect.center(),
            Self::Rule(r) => Point::new((r.x1 + r.x2) / 2., (r.y1 + r.y2) / 2.),
            Self::Image(v) => v.rect.center(),
            Self::Path(v) => v.bbox.center(),
        }
    }
}
impl Text {
    pub fn key(&self) -> Option<&str> {
        self.source.as_ref()?.block_key.as_deref()
    }
    pub fn vertical(&self) -> bool {
        self.lines.iter().any(|l| l.vertical)
    }
}
