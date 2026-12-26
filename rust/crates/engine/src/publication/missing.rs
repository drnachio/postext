//! Pictures whose file the project does not have. The writers set a flat
//! area in their place, and the book goes on.
use super::{ExportOptions, Format};
use crate::{CancellationToken, Command, Diagnostic, Document, Medium, Result, Snapshot};
use std::collections::BTreeSet;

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
        Format::Scorm => (Medium::Scorm, 0..view.page_count()),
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

fn on_pages(
    view: &Snapshot,
    medium: Medium,
    pages: impl IntoIterator<Item = usize>,
    cancel: &CancellationToken,
) -> Result<Vec<Diagnostic>> {
    let doc = view.document();
    let mut out = vec![];
    let mut lost = super::lettering::lost(view);
    let absent = any(doc);
    if !absent && lost.is_empty() {
        return Ok(out);
    }
    let mut seen = BTreeSet::new();
    for page in pages {
        cancel.check()?;
        view.paint_for(medium, page, None, |op| {
            let Command::Image(image) = op else { return Ok(()) };
            if !lost.is_empty()
                && let Ok(file) = image.artwork_file(doc)
                && let Some(faces) = lost.remove(file)
            {
                out.extend(super::lettering::findings(file, image, faces).map(|mut d| {
                    d.page = Some(page);
                    d
                }));
            }
            if absent && image.absent(doc) {
                let file = image.artwork_file(doc).unwrap_or(&image.id);
                if seen.insert(file.to_owned()) {
                    let rest = format!(" (resource \"{}\") — painted as a placeholder", image.id);
                    let mut found = warning(file, &rest).with("resourceId", &*image.id);
                    found.page = Some(page);
                    out.push(found);
                }
            }
            Ok(())
        })?;
    }
    Ok(out)
}

impl Snapshot {
    /// The pictures of these pages whose file the project does not have,
    /// each once, as `missingImage`, and the faces that the words of their
    /// drawings ask for in vain, as `svgFontUnavailable`. An export reports them itself. This is
    /// for a program that draws the pages with a [`Rasterizer`](crate::publication::Rasterizer)
    /// or its own painter.
    pub fn missing_pictures(&self, pages: impl IntoIterator<Item = usize>) -> Result<Vec<Diagnostic>> {
        on_pages(self, Medium::Screen, pages, &CancellationToken::new())
    }
}
