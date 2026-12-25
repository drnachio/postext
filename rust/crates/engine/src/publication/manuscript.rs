//! Editorial structure before visual measurement. Logical exports can
//! share both the current parser and all counters with the print edition.
use super::{ExportOptions, Format, Publication};
use crate::{
    CancellationToken, Document, Error, ParsedChapter, Parser, Progress, Result, Snapshot, Stage, layout::Outline,
    runtime::Job,
};
use std::sync::Arc;

/// A selected edition with source blocks, structural metadata and resolved numbering.
/// Any number of logical outputs can borrow the same instance, without fonts or a VDT.
pub struct Manuscript<'a> {
    pub(super) document: &'a Document,
    pub(super) chapters: Vec<Arc<ParsedChapter>>,
    pub(super) outline: Outline,
    pub(super) fonts: Option<&'a crate::FontLibrary>,
    /// Its exercises, once it is prepared to be printed.
    pub(super) exercises: Option<Arc<crate::exercises::Exercises>>,
}
impl Document {
    /// Parse the current edition without selecting fonts or composing print pages.
    pub fn manuscript(&self) -> Result<Manuscript<'_>> {
        self.manuscript_with(&CancellationToken::new(), |_| {})
    }

    /// Build a manuscript with cooperative cancellation and chapter progress.
    pub fn manuscript_with(
        &self,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Manuscript<'_>> {
        let mut job = Job { cancel, report: &mut report, pass: 1 };
        let count = self.chapter_count();
        job.send(Stage::Parse, 0, Some(count))?;
        let mut parser = Parser::new();
        let mut chapters = Vec::with_capacity(count);
        for c in 0..count {
            chapters.push(Arc::new(parser.chapter(self, c)?));
            job.send(Stage::Parse, c + 1, Some(count))?;
        }
        let outline = Outline::build(self, &chapters, self.resolved_styles()?.as_ref());
        job.send(Stage::Complete, 1, Some(1))?;
        Ok(Manuscript { document: self, chapters, outline, fonts: None, exercises: None })
    }
}
impl Snapshot {
    /// Reuse the parsed chapters of this revision, without decoding Markdown again.
    pub fn manuscript(&self) -> Manuscript<'_> {
        let chapters: Vec<_> = self.chapters.iter().map(|c| c.parsed.clone()).collect();
        let outline = Outline::build(self.document(), &chapters, self.styles());
        if let Some(resolved) = &self.citations {
            let _ = outline.citations.set(resolved.clone());
        }
        Manuscript { document: self.document(), chapters, outline, fonts: Some(self.fonts()), exercises: None }
    }
}
impl crate::Session {
    /// Parse without pagination, using the same project and application
    /// faces as the next composition. Reuse an existing snapshot if available.
    pub fn manuscript(&self) -> Result<Manuscript<'_>> {
        if let Some(view) = self.snapshot() {
            return Ok(view.manuscript());
        }
        Ok(self.document().manuscript()?.with_fonts(self.fonts()))
    }
}
impl<'a> Manuscript<'a> {
    /// Select a complete, already resolved library for logical publication.
    /// This overrides automatic project face loading. No fonts are copied
    /// into a Word file without permission in both the descriptor and face.
    pub fn with_fonts(mut self, fonts: &'a crate::FontLibrary) -> Self {
        self.fonts = Some(fonts);
        self
    }

    /// Resolve citation positions, formatted runs and bibliography once for
    /// this edition. The result is shared by subsequent exports.
    pub fn citations(&self) -> Result<&crate::citations::csl::Edition> {
        self.citations_with(&CancellationToken::new())
    }

    /// Like [Self::citations], respecting cancellation even on a cache hit.
    /// An error or cancellation never populates the cache.
    pub fn citations_with(&self, cancel: &CancellationToken) -> Result<&crate::citations::csl::Edition> {
        self.outline.citations(self.document, &self.chapters, cancel).map(AsRef::as_ref)
    }

    /// The same manuscript with its citations and exercises as they are
    /// printed, when it has any.
    pub(super) fn printed(&self, cancel: &CancellationToken) -> Result<Option<Self>> {
        let styles = self.document.resolved_styles()?;
        let mut outline = self.outline.printing_citations(self.document, &self.chapters, &styles, cancel)?;
        let locale = self.document.locale();
        let exercises = crate::exercises::resolve(&self.chapters, &styles, |_| &*styles, locale, cancel)?;
        let exercises = (!exercises.all().is_empty()).then(|| Arc::new(exercises));
        if let Some(exercises) = &exercises {
            outline
                .get_or_insert_with(|| Outline::build(self.document, &self.chapters, &styles))
                .place_exercises(exercises, &self.chapters);
        }
        let chapters = self.chapters.clone();
        Ok(outline.map(|outline| Self { document: self.document, chapters, outline, fonts: self.fonts, exercises }))
    }

    /// Source edition borrowed by this manuscript.
    pub fn document(&self) -> &'a Document {
        self.document
    }

    /// Structured source with inline marks and original source positions.
    pub fn chapter(&self, index: usize) -> Option<&ParsedChapter> {
        self.chapters.get(index).map(AsRef::as_ref)
    }

    /// Publish a logical format with the edition's defaults.
    pub fn export(&self, format: Format) -> Result<Publication> {
        self.export_with(format, &ExportOptions::default(), &CancellationToken::new(), |_| {})
    }

    /// Publish with explicit settings, cancellation and progress. Physical
    /// output formats need a composed snapshot and return an error here.
    pub fn export_with(
        &self,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
    ) -> Result<Publication> {
        let mut job = Job { cancel, report: &mut report, pass: 1 };
        job.send(Stage::Export, 0, None)?;
        let output = self.publish(format, options, &mut job)?;
        output.check_size(options.max_bytes)?;
        job.send(Stage::Complete, 1, Some(1))?;
        Ok(output)
    }

    pub(super) fn publish(&self, format: Format, options: &ExportOptions, job: &mut Job<'_>) -> Result<Publication> {
        match format {
            Format::Docx | Format::DocxSemantic => super::word::publish(self, format, options, job),
            Format::Jats | Format::Bits => {
                let record = self.write_scholarly(format, options, job)?;
                Ok(record.into_publication())
            }
            Format::Brf | Format::Pef => {
                let edition = self.braille_with(options, job)?;
                let bytes = edition.encode(format, options)?;
                Ok(Publication { format, bytes, files: vec![], diagnostics: edition.diagnostics, weight: None })
            }
            _ => Err(Error::Unsupported("this format requires a composed snapshot".into())),
        }
    }
}
impl Publication {
    pub(super) fn check_size(&self, limit: usize) -> Result<()> {
        let mut remaining = limit;
        for data in std::iter::once(&self.bytes).chain(self.files.iter().map(|f| &f.bytes)) {
            remaining = remaining.checked_sub(data.len()).ok_or(Error::Limit("publication bytes"))?;
        }
        Ok(())
    }
}
