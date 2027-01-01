//! Editable Office Open XML in memory. Manuscripts use native paragraphs,
//! headings, lists, note references, equations and review bookmarks.
//!
//! The default review copy contains the original Markdown, including
//! nonprinting text. Set [Options::include_source] to false before sharing
//! a copy with readers who should not receive the source.
mod columns;
mod dress;
mod fixed;
mod flow;
mod fonts;
mod furniture;
mod inline;
mod map;
mod math;
mod media;
mod numbering;
mod objects;
mod package;
pub use package::PreparedDocument;
mod passages;
mod read;
pub use read::inspection;
pub use read::{
    BookReview, Change, ChangeKind, ChangeStatus, ChapterMode, Comment, Import, ImportOptions, LeftAlone, Picture,
    ReadOptions, RecoveryNote, ReviewStatus, Revision, Table, WordDocument, WordVariant,
};
mod editor;
pub use editor::{ChapterIdentity, Editor, FontBinding, ReviewParts};
mod styles;
use super::{ExportOptions, Format, Manuscript, Metadata, Publication};
use crate::{
    CancellationToken, Diagnostic, Document, Error, ParsedChapter, Progress, Result, Snapshot, Stage, Styles,
    runtime::Job, xml::Xml,
};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// Typeset one TeX expression as an editable Office Math fragment.
///
/// The receiving WordprocessingML story declares the standard `m` and
/// `w` prefixes. Inline output is one `m:oMath`. Displays place that element
/// inside `m:oMathPara`. Size is in half-points, from 2 through 3276.
/// On failure keep the original source for review. This operation does not
/// load a font, open a document, resolve references or start a process.
pub fn tex_to_omml(tex: &str, display: bool, half_points: u16) -> Result<String> {
    let size = checked_size(half_points)?;
    math::equation(&crate::math::Formula::parse(tex, display)?, None, Some(size))
}

/// Convert standalone TeX to editable Office Math with optional run formatting.
/// Omitted properties inherit the math font and size of the receiving document.
/// A size, when provided, is in half-points and follows [tex_to_omml].
/// An empty formula produces an empty equation for editing. A supplied
/// font name may use up to 65,535 UTF-8 bytes. The formatting repeated
/// across its runs must fit within 16 MiB per expression.
pub fn tex_to_omml_with_style(
    tex: &str,
    display: bool,
    font: Option<&str>,
    half_points: Option<u16>,
) -> Result<String> {
    let size = half_points.map(checked_size).transpose()?;
    math::equation(&crate::math::Formula::standalone(tex, display, false)?, font, size)
}

fn checked_size(half_points: u16) -> Result<i64> {
    if !(2..=3276).contains(&half_points) {
        return Err(Error::Configuration("Office Math size outside 2..=3276 half-points".into()));
    }
    Ok(i64::from(half_points))
}

/// Policy for a Word export. All inputs are local to the operation.
#[derive(Clone, Debug)]
pub struct Options {
    /// Identifier used to associate a review with its origin. When absent,
    /// derive an ID from the selected chapters and modification date.
    pub export_id: Option<String>,
    /// Include the version 1 review map, hidden bookmarks, original Markdown
    /// and document fingerprints. Disable to omit the private review data.
    pub include_source: bool,
}
impl Default for Options {
    fn default() -> Self {
        Self { export_id: None, include_source: true }
    }
}

struct Writer<'a> {
    editor: Option<&'a Editor>,
    styles: Arc<Styles>,
    /// The pages as they are printed, of the book and of the styles of
    /// section that have their own.
    papers: BTreeMap<Option<usize>, crate::PageStyle>,
    fonts: fonts::Plan,
    /// For the letters of the pictures.
    faces: Option<crate::FontLibrary>,
    slots: furniture::Slots,
    plain: bool,
    fixed: bool,
    /// Places of the Markdown that a word of an exercise already leads to.
    placed: std::collections::BTreeSet<(usize, usize)>,
    items: Option<fixed::Items>,
    meta: Metadata,
    explicit_language: bool,
    options: &'a ExportOptions,
    body: String,
    notes: String,
    media: media::Catalog,
    picture_ids: BTreeSet<String>,
    /// Some figure writes words on its picture.
    labelled: bool,
    table_styles: BTreeMap<String, String>,
    design_styles: BTreeMap<String, String>,
    drawing: usize,
    controls: usize,
    note_ids: BTreeMap<crate::BlockId, usize>,
    notes_written: usize,
    /// The contents still to print, and the bookmarks of the headings that
    /// they lead to.
    contents: BTreeMap<crate::BlockId, crate::layout::Listing>,
    headings: BTreeMap<crate::BlockId, String>,
    lists: flow::lists::Catalog,
    /// The styles of the book on the sheets of its styled sections.
    sheets: BTreeMap<usize, Option<Arc<Styles>>>,
    /// The styles of the exercises, and those of the one being written.
    looks: BTreeMap<String, Arc<crate::exercises::Looks>>,
    look: Option<Arc<crate::exercises::Looks>>,
    headers: Vec<String>,
    footers: Vec<String>,
    /// Their numbers, by what they print.
    running: BTreeMap<String, usize>,
    links: Vec<String>,
    note_links: Vec<String>,
    anchors: BTreeMap<String, String>,
    inline_anchors: BTreeMap<crate::BlockId, Vec<(i64, String)>>,
    bookmarks: BTreeSet<String>,
    // Each run points to a marker definition and keeps its own restart.
    list_starts: Vec<numbering::List>,
    /// The diagrams of the book, drawn in its faces.
    drawings: flow::local::Drawings,
    callouts: flow::callout::Catalog,
    paragraph_styles: flow::group::Catalog,
    /// Character styles of the labels, by the id of the book.
    chips: BTreeMap<String, (String, String)>,
    review: map::Log,
    settings: String,
    /// The chapter styles of the book, and the one being worn, from one.
    dresses: Vec<dress::Dress>,
    dress: usize,
    /// What has been written in a chapter style: in the story or in the
    /// notes, from where to where, and which.
    worn: Vec<dress::Worn>,
    warnings: Vec<Diagnostic>,
    /// The last East Asian layout, each with a number of its own.
    eastern: usize,
    warned_body_lines: bool,
    /// The colours of the page being written, and those of the pages before.
    tone: Option<flow::composed::Tone>,
    tones: Vec<flow::composed::Tone>,
}

pub(super) fn publish(
    source: &Manuscript<'_>,
    format: Format,
    options: &ExportOptions,
    job: &mut Job<'_>,
) -> Result<Publication> {
    editor::file(source, format, options, job, None)
}

/// Combine independently composed volumes into a single page-faithful
/// Word review. Each snapshot keeps its own page size, numbering and fonts.
/// Metadata comes from the first volume. Review copies require distinct
/// chapter file names across volumes. For a single book, use
/// [Snapshot::export_with] with [Format::DocxFacsimile].
pub fn facsimile(
    volumes: &[Snapshot],
    options: &ExportOptions,
    cancel: &CancellationToken,
    mut report: impl FnMut(Progress<'_>),
) -> Result<Publication> {
    let mut job = Job { cancel, report: &mut report, pass: 1 };
    job.send(Stage::Export, 0, None)?;
    let output = placed(volumes, options, &mut job)?;
    output.check_size(options.max_bytes)?;
    job.send(Stage::Complete, 1, Some(1))?;
    Ok(output)
}

pub(super) fn placed(volumes: &[Snapshot], options: &ExportOptions, job: &mut Job<'_>) -> Result<Publication> {
    let first =
        volumes.first().ok_or_else(|| Error::Configuration("a Word facsimile needs at least one book".into()))?;
    let format = Format::DocxFacsimile;
    let chapters = volumes.iter().flat_map(|v| v.document().chapters()).collect::<Vec<_>>();
    if options.word.include_source {
        let mut files = BTreeSet::new();
        if chapters.iter().any(|c| !files.insert(c.file.as_ref())) {
            return Err(Error::Configuration("duplicate chapter file name in Word review".into()));
        }
    }
    let mut writer = Writer::new(first.document(), first.chapter(0), format, options, None)?;
    writer.review.qualify_figures = chapters.len() > 1;
    for view in volumes {
        writer.plan_fonts(view.document(), Some(view.fonts()), job.cancel)?;
    }
    writer.pages(volumes, job)?;
    let bytes = writer.pack(&chapters, job)?;
    Ok(Publication {
        format,
        bytes,
        files: vec![],
        diagnostics: writer.warnings,
        weight: None,
        names: Default::default(),
    })
}

impl<'a> Writer<'a> {
    fn new(
        doc: &Document,
        first: Option<&ParsedChapter>,
        format: Format,
        options: &'a ExportOptions,
        editor: Option<&'a Editor>,
    ) -> Result<Self> {
        let fm = first.map(|c| &c.front.metadata).unwrap_or(&serde_json::Value::Null);
        let meta = options.metadata.for_document(doc, fm)?;
        let mut styles = doc.resolved_styles()?;
        let paper = styles.page.clone();
        if format == Format::Docx {
            let page = columns::poured(&paper, styles.body.rtl);
            Arc::make_mut(&mut styles).page = page;
        }
        Ok(Self {
            editor,
            papers: BTreeMap::from([(None, paper)]),
            slots: furniture::Slots::read(&styles.settings),
            styles,
            fonts: fonts::Plan::default(),
            faces: None,
            plain: format == Format::DocxSemantic,
            fixed: format == Format::DocxFacsimile,
            placed: Default::default(),
            items: None,
            meta,
            explicit_language: !options.metadata.language.trim().is_empty()
                || doc.config()["locale"].as_str().is_some_and(|s| !s.is_empty())
                || fm["lang"].as_str().is_some_and(|s| !s.is_empty()),
            options,
            body: String::new(),
            notes: String::new(),
            media: media::Catalog::default(),
            picture_ids: Default::default(),
            labelled: false,
            table_styles: BTreeMap::new(),
            design_styles: BTreeMap::new(),
            drawing: 0,
            controls: 0,
            note_ids: BTreeMap::new(),
            notes_written: 0,
            contents: BTreeMap::new(),
            headings: BTreeMap::new(),
            lists: BTreeMap::new(),
            sheets: BTreeMap::new(),
            looks: BTreeMap::new(),
            look: None,
            headers: vec![],
            footers: vec![],
            running: BTreeMap::new(),
            links: vec![],
            note_links: vec![],
            anchors: BTreeMap::new(),
            inline_anchors: BTreeMap::new(),
            bookmarks: BTreeSet::new(),
            list_starts: vec![],
            drawings: Default::default(),
            callouts: Default::default(),
            paragraph_styles: Default::default(),
            chips: BTreeMap::new(),
            review: map::Log::new(options.word.include_source),
            settings: if options.word.include_source && format != Format::DocxFacsimile {
                map::settings(doc, editor.is_some())
            } else {
                String::new()
            },
            dresses: vec![],
            dress: 0,
            worn: vec![],
            warnings: vec![],
            eastern: 0,
            warned_body_lines: false,
            tone: None,
            tones: vec![],
        })
    }
}

fn twips(px: f64, dpi: f64) -> i64 {
    (px * 1440. / dpi).round() as i64
}
