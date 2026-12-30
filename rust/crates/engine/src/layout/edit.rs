//! Transactional inline editing. Positions always belong to the supplied
//! revision. The normal document pass is the correctness fallback.
mod local;
mod place;
pub(super) use local::{Change, independent};

use super::{Revision, compose_reusing};
use crate::{
    BlockId, CancellationToken, Document, Error, Offset, Paragraph, Progress, Rect, Result, Session, Snapshot,
    SourceRange, Stage, runtime::Job,
};
use std::ops::Range;
use std::sync::Arc;

/// One replacement in original chapter Markdown, expressed in UTF-8 bytes.
#[derive(Clone, Debug)]
pub struct Edit<'a> {
    /// Revision from which the editor read the range.
    pub revision: u64,
    /// Zero-based chapter number.
    pub chapter: usize,
    /// Half-open byte range. Empty ranges insert text.
    pub bytes: Range<usize>,
    /// Replacement Markdown. Use the empty string to remove text.
    pub text: &'a str,
}
impl<'a> Edit<'a> {
    /// Build a replacement for an exact snapshot.
    pub fn new(view: &Snapshot, chapter: usize, bytes: Range<usize>, text: &'a str) -> Self {
        Self { revision: view.revision(), chapter, bytes, text }
    }

    /// Convert offsets used by JavaScript and other UTF-16 consumers.
    /// Both endpoints must lie on scalar boundaries.
    pub fn utf16(view: &Snapshot, chapter: usize, units: Range<usize>, text: &'a str) -> Result<Self> {
        if units.start > units.end {
            return Err(Error::InvalidPosition);
        }
        let source = &view.document().chapter(chapter).ok_or(Error::InvalidPosition)?.source;
        let start = source.at_utf16(units.start)?.utf8;
        let end = source.at_utf16(units.end)?.utf8;
        Ok(Self::new(view, chapter, start..end, text))
    }

    fn apply(&self, doc: &Document) -> Result<Document> {
        if self.revision != doc.revision() {
            return Err(Error::StaleRevision);
        }
        doc.replace(self.chapter, self.bytes.clone(), self.text)
    }
}

/// A region to paint again. Coordinates are physical page pixels.
#[derive(Clone, Debug, PartialEq)]
pub struct Damage {
    /// Physical page index of the new snapshot.
    pub page: usize,
    /// Conservative region, including old and new extents.
    pub bounds: Rect,
    /// Changed source block when damage is localized to one paragraph.
    pub block: Option<BlockId>,
}

/// How much layout work an edit required.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Reflow {
    /// No source bytes changed.
    Unchanged,
    /// The flow and its dependencies are identical.
    Paragraph,
    /// Layout stopped at a region boundary or an unchanged successor.
    Region,
    /// Layout continued to the end of the publication. Unaffected pages
    /// before the edit and natural paragraphs can be reused.
    Publication,
}

pub(super) type Recomposition = (Snapshot, Vec<Damage>, Reflow);

/// Result of an atomic edit. Old pages that survive the update can still
/// refer to different absolute offsets in the new source.
#[derive(Clone, Debug)]
pub struct Update {
    /// New revision, ready for queries.
    pub snapshot: Snapshot,
    /// Span replaced in the previous source.
    pub before: SourceRange,
    /// Span occupied by the replacement.
    pub after: SourceRange,
    /// New and changed page regions, in page order.
    pub damage: Vec<Damage>,
    /// Pages to discard at the end of the previous revision.
    pub removed_pages: Range<usize>,
    /// Which proof of reuse was available.
    pub reflow: Reflow,
}

/// Speculative paragraph for immediate feedback while a document pass is
/// pending. Its geometry is relative to the paragraph, before pagination.
#[derive(Clone, Debug)]
pub struct Preview {
    /// Revision to which this preview applies.
    pub revision: u64,
    /// Logical block that would be replaced.
    pub block: BlockId,
    /// Prospective lines and their local source correspondence.
    pub paragraph: Paragraph,
    /// Whether this change can be applied without reflowing adjacent text.
    pub preserves_flow: bool,
}

impl Session {
    /// Measure only an isolated paragraph, without changing the document.
    /// Returns None when the edit needs wider Markdown or layout context.
    pub fn preview(&mut self, edit: Edit<'_>) -> Result<Option<Preview>> {
        self.project_preview(edit, |p, _| p)
    }

    /// Predict the paragraph and share its proposed text and attributed
    /// spans. Resolve a proposed run with [GlyphRun::hyperlink](super::super::GlyphRun::hyperlink)
    /// against this text. The committed snapshot still has the old targets.
    pub fn preview_with_text(&mut self, edit: Edit<'_>) -> Result<Option<(Preview, crate::markup::Text)>> {
        self.project_preview(edit, |p, text| (p, text.clone()))
    }

    fn project_preview<T>(
        &mut self,
        edit: Edit<'_>,
        project: impl FnOnce(Preview, &crate::markup::Text) -> T,
    ) -> Result<Option<T>> {
        let doc = edit.apply(&self.document)?;
        let Some(old) = self.current.clone() else { return Ok(None) };
        let Some(change) = local::prepare(self, &edit, &old, &doc, &CancellationToken::new())? else { return Ok(None) };
        let prediction = Preview {
            revision: old.revision(),
            block: change.id,
            paragraph: change.visible().clone(),
            preserves_flow: change.fits(&old),
        };
        Ok(Some(project(prediction, &change.measured.text)))
    }

    /// Commit an edit and return an immutable result with the dirty regions.
    pub fn edit(&mut self, edit: Edit<'_>) -> Result<Update> {
        self.edit_with(edit, &CancellationToken::new(), |_| {})
    }

    /// Cancellation, invalid coordinates and layout failures leave both
    /// the current document and the last snapshot untouched.
    pub fn edit_with(
        &mut self,
        edit: Edit<'_>,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Update> {
        cancel.check()?;
        if self.document.revision() != edit.revision {
            return Err(Error::StaleRevision);
        }
        let before = self.document.range(edit.chapter, edit.bytes.clone())?;
        let source = &self.document.chapter(edit.chapter).ok_or(Error::InvalidPosition)?.source;
        let mut job = Job { cancel, report: &mut report, pass: 0 };
        let old = self.current.clone();
        if let Some(view) = &old
            && source.slice(edit.bytes.clone())? == edit.text
        {
            job.send(Stage::Complete, 0, Some(0))?;
            return Ok(Update {
                snapshot: view.clone(),
                before,
                after: before,
                damage: vec![],
                removed_pages: 0..0,
                reflow: Reflow::Unchanged,
            });
        }
        let doc = edit.apply(&self.document)?;
        let after = SourceRange { end: before.start + Offset::len_of(edit.text), ..before };
        let old_count = old.as_ref().map_or(0, Snapshot::page_count);
        let (snapshot, damage, reflow) = self.or_as_before(|session| {
            let done = session.refresh(&doc, &edit, old.as_ref(), &mut job)?;
            job.send(Stage::Complete, done.0.page_count(), Some(done.0.page_count()))?;
            Ok(done)
        })?;
        let removed_pages = old_count.min(snapshot.page_count())..old_count;
        self.document = doc;
        self.current = Some(snapshot.clone());
        Ok(Update { snapshot, damage, reflow, removed_pages, before, after })
    }

    fn refresh(
        &mut self,
        doc: &Document,
        edit: &Edit<'_>,
        old: Option<&Snapshot>,
        job: &mut Job<'_>,
    ) -> Result<Recomposition> {
        job.send(Stage::Parse, 0, None)?;
        let mut change = None;
        // The definitions beside the text are set on whole layouts.
        let settled = |old: &&Snapshot| {
            // Another place in the book, which changed nothing here, can
            // still change what new words refer to.
            let read = old.book.as_ref().and_then(|b| b.outline.given.as_ref()).map(Arc::as_ptr);
            read == doc.context().and_then(|c| c.outline.as_ref()).map(Arc::as_ptr)
        };
        if let Some(previous) = old.filter(settled).filter(|_| super::glossary::margin::settings(doc).is_none()) {
            if doc.editing()
                && let Some(update) = super::flow::returns::attempt(previous, doc, edit, self, job)?
            {
                return Ok(update);
            }
            change = local::prepare(self, edit, previous, doc, job.cancel)?;
            job.cancel.check()?;
            if let Some(candidate) = &change {
                job.pass = 1;
                job.send(Stage::Measure, candidate.measurements, Some(candidate.measurements))?;
                if candidate.fits(previous) {
                    let (snapshot, damage) = candidate.publish(previous, doc, None, job)?;
                    return Ok((snapshot, damage, Reflow::Paragraph));
                }
                // A paragraph on another page can change the guide words there.
                if candidate.moves(previous) && !super::furniture::marks::used(previous.styles()) {
                    if let Some(region) = super::flow::region(previous, candidate.id, &candidate.measured, job)? {
                        let (snapshot, damage) = candidate.publish(previous, doc, Some(region), job)?;
                        return Ok((snapshot, damage, Reflow::Region));
                    }
                    if let Some(update) = super::flow::resume(previous, doc, candidate, self, job)? {
                        return Ok(update);
                    }
                }
                if let Some(update) = super::flow::chapter::attempt(previous, doc, candidate, self, job)? {
                    return Ok(update);
                }
            }
        }
        let revision = old.map(|previous| Revision {
            previous,
            changed: edit.chapter,
            parsed: change.as_ref().map(|c| c.parsed.clone()),
            seed: change.map(|c| (c.id, c.measured, c.measurements)),
        });
        let result = compose_reusing(self, doc, revision, job)?;
        let mut damage = vec![];
        for (page, new) in result.pages.iter().enumerate() {
            if old.and_then(|s| s.pages.get(page)).is_none_or(|p| !Arc::ptr_eq(p, new)) {
                damage.push(Damage { page, bounds: new.bounds, block: None })
            }
        }
        Ok((result, damage, Reflow::Publication))
    }
}
