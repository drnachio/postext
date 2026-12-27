use super::xml::Number as N;
use crate::{Color, Document, Error, Result, vdt::Image};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Asset {
    pub bytes: Arc<[u8]>,
    pub mime: &'static str,
    /// The one ink of a drawing, when its figures print in one.
    #[cfg_attr(not(all(feature = "pdf", feature = "raster")), allow(dead_code))]
    pub ink: Option<Color>,
    /// A bitmap that shows this color wherever it is not transparent.
    #[cfg_attr(not(feature = "pdf"), allow(dead_code))]
    pub stencil: Option<Color>,
    /// The file of the project it comes from.
    pub file: Option<Arc<str>>,
}
impl Image {
    /// Names what is painted for a cache: the file, and its one color.
    #[cfg(feature = "raster")]
    pub(crate) fn paint_key(&self) -> Arc<str> {
        let key = self.file.as_ref().unwrap_or(&self.id);
        self.tint.map_or_else(|| key.clone(), |c| format!("{key} {}", c.css_hex()).into())
    }

    /// Image identity for publication. Keep the compact file alias of a
    /// movie out of decoders, even if a poster has been omitted.
    pub(crate) fn artwork_file<'a>(&'a self, doc: &'a Document) -> Result<&'a str> {
        let resource = doc.resource(&self.id);
        let movie = resource.filter(|r| r.video_declaration().is_some());
        let file = self
            .file
            .as_deref()
            .or_else(|| if self.video.is_some() || movie.is_some() { None } else { resource.and_then(|r| r.file()) })
            .ok_or_else(|| Error::Resource(self.id.to_string()))?;
        if let Some(r) = movie {
            let spec = r.metadata();
            if spec["file"].as_str() == Some(file) || spec["video"]["fileId"].as_str() == Some(file) {
                return Err(Error::Unsupported(format!("video {} uses the playback file as a poster", self.id)));
            }
        }
        Ok(file)
    }

    /// Whether the project does not have its file. A film without a poster
    /// asks for none.
    pub(crate) fn absent(&self, doc: &Document) -> bool {
        self.svg.is_none()
            && (self.video.is_none() || self.file.is_some())
            && match self.artwork_file(doc) {
                Ok(file) => doc.lacks(file),
                Err(e) => matches!(e, Error::Resource(_)),
            }
    }

    pub(crate) fn video_link(&self) -> Option<&str> {
        self.video.as_ref()?.poster_link().filter(|s| !self.decorative && super::book::external(s))
    }
}
impl Asset {
    pub fn new(mime: &'static str, bytes: Arc<[u8]>) -> Self {
        Self { bytes, mime, ink: None, stencil: None, file: None }
    }
    pub fn artwork(doc: &Document, image: &Image, ink: Option<Color>, limit: usize) -> Result<Self> {
        if let Some(video) = &image.video {
            let svg = super::svg::still(doc, image, video, limit)?;
            Ok(Self::new("image/svg+xml", svg.into_bytes().into()))
        } else {
            Self::read(doc, image, ink)
        }
    }
    pub fn poster(doc: &Document, image: &Image) -> Result<Self> {
        let poster = Self::read(doc, image, None)?;
        if poster.mime == "image/svg+xml" {
            return Err(Error::Unsupported("expected a video poster bitmap".into()));
        }
        Ok(poster)
    }
    /// The file of a picture. An SVG is set in tints of `ink`, unless the
    /// engine drew it: then it has its colors already. A missing file leaves
    /// a flat area, which [super::missing] reports.
    pub fn read(doc: &Document, image: &Image, ink: Option<Color>) -> Result<Self> {
        if image.absent(doc) {
            return Ok(Self::blank(image));
        }
        match image.tint {
            Some(tint) => super::tint::asset(Self::original(doc, image, None)?, tint, image.bounds),
            None => Self::original(doc, image, ink),
        }
    }
    fn original(doc: &Document, image: &Image, ink: Option<Color>) -> Result<Self> {
        if let Some(svg) = image.svg.as_deref() {
            return Ok(Self { ink: ink.filter(|_| image.diagram.is_some()), ..Self::svg(svg) });
        }
        let file = image.artwork_file(doc)?;
        let bytes = doc.file(file)?;
        let mime = identify(&bytes).ok_or_else(|| Error::Unsupported(format!("image type for {file}")))?;
        let ink = ink.filter(|_| mime == "image/svg+xml");
        if let Some(ink) = ink
            && let Ok(svg) = std::str::from_utf8(&bytes)
        {
            let bytes = super::single::recolor(svg, ink).as_bytes().into();
            return Ok(Self { ink: Some(ink), ..Self::new(mime, bytes) });
        }
        Ok(Self { file: Some(file.into()), ..Self::new(mime, bytes) })
    }
    /// Dark for a film, so that its controls stand out.
    pub fn blank(image: &Image) -> Self {
        let (w, h) = (N(image.bounds.width.max(1.)), N(image.bounds.height.max(1.)));
        let fill = if image.video.is_some() { crate::vdt::Video::FALLBACK.css_hex() } else { "#eeeeee".into() };
        Self::svg(&format!(
            r#"<svg xmlns="http://www.w3.org/2000/svg" width="{w}" height="{h}" viewBox="0 0 {w} {h}"><path fill="{fill}" d="M0 0h{w}v{h}H0z"/></svg>"#
        ))
    }
    pub fn svg(svg: &str) -> Self {
        Self::new("image/svg+xml", svg.as_bytes().into())
    }
    pub fn append_url(&self, target: &mut String) {
        target.push_str("data:");
        target.push_str(self.mime);
        target.push_str(";base64,");
        STANDARD.encode_string(&self.bytes, target);
    }
}
pub(super) fn identify(bytes: &[u8]) -> Option<&'static str> {
    if bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Some("image/png");
    }
    if bytes.starts_with(b"\xff\xd8\xff") {
        return Some("image/jpeg");
    }
    if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
        return Some("image/gif");
    }
    if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
        return Some("image/webp");
    }
    let mut s = std::str::from_utf8(bytes).ok()?.trim_start_matches('\u{feff}').trim_start();
    loop {
        if s.starts_with("<?") {
            s = s.split_once("?>")?.1.trim_start();
        } else if s.starts_with("<!--") {
            s = s.split_once("-->")?.1.trim_start();
        } else if s.starts_with("<!DOCTYPE svg") {
            s = s.split_once('>')?.1.trim_start();
        } else {
            break;
        }
    }
    s.strip_prefix("<svg")?
        .starts_with(|c: char| c.is_ascii_whitespace() || c == '>' || c == '/')
        .then_some("image/svg+xml")
}

// An SVG used as the source of an HTML <img> is in an image context. A
// file in an archive can also be opened as its own document. Permit only
// local paint servers, local reuse and ordinary embedded bitmap images.
impl Asset {
    pub fn check_standalone(&self) -> Result<()> {
        if self.mime != "image/svg+xml" {
            return Ok(());
        }
        let text = std::str::from_utf8(&self.bytes).map_err(|_| Error::Export("SVG encoding".into()))?;
        let options = roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 1_000_000, ..Default::default() };
        let doc = roxmltree::Document::parse_with_options(text, options)
            .map_err(|e| Error::Export(format!("invalid SVG: {e}")))?;
        if doc.root_element().tag_name().name() != "svg" {
            return Err(Error::Export("invalid SVG root".into()));
        }
        let unsupported = || Error::Unsupported("active or externally linked SVG".into());
        for node in doc.descendants() {
            if node.is_pi() {
                return Err(unsupported());
            }
            if !node.is_element() {
                continue;
            }
            let tag = node.tag_name().name().to_ascii_lowercase();
            if tag.starts_with("animate")
                || matches!(
                    tag.as_str(),
                    "script"
                        | "foreignobject"
                        | "set"
                        | "discard"
                        | "iframe"
                        | "object"
                        | "embed"
                        | "link"
                        | "audio"
                        | "video"
                        | "handler"
                        | "listener"
                )
            {
                return Err(unsupported());
            }
            if tag == "style" {
                let content = node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>();
                if !local_css(&content) {
                    return Err(unsupported());
                }
            }
            for attr in node.attributes() {
                let name = attr.name().to_ascii_lowercase();
                let value = attr.value().trim();
                if name.starts_with("on") || matches!(name.as_str(), "src" | "base") {
                    return Err(unsupported());
                }
                if name == "href"
                    && !value.starts_with('#')
                    && !(tag == "image"
                        && ["png", "jpeg", "webp", "gif"]
                            .iter()
                            .any(|kind| value.starts_with(&format!("data:image/{kind};base64,"))))
                {
                    return Err(unsupported());
                }
                if matches!(
                    name.as_str(),
                    "style"
                        | "fill"
                        | "stroke"
                        | "filter"
                        | "cursor"
                        | "mask"
                        | "clip-path"
                        | "marker"
                        | "marker-start"
                        | "marker-mid"
                        | "marker-end"
                ) && !local_css(value)
                {
                    return Err(unsupported());
                }
            }
        }
        Ok(())
    }
}
/// Whether a style sheet needs nothing from outside. The only rule with an
/// at sign that it can have is a face whose file it holds.
fn local_css(s: &str) -> bool {
    let lower = s.to_ascii_lowercase();
    if s.contains('\\') || s.contains("/*") || lower.replace("@font-face", "").contains('@') {
        return false;
    }
    let mut css = lower.as_str();
    while let Some((_, tail)) = css.split_once("url(") {
        let Some((target, rest)) = tail.split_once(')') else {
            return false;
        };
        let target = target.trim().trim_matches(['\'', '"']);
        let face =
            ["data:font/", "data:application/font", "data:application/x-font", "data:application/vnd.ms-opentype"];
        if !target.starts_with('#') && !face.iter().any(|kind| target.starts_with(kind)) {
            return false;
        }
        css = rest
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn standalone_pictures_are_local_and_static() {
        for body in [
            "<rect onload='start()'/>",
            "<script/>",
            "<foreignObject/>",
            "<set attributeName='href'/>",
            "<use href='foreign.svg#x'/>",
            "<image href='file:///not-an-asset'/>",
            "<path fill='url(http://example.com)'/>",
            "<style>g{stroke:url(&#104;ttps://example.com)}</style>",
            "<style>@import 'other';</style>",
            "<style>@font-face{src:url(face.woff2)}</style>",
            "<style>@font-face{src:url(data:text/html;base64,AA)}</style>",
        ] {
            assert!(Asset::svg(&format!("<svg>{body}</svg>")).check_standalone().is_err(), "{body}");
        }
        Asset::svg("<svg><style>g{fill:url('#a')}</style><g id='a'/><use href='#a'/></svg>")
            .check_standalone()
            .unwrap();
        Asset::svg("<svg><style>@font-face{font-family:A;src:url(data:font/woff2;base64,AA/+)}</style></svg>")
            .check_standalone()
            .unwrap();
    }
}
