//! Office Open XML reader for conversion and review, without host I/O.
mod align;
mod batches;
mod beside;
mod contents;
mod convert;
mod drawing;
mod equations;
mod inline;
pub mod inspection;
mod look;
mod lost;
mod opc;
mod props;
mod recover;
mod review;
pub use recover::{LeftAlone, RecoveryNote};
pub use review::{Change, ChangeKind, ChangeStatus, Comment, Revision, WordVariant};
mod settle;
mod story;
mod targets;
mod trace;

use super::{
    map, math,
    package::{MATH, REL, WORD},
};
use crate::{CancellationToken, Chapter, Diagnostic, Document, Error, Limits, Result, project::Archive};
use roxmltree::Node;
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

type Index<T> = BTreeMap<String, T>;

/// Limits for untrusted Word input. The private source map has its own
/// DEFLATE layer and is accounted for independently of ZIP expansion.
#[derive(Clone, Copy, Debug)]
pub struct ReadOptions {
    /// Archive size, entry count and expansion budgets.
    pub limits: Limits,
    /// Maximum number of XML nodes in one part.
    pub xml_nodes: u32,
    /// Maximum bytes retained for one batch of the UTF-8 main story.
    /// Each batch contains a complete set of body children and their
    /// XML header. An oversized paragraph or table is refused.
    pub xml_batch_bytes: usize,
    /// Maximum private source map size after decompression, in bytes.
    pub map_bytes: usize,
    /// Read private Postext review data. Disable to import the visible
    /// story alone, for example when a private map is damaged. A document
    /// read this way cannot apply changes to an existing project.
    pub review_map: bool,
}
impl Default for ReadOptions {
    fn default() -> Self {
        Self {
            limits: Limits::default(),
            xml_nodes: 2_000_000,
            xml_batch_bytes: 32 << 20,
            map_bytes: 64 << 20,
            review_map: true,
        }
    }
}

/// Mapping from sections of an ordinary Word file to Postext chapters.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ChapterMode {
    /// Convert the first story into one chapter.
    Single,
    /// Begin a chapter at a top-level heading or an explicit chapter marker.
    #[default]
    Split,
}

/// Conversion policy for a Word file. Revisions use the original chapter
/// identities and the embedded export map separately.
#[derive(Clone, Debug)]
pub struct ImportOptions {
    /// Chapter boundary policy.
    pub chapters: ChapterMode,
    /// Title of a chapter with no heading.
    pub untitled: String,
    /// Override the embedded Word style template with a version 1 template.
    pub template: Option<Value>,
    /// Target editorial settings. Named styles are matched after explicit
    /// template mappings and before built-in Word roles.
    pub config: Value,
    /// Resource identifiers already present in the destination project.
    pub existing_ids: Vec<String>,
}
impl Default for ImportOptions {
    fn default() -> Self {
        Self {
            chapters: ChapterMode::Split,
            untitled: "Untitled".into(),
            template: None,
            config: Value::Null,
            existing_ids: vec![],
        }
    }
}

/// Extracted picture in logical order. External pictures are never loaded.
#[derive(Clone, Debug)]
pub struct Picture {
    /// Identifier used in the converted Markdown.
    pub id: String,
    /// Validated member name inside the input package.
    pub path: String,
    /// Accessible text on this placement.
    pub alt: Option<String>,
    /// Width in English Metric Units (914,400 units per inch), when given.
    pub width: Option<u64>,
    /// Height in English Metric Units, when given.
    pub height: Option<u64>,
    /// Original encoded image. Multiple placements share their bytes.
    pub bytes: Arc<[u8]>,
    /// Editable caption, if a paragraph style supplies one.
    pub caption: Option<String>,
}
/// Logical imported table with editable cells.
#[derive(Clone, Debug)]
pub struct Table {
    /// Identifier used by the converted Markdown.
    pub id: String,
    /// Row and column model in the Postext resource format.
    pub model: Value,
    /// Editable caption from a neighboring paragraph.
    pub caption: Option<String>,
}
/// Chapters and resources of a converted document.
#[derive(Clone, Debug)]
pub struct Import {
    /// Original title in the core properties, if present.
    pub title: Option<String>,
    /// Original author in the core properties, if present.
    pub author: Option<String>,
    /// Chapters in reading order.
    pub chapters: Vec<Chapter>,
    /// Embedded pictures used by the story.
    pub pictures: Vec<Picture>,
    /// Tables in reading order.
    pub tables: Vec<Table>,
    /// Number of notes dropped from headings.
    pub dropped_heading_notes: usize,
    /// Unsupported image types omitted by the conversion.
    pub skipped_pictures: Vec<String>,
    /// Reading and conversion findings.
    pub diagnostics: Vec<Diagnostic>,
}

#[derive(Clone, Default, Debug)]
struct Style {
    name: String,
    paragraph: bool,
    spacing: Option<i32>,
    size: Option<i32>,
    base: String,
    outline: Option<u8>,
    list: Option<(String, usize)>,
    tabs: Vec<String>,
    flags: Flags,
    look: look::Look,
}
#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Flags {
    no_proof: bool,
    mono: bool,
    bold: bool,
    manual: bool,
    italic: bool,
    small_caps: bool,
    script: String,
    strike: bool,
    underline: bool,
    style: String,
    href: Arc<str>,
    off: u8,
}
#[derive(Clone, Debug)]
enum Item {
    Text(String, Flags),
    // Kept distinct so no visible or review path can emit the run.
    Hidden(String, Flags),
    Tab,
    Break,
    Page,
    Note(String),
    Equation(String, bool),
    Picture(usize),
    Box(Vec<Block>),
}
#[derive(Default, Clone, Debug)]
struct Paragraph {
    page_before: bool,
    manual: bool,
    style: String,
    list: Option<(String, usize)>,
    items: Vec<Item>,
    tabs: Vec<String>,
}
#[derive(Debug, Clone)]
struct Cell {
    paragraphs: Vec<Block>,
    width: usize,
    background: Option<String>,
    merge: Option<bool>,
}
#[derive(Debug, Clone)]
struct Grid {
    rows: Vec<Vec<Cell>>,
    header: usize,
    widths: Vec<u32>,
}
#[derive(Debug, Clone)]
enum Block {
    Text(Paragraph),
    Table(Grid),
}
#[derive(Debug, Default, Clone)]
struct Numbering {
    levels: BTreeMap<(String, usize), (bool, i64)>,
    ids: Index<(String, BTreeMap<usize, i64>)>,
}
#[derive(Debug, Clone, Default)]
struct Record {
    // A replacement found in the gap between surviving bookmarks.
    replaced: bool,
    /// UTF-16 offsets of no-break spaces and joiners marked by the writer.
    held: Vec<usize>,
    text: String,
    units: usize,
    equations: BTreeMap<usize, (String, String)>,
    runs: Vec<(usize, usize, Flags)>,
    complete: bool,
    tracked: Vec<(usize, usize)>,
    comments: Vec<(String, usize, usize)>,
    /// How each stretch looked, whatever set it (`look`).
    looks: Vec<(usize, usize, u8)>,
    /// The notes that its marks call, in order, and where each mark is.
    notes: Vec<(usize, String)>,
    place: Place,
}
/// Where a text stands in the file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Place {
    /// Reading order of its start and its end.
    from: usize,
    to: usize,
    style: String,
    table: Option<usize>,
    /// The paragraphs that it starts and ends in.
    paragraphs: (usize, usize),
    /// The body, a note or a text box.
    container: usize,
    note: Option<String>,
}
/// A paragraph, or the end of one, that no bookmark holds.
#[derive(Debug, Clone, Default)]
struct Loose {
    record: Record,
    /// The fragment that closed before it in its paragraph.
    after: Option<String>,
    /// The fragment that opens after it in its paragraph.
    before: Option<String>,
    /// A paragraph of the body, not of a table or a box.
    top: bool,
    /// A section of the file ended since the fragment before it.
    section: bool,
    role: Role,
}
/// What the properties of a paragraph say about it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Role {
    list: Option<(String, usize)>,
    /// A heading of this level.
    outline: Option<u8>,
}
/// The paragraph being read.
#[derive(Debug, Default)]
struct Reading {
    note_mark: bool,
    loose: Record,
    marked: bool,
    closed: Option<String>,
    style: String,
    role: Role,
    number: usize,
    look: look::Look,
}
#[derive(Debug, Default)]
struct Field {
    code: String,
    reading_result: bool,
    skip: bool,
}
impl Field {
    fn kind(&self) -> &str {
        self.code.trim_start().split(|c: char| !c.is_ascii_alphabetic()).next().unwrap_or_default()
    }
}
#[derive(Debug, Default)]
struct Review {
    no_proof: bool,
    fields: Vec<Field>,
    source: Option<Value>,
    records: Index<Record>,
    active: Index<String>,
    damaged: bool,
    /// Structural marks that can outlive the only source bookmark.
    chapters: usize,
    /// The kind of each surviving box whose only cell lost all its paragraphs.
    empty_boxes: Vec<String>,
    comment_at: Index<(String, usize)>,
    comments: Index<(Option<String>, String)>,
    unmapped: usize,
    /// Fragments that only their likeness told from the text beside them.
    alike: usize,
    /// Recovered by likeness (true) or left over in the same gap (false).
    placements: Index<bool>,
    /// Identifiers of explicitly empty numbered stories in the file.
    empty_notes: std::collections::BTreeSet<String>,
    trace: Option<trace::Trace>,
    /// Read a file of ours for what it says about the writer.
    study: bool,
    loose: Vec<Loose>,
    /// Empty paragraphs of tables, with the table.
    blanks: Vec<(usize, usize)>,
    /// Bookmarks that start between paragraphs. Each opens with the
    /// paragraph that follows, or where the one before it ends.
    waiting: std::collections::VecDeque<(String, String)>,
    paragraph: Option<Reading>,
    look: u8,
    clock: usize,
    container: usize,
    containers: usize,
    tables: Vec<usize>,
    table: usize,
    note: Option<String>,
    /// Paragraphs read, and the last one that ended.
    paragraphs: usize,
    ended: usize,
    /// A tracked change deleted the mark of this paragraph, so the next one
    /// goes on in it.
    joined: Option<usize>,
    /// A section ended since the last fragment.
    section: bool,
    /// Passages of a map written again that the file cannot tell about.
    apart: std::collections::BTreeSet<String>,
    /// Current passages without a matching bookmark in a returned file.
    unplaced: Vec<String>,
    recovery: Vec<RecoveryNote>,
}

/// An owned, parsed Word file. No temporary file or network location is
/// consulted. Convert the visible story, or inspect a Postext review.
#[derive(Debug, Default)]
pub struct WordDocument {
    title: Option<String>,
    author: Option<String>,
    blocks: Vec<Block>,
    notes: Index<Vec<Block>>,
    styles: Index<Style>,
    default_style: String,
    default_size: Option<i32>,
    default_look: look::Look,
    /// Some style or run sets text in capitals, so its editor keeps the mark.
    capitals: bool,
    revisions: usize,
    comment_count: usize,
    numbering: Numbering,
    pictures: Vec<Picture>,
    template: Option<Value>,
    review: Review,
    output_limit: usize,
    diagnostics: Vec<Diagnostic>,
}

/// Evidence that a Word file was sent for review. A status check alone
/// cannot establish that its contents match a particular book.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ReviewStatus {
    /// A valid source map agrees with the export properties, if present.
    Embedded,
    /// An export property or bookmark remains without its matching map.
    Lost,
    /// No evidence of a Postext review.
    Absent,
}

impl WordDocument {
    /// Inspect a review without opening its pictures or fonts. If no map
    /// or trace survives, look for a Postext bookmark in the main story.
    pub fn review_status(
        bytes: impl Into<Arc<[u8]>>,
        options: &ReadOptions,
        cancel: &CancellationToken,
    ) -> Result<ReviewStatus> {
        cancel.check()?;
        if !options.review_map {
            return Ok(ReviewStatus::Absent);
        }
        let archive = Archive::container(bytes.into(), options.limits)?;
        opc::Parts::new(archive, options, cancel)?.status()
    }
    /// Parse an in-memory Word package under the default size limits.
    pub fn open(bytes: impl Into<Arc<[u8]>>) -> Result<Self> {
        Self::open_with(bytes, &ReadOptions::default(), &CancellationToken::new())
    }
    /// Read XML, relationships and embedded assets with explicit limits.
    pub fn open_with(bytes: impl Into<Arc<[u8]>>, options: &ReadOptions, cancel: &CancellationToken) -> Result<Self> {
        cancel.check()?;
        let archive = Archive::container(bytes.into(), options.limits)?;
        let mut doc = opc::Parts::new(archive, options, cancel)?.read()?;
        doc.output_limit = options.limits.total_bytes;
        Ok(doc)
    }
    /// Title from the document's core properties.
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
    /// Creator from the document's core properties.
    pub fn author(&self) -> Option<&str> {
        self.author.as_deref()
    }
    /// Number of top-level paragraphs and tables.
    pub fn block_count(&self) -> usize {
        self.blocks.len()
    }
    /// Optional embedded version 1 style template.
    pub fn template(&self) -> Option<&Value> {
        self.template.as_ref()
    }
    /// Present only on packages carrying a Postext review map.
    pub fn export_id(&self) -> Option<&str> {
        self.review.source.as_ref()?["exportId"].as_str()
    }
    /// Original editable design when explicitly recorded by the writer.
    pub fn export_design(&self) -> Option<&str> {
        self.review.source.as_ref()?["design"].as_str()
    }
    /// Structural findings reported while opening the package.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }
    fn targets<'a>(&'a self, options: &'a ImportOptions) -> Result<targets::Targets<'a>> {
        let template = options.template.as_ref().or(self.template.as_ref()).unwrap_or(&Value::Null);
        if !template.is_null() && template["version"] != 1 {
            return Err(invalid("expected a version 1 style template"));
        }
        Ok(targets::Targets::new(self, template, &options.config))
    }
    /// Convert visible text under the requested style and chapter policy.
    pub fn import(&self, options: &ImportOptions) -> Result<Import> {
        self.import_with(options, &CancellationToken::new())
    }
    /// As [Self::import], with cooperative cancellation.
    pub fn import_with(&self, options: &ImportOptions, cancel: &CancellationToken) -> Result<Import> {
        cancel.check()?;
        convert::run(self, options, cancel)
    }
}

fn invalid(message: impl Into<String>) -> Error {
    Error::Archive(format!("DOCX: {}", message.into()))
}
fn w(n: Node<'_, '_>, name: &str) -> bool {
    n.has_tag_name((WORD, name))
}
fn attr<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    n.attribute((WORD, name))
}
fn child<'a, 'i>(n: Node<'a, 'i>, name: &str) -> Option<Node<'a, 'i>> {
    n.children().find(|c| w(*c, name))
}
fn val<'a>(n: Node<'a, '_>, name: &str) -> Option<&'a str> {
    attr(child(n, name)?, "val")
}
fn enabled(n: Node<'_, '_>, name: &str) -> bool {
    child(n, name).is_some_and(|c| !matches!(attr(c, "val"), Some("false" | "off" | "0")))
}
