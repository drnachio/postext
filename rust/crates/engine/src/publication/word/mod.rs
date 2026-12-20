//! Editable Office Open XML in memory. Manuscripts use native paragraphs,
//! headings, lists, note references, equations and review bookmarks.
//!
//! The default review copy contains the original Markdown, including
//! nonprinting text. Set [Options::include_source] to false before sharing
//! a copy with readers who should not receive the source.
mod flow;
mod furniture;
mod inline;
mod map;
mod math;
mod numbering;
mod package;
mod read;
pub use read::{
    Change, ChangeKind, ChangeStatus, ChapterMode, Comment, Import, ImportOptions, Picture, ReadOptions, Revision,
    Table, WordDocument, WordVariant,
};
mod styles;
use super::{ExportOptions, Format, Manuscript, Metadata, Publication};
use crate::{Diagnostic, Error, Result, Stage, Styles, runtime::Job, xml::Xml};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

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
    styles: Arc<Styles>,
    plain: bool,
    meta: Metadata,
    options: &'a ExportOptions,
    body: String,
    notes: String,
    note_ids: BTreeMap<crate::BlockId, usize>,
    headers: Vec<String>,
    footers: Vec<String>,
    links: Vec<String>,
    note_links: Vec<String>,
    anchors: BTreeMap<String, String>,
    bookmarks: BTreeSet<String>,
    list_starts: Vec<(bool, usize)>,
    extra: BTreeSet<String>,
    review: map::Log,
    warnings: Vec<Diagnostic>,
}

pub(super) fn publish(
    source: &Manuscript<'_>,
    format: Format,
    options: &ExportOptions,
    job: &mut Job<'_>,
) -> Result<Publication> {
    let doc = source.document();
    let fm = source.chapter(0).map(|c| &c.front.metadata).unwrap_or(&serde_json::Value::Null);
    let meta = options.metadata.for_document(doc, fm)?;
    let styles = doc.resolved_styles()?;
    let mut writer = Writer {
        styles,
        plain: format == Format::DocxSemantic,
        meta,
        options,
        body: String::new(),
        notes: String::new(),
        note_ids: BTreeMap::new(),
        headers: vec![],
        footers: vec![],
        links: vec![],
        note_links: vec![],
        anchors: BTreeMap::new(),
        bookmarks: BTreeSet::new(),
        list_starts: vec![],
        extra: BTreeSet::new(),
        review: map::Log::new(options.word.include_source),
        warnings: vec![],
    };
    writer.flow(source, job)?;
    let bytes = writer.pack(source, job)?;
    Ok(Publication { format, bytes, files: vec![], diagnostics: writer.warnings })
}

fn twips(px: f64, dpi: f64) -> i64 {
    (px * 1440. / dpi).round() as i64
}
