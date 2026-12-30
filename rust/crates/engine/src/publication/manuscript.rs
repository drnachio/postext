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
    /// Blank pictures stand for its diagrams. A file whose map was lost is
    /// written again without fonts, to be compared with.
    pub(super) sketch: bool,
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
        let styles = self.resolved_styles()?;
        crate::layout::place_works(self, &mut chapters, &styles.settings, None);
        let outline = Outline::build(self, &chapters, styles.as_ref());
        job.send(Stage::Complete, 1, Some(1))?;
        Ok(Manuscript { document: self, chapters, outline, fonts: None, exercises: None, sketch: false })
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
        Manuscript {
            document: self.document(),
            chapters,
            outline,
            fonts: Some(self.fonts()),
            exercises: None,
            sketch: false,
        }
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
    /// Use the formatted runs supplied by the application's processor for
    /// this manuscript. Explicit opt-in keeps ordinary chapter exports
    /// independent of the citations of a longer book.
    pub fn with_supplied_citations(mut self) -> Result<Self> {
        let given = self
            .document
            .context()
            .and_then(|c| c.cited())
            .filter(|c| c.supplied.is_some())
            .ok_or_else(|| Error::Configuration("missing formatted citations for this manuscript".into()))?;
        let edition = crate::citations::csl::Edition::of_book(
            self.document,
            self.chapters.iter().map(AsRef::as_ref),
            &given,
            &CancellationToken::new(),
        )?;
        self.outline.citations = std::sync::OnceLock::from(Arc::new(edition));
        Ok(self)
    }

    /// The diagrams of the edition: the fences in reading order, then those
    /// of the catalog. An editable export draws them when it has the faces
    /// of the book, see [Self::with_fonts].
    pub fn diagrams(&self) -> impl Iterator<Item = crate::diagrams::DiagramSource> {
        let doc = self.document;
        let written = self.chapters.iter().flat_map(move |chapter| {
            chapter.blocks().enumerate().filter_map(move |(index, block)| {
                let id = block.model.as_ref().filter(|m| m["kind"] == "diagram")?["id"].as_str()?;
                let spec = doc.block_resource(block)?.into_owned();
                Some(crate::diagrams::DiagramSource::written(id, chapter.range(index), spec))
            })
        });
        let catalog = doc.resources().iter().filter(|r| r.metadata()["kind"] == "diagram");
        written.chain(catalog.map(|r| crate::diagrams::DiagramSource::written(r.id(), None, r.metadata().clone())))
    }

    /// Whether its pictures have letters: a diagram, an engraved score or an
    /// SVG drawing with text. An editable export needs the faces of the book to draw them.
    pub fn has_lettered_pictures(&self) -> bool {
        let text = |svg: &[u8]| svg.windows(5).any(|w| w == b"<text");
        let lettered = |r: &crate::Resource| {
            r.metadata()["kind"] == "svg" && r.file().and_then(|f| self.document.file(f).ok()).is_some_and(|b| text(&b))
        };
        let scores = || self.document.engravings().iter().flat_map(|e| &e.systems).any(|s| text(s.svg.as_bytes()));
        self.diagrams().next().is_some() || scores() || self.document.resources().iter().any(lettered)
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
        Ok(outline.map(|outline| Self {
            document: self.document,
            chapters,
            outline,
            fonts: self.fonts,
            exercises,
            sketch: self.sketch,
        }))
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
                Ok(Publication {
                    format,
                    bytes,
                    files: vec![],
                    diagnostics: edition.diagnostics,
                    weight: None,
                    names: Default::default(),
                })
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
