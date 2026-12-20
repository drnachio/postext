//! IDML stories, formatted text, notes and tables.
use super::super::{design::DestinationKind, resources::Properties, spreads::Item};
use serde::Serialize;
use std::sync::Arc;
/// Story progression.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Direction {
    /// Left to right.
    #[default]
    Ltr,
    /// Right to left.
    Rtl,
}

/// Line orientation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Orientation {
    /// Horizontal.
    #[default]
    Horizontal,
    /// Vertical.
    Vertical,
}

/// Tracked editing operation.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Change {
    /// Inserted text.
    #[default]
    Inserted,
    /// Deleted text.
    Deleted,
    /// Relocated text.
    Moved,
}

/// Cell content.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum CellKind {
    /// A sequence of paragraphs.
    #[default]
    Text,
    /// One or more placed objects.
    Graphic,
}

/// Semantic table section.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum RowBand {
    /// Ordinary row.
    #[default]
    Body,
    /// Header row.
    Header,
    /// Footer row.
    Footer,
}

/// Nonliteral character with authoring semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Special {
    /// Unrecognized instruction preserved with its code.
    #[default]
    Unknown,
    /// Current page.
    PageNumber,
    /// Next page.
    NextPageNumber,
    /// Previous page.
    PreviousPageNumber,
    /// Current section.
    SectionMarker,
    /// Footnote number.
    FootnoteNumber,
    /// Tab to the end of the line.
    RightIndentTab,
    /// Indent subsequent lines to this position.
    IndentHere,
    /// End of a nested style.
    EndNestedStyle,
    /// Unicode line separator.
    ForcedLineBreak,
    /// Soft hyphen.
    DiscretionaryHyphen,
    /// Unbreakable hyphen.
    NonbreakingHyphen,
    /// Zero-width break opportunity.
    DiscretionaryLineBreak,
    /// Next column.
    ColumnBreak,
    /// Next frame.
    FrameBreak,
    /// Next page.
    PageBreak,
    /// Next odd page.
    OddPageBreak,
    /// Next even page.
    EvenPageBreak,
}

/// An object or character sequence inside a formatted run.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Inline {
    /// Literal text.
    Text {
        /// Authored characters.
        text: String,
    },
    /// A control character, possibly from an ACE instruction.
    Special {
        /// Character type.
        #[serde(rename = "char")]
        character: Special,
        /// Unrecognized ACE data.
        #[serde(skip_serializing_if = "Option::is_none")]
        code: Option<String>,
    },
    /// Footnote content.
    Footnote {
        /// Text of this note.
        paragraphs: Vec<Paragraph>,
    },
    /// Endnote text, possibly shared with the endnote story.
    Endnote {
        /// Text in the source range.
        paragraphs: Arc<[Paragraph]>,
        /// Endnote identifier.
        #[serde(rename = "self", skip_serializing_if = "Option::is_none")]
        id: Option<String>,
    },
    /// Embedded editorial annotation.
    Note {
        /// Note paragraphs.
        paragraphs: Vec<Paragraph>,
    },
    /// A table in text order.
    Table {
        /// Table contents.
        table: Box<Table>,
    },
    /// An anchored page object.
    Item {
        /// Authored object.
        item: Box<Item>,
    },
    /// A page reference in an index.
    IndexMark {
        /// Topic identifier.
        topic: String,
        /// Page reference rule.
        #[serde(rename = "type", skip_serializing_if = "Option::is_none")]
        reference_type: Option<String>,
    },
    /// An authored variable instance.
    Variable {
        /// Variable identifier.
        variable: String,
        /// Value stored at export time.
        result: String,
    },
    /// A text or paragraph destination.
    Destination {
        /// Destination identifier.
        #[serde(rename = "self")]
        id: String,
        /// Author-facing name.
        name: String,
        /// Type of this anchor.
        #[serde(rename = "destinationType")]
        destination_type: DestinationKind,
    },
}

/// Field formatting for a cross-reference source.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct CrossReference {
    /// Reference format identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub format: Option<String>,
}

/// A continuous run of character formatting within a paragraph.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    /// Character range properties, shared by runs of the same range.
    #[serde(flatten)]
    pub props: Arc<Properties>,
    /// Applied character style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub character_style: Option<String>,
    /// Text, markers and inline objects.
    pub content: Vec<Inline>,
    /// Enclosing link source.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_source: Option<String>,
    /// Cross-reference field in this run.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cross_reference: Option<CrossReference>,
    /// Applied conditions.
    pub conditions: Vec<String>,
    /// Tracked operation.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub change: Option<Change>,
    /// Enclosing XML tags, outermost first.
    pub tags: Vec<String>,
    /// Explicitly hidden conditional text.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hidden: Option<bool>,
}

/// One authored paragraph.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Paragraph {
    /// Paragraph range properties shared across breaks.
    #[serde(flatten)]
    pub props: Arc<Properties>,
    /// Applied paragraph style.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paragraph_style: Option<String>,
    /// Character runs in logical order.
    pub runs: Vec<Run>,
    /// Explicit break at the end of this paragraph.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub break_after: Option<String>,
    /// Endnote range containing this paragraph.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub endnote_range: Option<String>,
}

/// One authored table cell, including merged cells.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Cell {
    /// Unresolved cell values.
    #[serde(flatten)]
    pub props: Properties,
    /// Cell identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Zero-based starting column.
    pub col: usize,
    /// Zero-based starting row.
    pub row: usize,
    /// Columns covered.
    pub col_span: usize,
    /// Rows covered.
    pub row_span: usize,
    /// Cell style identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cell_style: Option<String>,
    /// Text or graphic content.
    #[serde(rename = "type")]
    pub kind: CellKind,
    /// Text cell paragraphs.
    pub paragraphs: Vec<Paragraph>,
    /// Graphic cell items.
    pub items: Vec<Item>,
}

/// One authored table column.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    /// Width in points.
    pub width: f64,
    /// Column values.
    pub props: Properties,
}

/// One authored table row.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Row {
    /// Height in points.
    pub height: f64,
    /// Minimum height in points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_height: Option<f64>,
    /// Allow expansion for content.
    pub auto_grow: bool,
    /// Row values.
    pub props: Properties,
}

/// Rows, columns and sparse cells as stored in the source.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Table {
    /// Original table values.
    #[serde(flatten)]
    pub props: Properties,
    /// Table identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Table style identifier.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub table_style: Option<String>,
    /// Header row count.
    pub header_rows: usize,
    /// Footer row count.
    pub footer_rows: usize,
    /// Body row count.
    pub body_rows: usize,
    /// Columns in source order.
    pub columns: Vec<Column>,
    /// Rows in source order.
    pub rows: Vec<Row>,
    /// Authored cells in source order.
    pub cells: Vec<Cell>,
}

/// An independent thread of text.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    /// Story identifier.
    #[serde(rename = "self")]
    pub id: String,
    /// Story title.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    /// Story direction.
    pub direction: Direction,
    /// Story orientation.
    pub orientation: Orientation,
    /// Text in logical order.
    pub paragraphs: Vec<Paragraph>,
    /// An endnote story.
    pub endnotes: bool,
    /// Change tracking enabled.
    pub track_changes: bool,
    /// Optical margin alignment.
    pub optical_margin: bool,
    /// Source member.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub part: Option<String>,
}
