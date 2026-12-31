//! Pictures whose file the project does not have. The writers set a flat
//! area in their place, and the book goes on.
use super::{ExportOptions, Format};
use crate::{CancellationToken, Command, Diagnostic, Document, Medium, Result, Snapshot};
use std::collections::{BTreeMap, BTreeSet};

fn warning(file: &str, rest: &str) -> Diagnostic {
    Diagnostic::warning("missingImage", format!("No image for file \"{file}\"{rest}")).with("fileId", file)
}

/// Whether some declared picture has no file. Most books end here.
fn any(doc: &Document) -> bool {
    doc.resources().iter().any(|r| {
        let v = r.metadata();
        let poster = v["video"]["poster"]["fileId"].as_str();
        match r.file().or(poster) {
            Some(file) => doc.lacks(file),
            None => v["bitmap"].is_object() || v["svg"].is_object(),
        }
    })
}

/// One finding for each missing file, at the first page that shows it.
pub(super) fn findings(
    view: &Snapshot,
    format: Format,
    options: &ExportOptions,
    cancel: &CancellationToken,
) -> Result<Vec<Diagnostic>> {
    let doc = view.document();
    let mut out = vec![];
    let (medium, pages) = match format {
        // The writer has a finding of its own.
        Format::Docx | Format::DocxSemantic | Format::DocxFacsimile => return Ok(out),
        Format::Brf | Format::Pef | Format::Jats | Format::Bits => return Ok(out),
        Format::Svg | Format::Png | Format::Jpeg | Format::WebP => (Medium::Screen, options.page..options.page + 1),
        Format::Pdf | Format::Idml => (Medium::Pdf, 0..view.page_count()),
        Format::Html | Format::HtmlReflowable => (Medium::Html, 0..view.page_count()),
        // The course writer visits only selected pages or reading items.
        Format::Scorm => return Ok(out),
        Format::Epub | Format::EpubFixed => (Medium::Epub, 0..view.page_count()),
    };
    if medium == Medium::Epub
        && options.cover.is_none()
        && let Some(file) = doc.manifest()["thumbnail"].as_str().filter(|f| !f.is_empty() && doc.lacks(f))
    {
        out.push(warning(file, " — the book has no cover"));
    }
    out.extend(on_pages(view, medium, pages, cancel)?);
    // Its writer tells of the empty frames, and a film has a drawn one.
    if format == Format::Idml {
        let film = |d: &Diagnostic| {
            let id = d.details.as_ref().and_then(|v| v.get("resourceId")?.as_str());
            id.and_then(|id| doc.resource(id)).is_some_and(|r| r.metadata()["video"].is_object())
        };
        out.retain(film);
    }
    Ok(out)
}

/// Keep one finding per asset even when several selected units share it.
pub(super) struct Pictures<'a> {
    doc: &'a Document,
    absent: bool,
    lost: BTreeMap<String, Vec<super::lettering::Wanted>>,
    seen: BTreeSet<String>,
}

impl<'a> Pictures<'a> {
    pub(super) fn new(view: &'a Snapshot) -> Option<Self> {
        let doc = view.document();
        let absent = any(doc);
        let lost = super::lettering::lost(view);
        (absent || !lost.is_empty()).then(|| Self { doc, absent, lost, seen: BTreeSet::new() })
    }

    pub(super) fn check(&mut self, image: &crate::vdt::Image, page: usize, out: &mut Vec<Diagnostic>) {
        if !self.lost.is_empty()
            && let Ok(file) = image.artwork_file(self.doc)
            && let Some(faces) = self.lost.remove(file)
        {
            out.extend(super::lettering::findings(file, image, faces).map(|mut d| {
                d.page = Some(page);
                d
            }));
        }
        if self.absent && image.absent(self.doc) {
            let file = image.artwork_file(self.doc).unwrap_or(&image.id);
            if self.seen.insert(file.to_owned()) {
                let rest = format!(" (resource \"{}\") — painted as a placeholder", image.id);
                let mut found = warning(file, &rest).with("resourceId", &*image.id);
                found.page = Some(page);
                out.push(found);
            }
        }
    }
}

pub(super) fn on_pages(
    view: &Snapshot,
    medium: Medium,
    pages: impl IntoIterator<Item = usize>,
    cancel: &CancellationToken,
) -> Result<Vec<Diagnostic>> {
    let mut out = vec![];
    let Some(mut pictures) = Pictures::new(view) else { return Ok(out) };
    for page in pages {
        cancel.check()?;
        view.paint_for(medium, page, None, |op| {
            if let Command::Image(image) = op {
                pictures.check(image, page, &mut out);
            }
            Ok(())
        })?;
    }
    Ok(out)
}

impl Snapshot {
    /// The pictures of these pages whose file the project does not have,
    /// each once, as `missingImage`, and the faces that the words of their
    /// drawings ask for in vain, as `svgFontUnavailable`. An export reports
    /// them itself. This is for a program that draws the pages with the
    /// `Rasterizer` of the `raster` feature or with its own painter.
    pub fn missing_pictures(&self, pages: impl IntoIterator<Item = usize>) -> Result<Vec<Diagnostic>> {
        on_pages(self, Medium::Screen, pages, &CancellationToken::new())
    }
}
