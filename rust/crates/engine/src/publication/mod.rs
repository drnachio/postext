//! In-memory publication. Physical outputs visit the display list. Flowing
//! outputs preserve the structure of the publication, independently of zoom
//! level, page boundaries and font rasterization. No files are opened here.
mod book;
pub(crate) use book::external;
pub mod braille;
mod cells;
mod comic;
mod detach;
mod diagram;
mod files;
mod holes;
pub mod idml;
pub mod ink;
mod lettering;
mod literal;
mod manuscript;
mod names;
pub mod scholarly;
pub mod word;
pub use manuscript::Manuscript;
mod container;
pub mod course;
mod media;
mod metadata;
mod missing;
#[cfg(feature = "pdf")]
pub mod pdf;
mod reader;
pub use reader::versions::HtmlVersion;
pub use reader::weight::{EpubDelivery, EpubFile, EpubPicture, EpubRoyalty, EpubWeight};
mod single;
mod tint;
pub use metadata::Metadata;
#[cfg(feature = "raster")]
pub(crate) mod raster;
mod svg;
mod xml;

use crate::{CancellationToken, Color, Diagnostic, Error, Progress, Rect, Result, Snapshot, Stage, runtime::Job};
#[cfg(feature = "raster")]
pub use raster::{Bitmap, Rasterizer};

/// A publication format. A build without an optional encoder returns
/// [Error::Unsupported] for that target.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum Format {
    /// Portable Document Format. Enable the pdf feature for in-process writing.
    Pdf,
    /// Self-contained HTML reader with fixed page geometry.
    Html,
    /// Semantic, reflowable single-file HTML.
    HtmlReflowable,
    /// Reflowable EPUB 3 with navigation and reading order.
    Epub,
    /// Pre-paginated EPUB 3 with fixed page geometry.
    EpubFixed,
    /// North American six-dot Braille ASCII with CRLF and page separators.
    Brf,
    /// Portable Embosser Format with Unicode braille cells.
    Pef,
    /// JATS journal article with companion assets.
    Jats,
    /// BITS book with a table of contents and back matter.
    Bits,
    /// An LMS course package. Enable the course feature to write it.
    Scorm,
    /// Editable InDesign Markup Language package built from placed pages.
    Idml,
    /// Editable Word book using the resolved page design and paragraph styles.
    Docx,
    /// Editable Word manuscript using the neutral style sheet.
    DocxSemantic,
    /// Editable page-anchored text boxes and drawings from the visual document.
    DocxFacsimile,
    /// Self-contained page with positioned glyph outlines.
    Svg,
    /// Lossless RGBA page.
    Png,
    /// Opaque RGB page. Transparent areas are composited onto white.
    Jpeg,
    /// Lossless WebP page with alpha.
    WebP,
}

impl Format {
    /// Whether this build can publish directly from a manuscript without
    /// selecting fonts or composing print pages.
    pub fn supports_manuscript(self) -> bool {
        matches!(self, Self::Brf | Self::Pef | Self::Jats | Self::Bits | Self::Docx | Self::DocxSemantic)
    }

    /// Media type of the primary output.
    pub fn mime(self) -> &'static str {
        match self {
            Self::Pdf => "application/pdf",
            Self::Idml => idml::MIMETYPE,
            Self::Docx | Self::DocxSemantic | Self::DocxFacsimile => {
                "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
            }
            Self::Html | Self::HtmlReflowable => "text/html",
            Self::Epub | Self::EpubFixed => "application/epub+zip",
            Self::Brf => "application/x-brf",
            Self::Pef => "application/x-pef+xml",
            Self::Jats | Self::Bits => "application/xml",
            Self::Scorm => "application/zip",
            Self::Svg => "image/svg+xml",
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
            Self::WebP => "image/webp",
        }
    }
}

/// Options local to a single export. The source and its layout stay unchanged.
#[derive(Clone, Debug)]
pub struct ExportOptions {
    /// Metadata overrides. Defaults come from the front matter and project.
    pub metadata: Metadata,
    /// Optional per-export overrides for the PDF writer.
    #[cfg(feature = "pdf")]
    pub pdf: pdf::Options,
    /// InDesign page geometry, story and packaging policy.
    pub idml: idml::Options,
    /// Word review and source-embedding policy.
    pub word: word::Options,
    /// Embosser settings. Unspecified fields inherit the project configuration.
    pub braille: braille::Options,
    /// Interchange profiles for journal articles and books.
    pub scholarly: scholarly::Options,
    /// Organization and scoring for SCORM packages.
    pub course: course::CourseOptions,
    /// Include approved, redistributable fonts in reflowable publications
    /// and in formatted and page-faithful Word documents.
    pub embed_fonts: bool,
    /// Optional cover image bytes, overriding the project's thumbnail.
    pub cover: Option<std::sync::Arc<[u8]>>,
    /// The cover image is a rendering of page one. A fixed EPUB keeps
    /// its catalogue image and uses the original page in the spine.
    pub cover_shows_first_page: bool,
    /// Zero-based physical page for single-page formats.
    pub page: usize,
    /// Optional visible area in document pixels for page formats.
    pub region: Option<Rect>,
    /// Backdrop under the page in SVG and raster targets. Set [Color::CLEAR]
    /// to retain transparency where the page has no background of its own.
    pub paper: Color,
    /// Draw the pages below in the holes of a die-cut page, in SVG and raster
    /// targets. Without it the holes are transparent. Fixed-page books always
    /// draw them, and a PDF marks the cut on a plate of its own instead.
    pub beneath: bool,
    /// Show the page in raster targets as the press prints it: its colours
    /// through the output profile (`print.outputProfile`), on the white of
    /// the paper, with rich black in large areas.
    pub print_preview: bool,
    /// Set the pages of an HTML book with fixed pages in rows, as many as
    /// the window has room for. Otherwise they stand one below another.
    pub side_by_side: bool,
    /// Add the panel view of Kindle to the comic pages of an EPUB with fixed
    /// pages: an area over each panel that shows it as large as the page. A
    /// page grows by a copy of its comic for each panel.
    pub kindle_panel_view: bool,
    /// Raster output resolution in dots per inch. Defaults to 150.
    pub dpi: f64,
    /// JPEG quality from 1 to 100. PNG and WebP have no loss and ignore it.
    pub quality: u8,
    /// Limit on output or input pixels per decoded image.
    pub max_pixels: u64,
    /// Reject a publication exceeding this total number of encoded bytes.
    pub max_bytes: usize,
}

impl Default for ExportOptions {
    fn default() -> Self {
        Self {
            metadata: Default::default(),
            #[cfg(feature = "pdf")]
            pdf: Default::default(),
            idml: Default::default(),
            word: Default::default(),
            braille: Default::default(),
            scholarly: Default::default(),
            course: Default::default(),
            embed_fonts: true,
            cover: None,
            cover_shows_first_page: false,
            page: 0,
            region: None,
            paper: Color::WHITE,
            beneath: false,
            print_preview: false,
            side_by_side: false,
            kindle_panel_view: false,
            dpi: 150.0,
            quality: 90,
            max_pixels: 64_000_000,
            max_bytes: 512 * 1024 * 1024,
        }
    }
}

impl ExportOptions {
    pub(super) fn area(&self, view: &Snapshot) -> Result<Rect> {
        let page = view.page(self.page).ok_or(Error::InvalidPosition)?;
        let region = self.region.unwrap_or(page.bounds);
        if !region.is_valid() {
            return Err(Error::Layout("invalid publication region".into()));
        }
        region.intersection(page.bounds).ok_or(Error::InvalidPosition)
    }
}

/// An additional file, named relative to the main publication.
#[derive(Debug, PartialEq, Eq)]
pub struct Companion {
    /// Name inside the publication directory.
    pub name: String,
    /// Media type.
    pub mime: &'static str,
    /// Complete file contents.
    pub bytes: Vec<u8>,
}

/// A completed publication. No paths or temporary files are required.
#[derive(Debug)]
pub struct Publication {
    /// Format of the main file.
    pub format: Format,
    /// Encoded main file, ready to write or transmit.
    pub bytes: Vec<u8>,
    /// Required external resources for multi-file targets.
    pub files: Vec<Companion>,
    /// Findings specific to the publication step. Composition diagnostics
    /// are available separately from the retained snapshot.
    pub diagnostics: Vec<Diagnostic>,
    /// What an EPUB weighs and what a store keeps for its delivery.
    pub weight: Option<Box<EpubWeight>>,
    /// What the files of an HTML page can be called.
    names: files::FileNames,
}

impl Snapshot {
    /// Publish with the default settings.
    pub fn export(&self, format: Format) -> Result<Publication> {
        self.export_with(format, &ExportOptions::default(), &CancellationToken::new(), |_| {})
    }

    /// Publish one immutable revision with a cancellation token and progress.
    /// No incomplete artifacts are returned after cancellation.
    pub fn export_with(
        &self,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
        report: impl FnMut(Progress<'_>),
    ) -> Result<Publication> {
        self.export_buffered(format, options, cancel, report, Vec::new())
    }

    /// Write a complete PDF into caller-owned storage and return publication findings.
    ///
    /// The previous contents are discarded. Errors and cancellation leave the
    /// output empty, including cancellation in the final progress callback.
    /// Successful calls can reuse the allocation across snapshots. Capacity
    /// never overrides [`ExportOptions::max_bytes`].
    #[cfg(feature = "pdf")]
    pub fn export_pdf_into(
        &self,
        output: &mut Vec<u8>,
        options: &ExportOptions,
        cancel: &CancellationToken,
        report: impl FnMut(Progress<'_>),
    ) -> Result<Vec<Diagnostic>> {
        let publication = self.export_buffered(Format::Pdf, options, cancel, report, std::mem::take(output))?;
        *output = publication.bytes;
        Ok(publication.diagnostics)
    }

    fn export_buffered(
        &self,
        format: Format,
        options: &ExportOptions,
        cancel: &CancellationToken,
        mut report: impl FnMut(Progress<'_>),
        buffer: Vec<u8>,
    ) -> Result<Publication> {
        let mut job = Job { cancel, report: &mut report, pass: 1 };
        let mut output = Publication {
            format,
            bytes: buffer,
            files: Vec::new(),
            diagnostics: Vec::new(),
            weight: None,
            names: Default::default(),
        };
        job.send(Stage::Export, 0, None)?;
        output.bytes = match format {
            Format::Html | Format::HtmlReflowable | Format::Epub | Format::EpubFixed => {
                reader::export(self, options, &mut job, &mut output)?;
                output.bytes
            }
            Format::Brf | Format::Pef | Format::Jats | Format::Bits | Format::Docx | Format::DocxSemantic => {
                let logical = self.manuscript().publish(format, options, &mut job)?;
                output.diagnostics = logical.diagnostics;
                output.files = logical.files;
                logical.bytes
            }
            Format::Idml => {
                let placed = idml::Layout::from_snapshot_with(self, options, cancel)?.publish(options, &mut job)?;
                output.diagnostics = placed.diagnostics;
                output.files = placed.files;
                placed.bytes
            }
            Format::DocxFacsimile => {
                let placed = word::placed(std::slice::from_ref(self), options, &mut job)?;
                output.diagnostics = placed.diagnostics;
                placed.bytes
            }
            Format::Pdf => {
                #[cfg(feature = "pdf")]
                {
                    pdf::publish(self, options, &mut job, &mut output.diagnostics, output.bytes)?
                }
                #[cfg(not(feature = "pdf"))]
                return Err(Error::Unsupported("enable the pdf feature to publish PDF".into()));
            }
            Format::Scorm => {
                #[cfg(feature = "course")]
                {
                    reader::course::publish(self, options, &mut job, &mut output.diagnostics)?
                }
                #[cfg(not(feature = "course"))]
                return Err(Error::Unsupported("enable the course feature to publish SCORM".into()));
            }
            Format::Svg => svg::page(self, options, &mut job)?.into_bytes(),
            Format::Png | Format::Jpeg | Format::WebP => {
                #[cfg(feature = "raster")]
                {
                    let mut renderer = Rasterizer::new(self);
                    let bitmap = renderer.render(options, job.cancel)?;
                    job.cancel.check()?;
                    bitmap.encode(format, options.quality)?
                }
                #[cfg(not(feature = "raster"))]
                return Err(Error::Unsupported("enable the raster feature to encode images".into()));
            }
        };
        output.check_size(options.max_bytes)?;
        output.diagnostics.extend(missing::findings(self, format, options, job.cancel)?);
        job.send(Stage::Complete, 1, Some(1))?;
        Ok(output)
    }
}

// Both IDML and DrawingML rotate an object around its centre. Transform
// the centre from local VDT coordinates, preserving the unrotated extent.
fn sheet_rect(mut r: Rect, transform: crate::Transform) -> (Rect, f64) {
    if transform == crate::Transform::IDENTITY {
        return (r, 0.);
    }
    let [a, b, _, _, _, _] = transform.0;
    let centre = r.center();
    let target = transform.apply(centre);
    r.x += target.x - centre.x;
    r.y += target.y - centre.y;
    (r, b.atan2(a).to_degrees())
}
