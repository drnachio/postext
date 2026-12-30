//! In-process PDF publication. The document controls PDF/A, PDF/UA, print
//! and archive settings. Pass overrides through [crate::ExportOptions::pdf].
//! Painting and semantic order are independent. Publication neither runs
//! validators nor has access to a clock, font directories or a network.
mod attachments;
#[cfg(feature = "raster")]
mod carried;
mod die;
mod file;
pub(super) mod fonts;
mod forms;
mod images;
mod inks;
mod metadata;
mod navigation;
mod page;
mod path;
#[cfg(feature = "raster")]
mod pictures;
#[cfg(feature = "raster")]
mod placed;
mod settings;
mod shading;
mod tags;
#[cfg(feature = "raster")]
mod vector;

use super::{ExportOptions, book::Book};
use crate::{CancellationToken, Diagnostic, Error, Result, Snapshot, Stage, runtime::Job};
use file::{File, Ref, refs, string};
use fonts::Fonts;
use inks::Inks;
use settings::Target;
pub use settings::supports_target;
use std::sync::Arc;
use tags::Tags;

/// Colour space of a PDF produced without a mandatory press standard.
/// PDF/X always uses the press profile selected by the book or caller.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorSpace {
    /// Screen RGB.
    #[default]
    Rgb,
    /// Single-channel Rec. 601 luma.
    Grayscale,
    /// ICC-managed process colour.
    Cmyk,
}
impl ColorSpace {
    fn device(self) -> &'static str {
        match self {
            Self::Rgb => "DeviceRGB",
            Self::Grayscale => "DeviceGray",
            Self::Cmyk => "DeviceCMYK",
        }
    }
}

/// PDF settings for one publication. Unset fields inherit the project.
/// The publication's modification time is also used for the PDF dates.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Override pdfGeneration.conformance. An empty list clears requests.
    /// Accepted names include pdfa-2u, pdfa-4f, pdfua-1 and pdfua-2.
    pub conformance: Option<Vec<String>>,
    /// Override the colour space requested by pdfGeneration.
    pub color_space: Option<ColorSpace>,
    /// Generate a hierarchical bookmark tree. Defaults to the project, then true.
    pub outlines: Option<bool>,
    /// Overlay a negative proof inside the bleed. Ignored for PDF 1.4.
    pub page_negative: bool,
    /// Request a structure tree even for a target without mandatory tags.
    pub accessible: Option<bool>,
    /// Emit standard PDF viewer field actions. Set to false for an
    /// interactive document with no viewer scripts. PDF/A omits them.
    pub viewer_actions: Option<bool>,
    /// CMYK ICC output profile supplied entirely in memory. Used only when
    /// CMYK output is active. Otherwise the project profile is used.
    pub output_profile: Option<Arc<[u8]>>,
}

impl Options {
    /// The PDF/A and PDF/UA targets this export will declare, after
    /// resolving conflicts with the PDF version and print standard.
    /// Returns the same identifiers accepted by [supports_target].
    pub fn resolved_conformance(&self, view: &Snapshot) -> Result<Vec<String>> {
        let target = Target::resolve(view.document().config(), self, view.styles().print(), &mut Vec::new())?;
        let mut ids = Vec::new();
        if target.part > 0 {
            let mut id = format!("pdfa-{}", target.part);
            if let Some(level) = target.level {
                id.push(level.to_ascii_lowercase());
            }
            ids.push(id);
        }
        if target.ua > 0 {
            ids.push(format!("pdfua-{}", target.ua));
        }
        Ok(ids)
    }
}

struct Output<'a> {
    book: Book<'a>,
    options: &'a ExportOptions,
    cancel: &'a CancellationToken,
    file: File,
    pages: Vec<Ref>,
    scale: f64,
    target: Target,
    fonts: Fonts<'a>,
    tags: Tags,
    inks: Inks<'a>,
    dies: die::Dies,
    images: images::Images,
    shadings: shading::Shadings,
    forms: forms::Forms,
    log: Vec<Diagnostic>,
    /// The link painted last: its text and its runs so far.
    link: (*const crate::markup::Span, std::ops::Range<usize>),
}
pub(super) fn publish(
    view: &Snapshot,
    options: &ExportOptions,
    job: &mut Job<'_>,
    log: &mut Vec<Diagnostic>,
    buffer: Vec<u8>,
) -> Result<Vec<u8>> {
    if !options.embed_fonts {
        return Err(Error::Configuration("PDF requires embedded fonts".into()));
    }
    if view.page_count() == 0 {
        return Err(Error::Export("cannot publish an empty PDF".into()));
    }
    let book = Book::new(view, options, job.cancel)?;
    let target = Target::resolve(view.document().config(), &options.pdf, view.styles().print(), log)?;
    let mut file = File::new(target.version(), options.max_bytes, buffer)?.with_workers(crate::parallel::workers());
    let root = file.reserve();
    let tree = file.reserve();
    let resources = file.reserve();
    let pages = (0..view.page_count()).map(|_| file.reserve()).collect::<Vec<_>>();
    let tags = Tags::new(&mut file, &book, target, log, job.cancel)?;
    let dies = die::Dies::new(&mut file, view, target)?;
    let inks = Inks::new(&mut file, view, &options.pdf, target, options.paper, &dies.spaces)?;
    let mut out = Output {
        book,
        link: (std::ptr::null(), 0..0),
        options,
        cancel: job.cancel,
        scale: 72. / view.styles().page.dpi,
        target,
        file,
        pages,
        fonts: Fonts::default(),
        tags,
        inks,
        dies,
        images: images::Images::default(),
        shadings: shading::Shadings::default(),
        forms: forms::Forms::new(view, &options.pdf, target),
        log: vec![],
    };
    for i in 0..view.page_count() {
        job.cancel.check()?;
        out.page(i, tree, resources)?;
        job.send(Stage::Export, i + 1, Some(view.page_count()))?;
    }
    let navigation = out.navigation()?;
    let Output {
        mut file, book, pages, fonts, mut inks, dies, tags, images, shadings, forms, log: mut warnings, ..
    } = out;
    log.append(&mut warnings);
    if target.whole_text() {
        for face in fonts.missing() {
            let message = format!("{face}, and the standard asked for allows no missing glyph");
            if target.strict {
                return Err(Error::Export(format!("PDF conformance: {message}")));
            }
            log.push(Diagnostic::warning("pdfConformanceConflict", message));
        }
    }
    let font = fonts.write(&mut file, target.part == 1, job.cancel)?;
    inks.finish(&mut file, &shadings, dies.any(), log)?;
    let pictures = images.write(&mut file)?;
    file.write(
        resources,
        &format!(
            "<< /Font {font} /ColorSpace {} /ExtGState {} /XObject {pictures}{}{} >>",
            inks.spaces,
            inks.states,
            dies.properties,
            shadings.resources()?
        ),
    )?;
    let tags = tags.write(&mut file, target, job.cancel)?;
    let (meta, info) = metadata::write(&mut file, &book, target, &options.metadata)?;
    let attachments = attachments::collect(&mut file, &book, target, tags.files, log, job.cancel)?;
    let mut catalog = format!(
        "<< /Type /Catalog /Pages {tree} /Lang {} /ViewerPreferences << /DisplayDocTitle true >>{}{meta}{}{navigation}{attachments}{}",
        string(&metadata::language(&book.meta.language)),
        tags.catalog,
        inks.intents,
        dies.layers()
    );
    catalog += &forms.write(&mut file, font, log)?;
    catalog.push_str(" >>");
    file.write(tree, &format!("<< /Type /Pages /Kids {} /Count {} >>", refs(&pages), pages.len()))?;
    file.write(root, &catalog)?;
    job.cancel.check()?;
    file.finish(root, info)
}
