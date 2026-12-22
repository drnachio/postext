//! Package pictures as embedded bytes or explicitly requested companions.
//! Paths originate here and never grow directory components from a file ID.
use super::{
    Writer,
    input::Picture,
    markup::{Attr, N, attr, numbers},
};
use crate::{
    Error, Rect, Result,
    media::{ImageInfo, svg_size},
    publication::{
        Companion,
        media::{Asset, identify},
    },
};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{fmt::Write, sync::Arc};

pub(super) struct Media {
    path: String,
    data: Arc<[u8]>,
    mime: &'static str,
}
impl Media {
    pub fn file(&self) -> Companion {
        Companion { name: self.path.clone(), bytes: self.data.to_vec(), mime: self.mime }
    }
}
fn kind(bytes: &[u8]) -> (&'static str, &'static str) {
    match identify(bytes) {
        Some("image/jpeg") => ("jpg", "image/jpeg"),
        Some("image/png") => ("png", "image/png"),
        Some("image/gif") => ("gif", "image/gif"),
        Some("image/webp") => ("webp", "image/webp"),
        Some("image/svg+xml") => ("svg", "image/svg+xml"),
        _ if bytes.starts_with(b"%PDF") => ("pdf", "application/pdf"),
        _ if bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*") => ("tif", "image/tiff"),
        _ if bytes.starts_with(b"8BPS") => ("psd", "image/vnd.adobe.photoshop"),
        _ if bytes.starts_with(b"%!PS") || bytes.starts_with(&[0xc5, 0xd0, 0xd3, 0xc6]) => {
            ("eps", "application/postscript")
        }
        _ if bytes.starts_with(b"BM") => ("bmp", "image/bmp"),
        _ => ("", "application/octet-stream"),
    }
}
fn basename(file: &str, number: usize, ext: &str) -> String {
    let mut name = String::new();
    if !file.starts_with("data:") {
        let mut replace = false;
        for c in file.rsplit(['/', '\\']).next().unwrap_or_default().chars().take(185) {
            if c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-') {
                name.push(c);
                replace = false
            } else if !replace {
                name.push('_');
                replace = true
            }
        }
    }
    if name.trim_matches('.').is_empty() {
        name = format!("picture-{number}")
    }
    let own = name.rsplit_once('.').map_or(String::new(), |(_, s)| s.to_ascii_lowercase());
    if !ext.is_empty()
        && ext != own
        && !matches!((ext, own.as_str()), ("jpg", "jpeg" | "jpe") | ("tif", "tiff") | ("eps", "ps"))
    {
        name.push('.');
        name.push_str(ext)
    }
    name
}
fn pdf_bounds(bytes: &[u8]) -> Option<(f64, f64)> {
    let source = String::from_utf8_lossy(&bytes[..bytes.len().min(200_000)]);
    let coordinates = source.split_once("/MediaBox")?.1.trim_start().strip_prefix('[')?.split_once(']')?.0;
    let mut values = coordinates.split_ascii_whitespace().map(|n| n.parse::<f64>().ok());
    let (x, y) = (values.next()??, values.next()??);
    let (w, h) = (values.next()?? - x, values.next()?? - y);
    (w.is_finite() && h.is_finite() && w > 0. && h > 0.).then_some((w, h))
}
impl Writer<'_> {
    pub(super) fn image(&mut self, out: &mut String, p: &Picture, index: usize) -> Result<()> {
        let available = |id: &&String| self.resources.contains_key(*id);
        let svg = p.image_kind == "svg";
        let pdf = p.pdf_file_id.as_ref().filter(|_| svg).filter(available);
        let original = p.original.as_ref().filter(|_| !svg && self.options.originals).filter(available);
        let file = pdf.or(original).unwrap_or(&p.file_id);
        let (matrix, path) = self.space.geometry(p.rect, p.rotate);
        let frame = self.ids.next();
        if let Some(url) = p.poster.as_deref().and_then(|poster| poster.link.as_ref()) {
            use super::sections::{Source, Target};
            self.links.push((Source::Frame { id: self.ids.next(), frame: frame.clone() }, Target::Url(url.clone())));
        }
        let start = out.len();
        write!(
            out,
            r#"<Rectangle Self="{}" ContentType="GraphicType" ItemLayer="ulayer" ItemTransform="{matrix}" AppliedObjectStyle="ObjectStyle/$ID/[None]" FillColor="Swatch/None" StrokeColor="Swatch/None" StrokeWeight="0""#,
            frame
        )?;
        if !p.alt.is_empty() {
            attr(out, "Name", Attr(&p.alt))
        } else if !file.starts_with("data:") {
            attr(out, "Name", Attr(file))
        }
        out.push('>');
        out.push_str(&path);
        // Keep Name for the Layers panel. Custom text is read from the
        // frame, including when a legacy display has lost its image bytes.
        let alt = p.alt.trim_matches(|c: char| c == '\u{feff}' || c.is_whitespace() && c != '\u{85}');
        if !p.alt_is_label && !matches!(alt, "" | "$ID/") {
            out.push_str(r#"<ObjectExportOption AltTextSourceType="SourceCustom""#);
            attr(out, "CustomAltText", Attr(&p.alt));
            out.push_str("/>");
        }
        let page = index.saturating_add(1);
        let short = file.chars().take(80).collect::<String>();
        let Some(data) = self.resources.get(file).cloned() else {
            self.warn(
                "image.missing",
                format!("Page {page}: no bytes for picture {short}; an empty graphics frame stands in its place"),
            );
            out.push_str("</Rectangle>");
            return Ok(());
        };
        let (width, height) = (p.rect.width * self.k, p.rect.height * self.k);
        let crop = p.crop.unwrap_or(Rect::new(0., 0., 1., 1.));
        if crop.width <= 0. || crop.height <= 0. {
            return Err(Error::Export("empty IDML picture crop".into()));
        }
        let (ext, mime) = kind(&data);
        if !self.media.contains_key(file) {
            if mime == "image/svg+xml" {
                Asset { mime, bytes: data.clone() }.check_standalone()?
            }
            let base = basename(file, self.media.len() + 1, ext);
            let mut path = format!("Links/{base}");
            let mut i = 2;
            while self.media.values().any(|m| m.path.eq_ignore_ascii_case(&path)) {
                path = format!("Links/{i}-{base}");
                i += 1;
            }
            self.media.insert(file.clone(), Media { path, mime, data: data.clone() });
        }
        let link = self.ids.next();
        let image = self.ids.next();
        if !self.styles.ready {
            out.truncate(start);
            return Ok(());
        }
        let (pw, ph) = if pdf.is_some() {
            pdf_bounds(&data).unwrap_or((width, height))
        } else if svg {
            self.warn(
                "image.svg",
                format!("Page {page}: {short} is an SVG; InDesign 2020 and later place SVG, older versions do not"),
            );
            svg_size(&data).map_or((width, height), |(w, h)| (w * 72. / 96., h * 72. / 96.))
        } else if let Some((w, h)) = ImageInfo::read(&data).and_then(|i| i.pixels) {
            let (dx, dy) = ImageInfo::resolution(&data).unwrap_or((72., 72.));
            (f64::from(w) * 72. / dx, f64::from(h) * 72. / dy)
        } else {
            self.warn("image.unsized",format!("Page {page}: the size of picture {short} could not be read from its file; InDesign may place it at another scale than its frame's"));
            (width / crop.width, height / crop.height)
        };
        if pw <= 0. || ph <= 0. {
            return Err(Error::Export("empty IDML picture".into()));
        }
        let (sx, sy) = (width / (crop.width * pw), height / (crop.height * ph));
        let sign = if p.flip_h { -1. } else { 1. };
        let transform =
            numbers([sign * sx, 0., 0., sy, sign * (-width / 2. - crop.x * pw * sx), -height / 2. - crop.y * ph * sy]);
        let tag = if pdf.is_some() { "PDF" } else { "Image" };
        write!(out, r#"<{tag} Self="{image}" ItemTransform="{transform}"><Properties>"#)?;
        let state = if self.options.link_images {
            "Normal"
        } else {
            if data.len() > self.limit {
                return Err(Error::Limit("IDML image bytes"));
            }
            out.push_str("<Contents><![CDATA[");
            STANDARD.encode_string(&data, out);
            out.push_str("]]></Contents>");
            "Embedded"
        };
        write!(out, r#"<GraphicBounds Left="0" Top="0" Right="{}" Bottom="{}"/></Properties>"#, N(pw), N(ph))?;
        if pdf.is_some() {
            out.push_str(
                r#"<PDFAttribute PageNumber="1" PDFCrop="CropContentVisibleLayers" TransparentBackground="true"/>"#,
            )
        }
        write!(
            out,
            r#"<Link Self="{link}" LinkResourceURI="file:{}" StoredState="{state}" LinkClassID="35906" LinkClientID="257" LinkResourceModified="false" ShowInUI="true" CanEmbed="true" CanUnembed="true" CanPackage="true" ImportPolicy="NoAutoImport" ExportPolicy="NoAutoExport"/></{tag}></Rectangle>"#,
            Attr(&self.media[file].path)
        )?;
        if let Some((video, mapping)) = p.poster.as_deref().and_then(|poster| poster.controls.as_ref()) {
            self.controls(out, video, *mapping)?;
        }
        Ok(())
    }
}
