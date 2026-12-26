use super::{Check, Level, PlacedImage, PreflightIssue, Scan};
use crate::{Diagnostic, Error, Page, Result, SourceRange, color::ColorSpace, media::ImageInfo, vdt::Image};
use serde_json::Value;

impl Scan<'_> {
    pub(super) fn image(
        &mut self,
        p: &Page,
        img: &Image,
        transform: crate::Transform,
        source: Option<SourceRange>,
    ) -> Result<()> {
        let id = &*img.id;
        let spec = self.view.document().resource(id).map(|r| r.metadata()).unwrap_or(&Value::Null);
        let Some(file) = img.file.as_deref() else { return Ok(()) };
        if img.svg.is_some() || spec["kind"] == "svg" || file.to_ascii_lowercase().ends_with(".svg") {
            if self.options.svg_inks.is_some() && !self.svg.iter().any(|(f, _)| f == file) {
                self.svg.push((file.to_owned(), id.to_owned()))
            }
            return Ok(());
        }
        let page = p.index + self.options.page_offset;
        // Media metadata describes the unturned pixel axes. A quarter
        // turn exchanges the page extents, never the source resolution.
        let r = transform.bounds(img.bounds);
        let [a, b, c, d, _, _] = transform.0;
        let width = img.bounds.width * a.hypot(b);
        let height = img.bounds.height * c.hypot(d);
        let issue = |check, level| PreflightIssue::new(check, level, page).at(Some(r), source).media(file, id);
        if !self.images.contains_key(file) {
            let mut found = self.options.image.and_then(|get| get(file));
            if found.is_none() && self.options.read_files {
                match self.view.document().file(file) {
                    Ok(bytes) => found = ImageInfo::read(&bytes),
                    Err(Error::Resource(_)) => (),
                    Err(e) => return Err(e),
                }
                if found.is_none() {
                    let mut d =
                        Diagnostic::warning("unverified-image", format!("Unable to inspect image header for {file}"));
                    d.page = Some(page);
                    d.source = source;
                    self.report.diagnostics.push(d)
                }
            }
            self.images.insert(file.to_owned(), found.unwrap_or_default());
        }
        let info = &self.images[file];
        let declared = img.intrinsic.filter(|&(w, h)| w > 0 && h > 0);
        let actual = info.pixels.filter(|&(w, h)| w > 0 && h > 0);
        let l = self.limits;
        let issues = &mut self.report.issues;
        if l.enabled
            && let (Some(d), Some(a)) = (declared, actual)
            && (a.0.abs_diff(d.0) > 1 || a.1.abs_diff(d.1) > 1)
            && self.mismatch.insert(file.to_owned())
        {
            let over = d.0.saturating_sub(a.0) > 1 || d.1.saturating_sub(a.1) > 1;
            issues.push(issue(
                Check::DeclaredPixelsMismatch { declared: d, actual: a },
                if over { Level::Warning } else { Level::Info },
            ))
        }
        if let Some((w, h)) = actual.or(declared)
            && width > 0.
            && height > 0.
        {
            let x = w as f64 * img.crop.map_or(1., |r| r.width) / (width / l.dpi);
            let y = h as f64 * img.crop.map_or(1., |r| r.height) / (height / l.dpi);
            let ppi = x.min(y);
            self.report.images.push(PlacedImage {
                file: file.to_owned(),
                resource: id.to_owned(),
                page,
                bounds: r,
                ppi,
            });
            if l.enabled && ppi < l.min_ppi - 0.5 {
                issues.push(issue(
                    Check::LowImageResolution { ppi: ppi.round(), minimum: l.min_ppi },
                    if ppi < l.critical - 0.5 { Level::Critical } else { Level::Warning },
                ))
            }
        }
        if !l.enabled {
            return Ok(());
        }
        let x1a = self.print.standard == "pdfx1a";
        if self.cmyk && info.space == Some(ColorSpace::Rgb) {
            let converted = x1a || self.print.convert_images;
            issues.push(issue(Check::RgbImage { converted }, if converted { Level::Info } else { Level::Warning }))
        }
        if x1a
            && info.space == Some(ColorSpace::Cmyk)
            && let Some(tr) = self.options.transform
            && let Some(profile) = &info.profile
            && profile.info().fingerprint != tr.profile().info().fingerprint
        {
            let global = &self.view.styles.settings["print"]["imageColor"];
            let field = |k: &str| spec["printColor"].get(k).unwrap_or(&global[k]);
            let bmp = &spec["bitmap"];
            let extension = file.rsplit('.').next().unwrap_or_default();
            if field("cmykProfile") == "convert"
                && field("embeddedProfile") == "use"
                && bmp["printFileId"].is_null()
                && spec["printFile"].is_null()
                && bmp["format"].as_str().unwrap_or(extension).to_lowercase().starts_with("jp")
                && self.foreign.insert(file.to_owned())
            {
                issues.push(issue(Check::CmykImageForeign(profile.info().description.clone()), Level::Warning))
            }
        }
        Ok(())
    }
}
