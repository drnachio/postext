//! A returned book has two possible uses. A conversion needs the body
//! blocks. An editor needs the review records, including unmarked text
//! used for recovery. Keep the two results distinct in the public API.
use super::{
    CancellationToken, Document, ReadOptions, RecoveryNote, Result, ReviewStatus, Revision, WordDocument, opc,
};
use crate::{ExportOptions, publication::word::Editor};
use std::sync::Arc;

/// A Word review with its anchors, styles, comments and recovery data.
/// The body of each completed XML batch is released while reading.
/// To convert the visible story into a new book, open a [WordDocument].
#[derive(Debug)]
pub struct BookReview(pub(super) WordDocument);

impl BookReview {
    /// Detect review data with the same main-story allowance as [Self::open].
    /// A surviving trace alone cannot identify the original manuscript.
    pub fn status(bytes: impl Into<Arc<[u8]>>, cancel: &CancellationToken) -> Result<ReviewStatus> {
        cancel.check()?;
        opc::Parts::for_review(bytes.into(), &ReadOptions::default(), cancel)?.status()
    }

    /// Read a returned book, including a formatted edition with many
    /// short runs. Only the streamed UTF-8 main story may use up to
    /// 512 MiB and 24 million XML nodes. Other parts, XML batches,
    /// private maps and aggregate sizes keep the [ReadOptions] defaults.
    pub fn open(bytes: impl Into<Arc<[u8]>>, cancel: &CancellationToken) -> Result<Self> {
        cancel.check()?;
        opc::Parts::for_review(bytes.into(), &ReadOptions::default(), cancel)?.review()
    }

    /// Identifier of the mapped export.
    pub fn export_id(&self) -> Option<&str> {
        self.0.export_id()
    }

    /// Design named by the export.
    pub fn export_design(&self) -> Option<&str> {
        self.0.export_design()
    }

    /// Whether a trace or bookmark survived the loss of the source map.
    pub fn map_lost(&self) -> bool {
        self.0.map_lost()
    }

    /// Attempt recovery against the supplied book. Inspect every loss
    /// before adopting a revision. See [WordDocument::recover_with].
    pub fn recover(&mut self, book: &Document, cancel: &CancellationToken) -> Result<Option<Vec<RecoveryNote>>> {
        self.0.recover_with(book, cancel)
    }

    /// Rebuild the editor's private review data without modifying the book.
    pub fn rebuild_review(
        &self,
        book: &Document,
        editor: &Editor,
        options: &ExportOptions,
        supplied_citations: bool,
        cancel: &CancellationToken,
    ) -> Result<Option<Vec<u8>>> {
        self.0.rebuild_review(book, editor, options, supplied_citations, cancel)
    }

    /// Attach the editor's previously rebuilt review data.
    pub fn restore_review(&mut self, data: &[u8], cancel: &CancellationToken) -> Result<bool> {
        self.0.restore_review(data, cancel)
    }

    /// Propose a revision against the current manuscript.
    pub fn apply(&self, current: &Document, cancel: &CancellationToken) -> Result<Revision> {
        self.0.apply_with(current, cancel)
    }

    /// Propose a revision using the editor's chapter identifiers.
    pub fn apply_named<'a>(
        &self,
        current: &Document,
        ids: impl IntoIterator<Item = &'a str>,
        cancel: &CancellationToken,
    ) -> Result<Revision> {
        self.0.apply_named(current, ids, cancel)
    }
}
