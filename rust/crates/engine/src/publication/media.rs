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
        self.check(true, 0)
    }
    /// The same for a picture inside a page: it can move and have links, but
    /// it asks for nothing outside of the book.
    pub fn check_local(&self) -> Result<()> {
        self.check(false, 0)
    }
    fn check(&self, still: bool, depth: usize) -> Result<()> {
        if self.mime != "image/svg+xml" {
            return Ok(());
        }
        let text = std::str::from_utf8(&self.bytes).map_err(|_| Error::Export("SVG encoding".into()))?;
        let options = roxmltree::ParsingOptions { allow_dtd: !still, nodes_limit: 1_000_000, ..Default::default() };
        let doc = roxmltree::Document::parse_with_options(text, options)
            .map_err(|e| Error::Export(format!("invalid SVG: {e}")))?;
        if doc.root_element().tag_name().name() != "svg" {
            return Err(Error::Export("invalid SVG root".into()));
        }
        let unsupported = || {
            let name = self.file.as_ref().map_or_else(String::new, |file| format!(": {file}"));
            Error::Unsupported(format!("active or externally linked SVG{name}"))
        };
        for node in doc.descendants() {
            // A drawing program leaves its own notes, which nothing reads.
            if node.pi().is_some_and(|pi| still || pi.target == "xml-stylesheet") {
                return Err(unsupported());
            }
            if !node.is_element() {
                continue;
            }
            let tag = node.tag_name().name().to_ascii_lowercase();
            let moves = tag.starts_with("animate") || matches!(tag.as_str(), "set" | "discard");
            if moves && (still || node.attribute("attributeName").is_some_and(|name| name.trim().ends_with("href")))
                || still && tag == "foreignobject"
                || matches!(
                    tag.as_str(),
                    "script" | "iframe" | "object" | "embed" | "link" | "audio" | "video" | "handler" | "listener"
                )
            {
                return Err(unsupported());
            }
            if tag == "style" {
                let content = node.children().filter(|n| n.is_text()).filter_map(|n| n.text()).collect::<String>();
                if !local_css(&content, still) {
                    return Err(unsupported());
                }
            }
            for attr in node.attributes() {
                let name = attr.name().to_ascii_lowercase();
                let value = attr.value().trim();
                if name.starts_with("on") || matches!(name.as_str(), "src" | "srcset" | "poster" | "base") {
                    return Err(unsupported());
                }
                if name == "href"
                    && tag == "image"
                    && let Some(data) = value.strip_prefix("data:image/svg+xml;base64,")
                {
                    let bytes = STANDARD.decode(data).map_err(|e| Error::Export(format!("invalid SVG: {e}")))?;
                    if depth >= 8 {
                        return Err(Error::Limit("SVG nesting"));
                    }
                    let inner = Self { file: self.file.clone(), ..Self::new("image/svg+xml", bytes.into()) };
                    inner.check(still, depth + 1)?;
                    continue;
                }
                if name == "href"
                    && !value.starts_with('#')
                    // A link of the reader's, which nothing loads.
                    && (still || tag != "a")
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
                        | "from"
                        | "to"
                        | "by"
                        | "values"
                ) && !local_css(value, still)
                {
                    return Err(unsupported());
                }
            }
        }
        Ok(())
    }
}
/// Whether a style sheet needs nothing from outside. The only rule with an
/// at sign that a still picture can have is a face whose file it holds.
fn local_css(s: &str, still: bool) -> bool {
    let lower = s.to_ascii_lowercase();
    let active = s.contains("/*") || lower.replace("@font-face", "").contains('@');
    if s.contains('\\') || ["@import", "image-set("].iter().any(|s| lower.contains(s)) || still && active {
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
        let held = !still && target.starts_with("data:image/") && !target.starts_with("data:image/svg");
        if !target.starts_with('#') && !held && !face.iter().any(|kind| target.starts_with(kind)) {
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
        // One picture inside another, as a comic cuts its art.
        for (body, fine) in [("<path/>", true), ("<image href='https://example.com/a.png'/>", false)] {
            let mut whole = String::from("<svg><image href=\"");
            Asset::svg(&format!("<svg>{body}</svg>")).append_url(&mut whole);
            let whole = Asset::svg(&(whole + "\"/></svg>"));
            assert_eq!((whole.check_standalone().is_ok(), whole.check_local().is_ok()), (fine, fine), "{body}");
        }
    }
    #[test]
    fn a_picture_in_a_page_moves_but_asks_for_nothing_outside() {
        for body in [
            "<style>/* a */@media print{g{fill:red}}</style>",
            "<animate attributeName='x' to='4'/>",
            "<a href='https://example.com'><path/></a>",
            "<metadata><?xpacket begin='' id='a'?></metadata>",
            "<switch><foreignObject requiredExtensions='a'/><path/></switch>",
            "<style>g{background:url(data:image/png;base64,AA)}</style>",
        ] {
            let art = Asset::svg(&format!("<svg>{body}</svg>"));
            assert!(art.check_standalone().is_err(), "{body}");
            art.check_local().unwrap();
        }
        for body in [
            "<image href='https://example.com/a.png'/>",
            "<use href='other.svg#a'/>",
            "<set attributeName='href' to='https://example.com/a.png'/>",
            "<animate attributeName='fill' values='red;url(https://example.com/a.svg#b)'/>",
            "<foreignObject><img srcset='https://example.com/a.png'/></foreignObject>",
            "<?xml-stylesheet href='other.css'?>",
            "<style>@import 'other.css';</style>",
            "<style>svg{background:image-set('https://example.com/a.png' 1x)}</style>",
            "<path style='fill:url(https://example.com/a.svg#b)'/>",
            "<script/>",
        ] {
            assert!(Asset::svg(&format!("<svg>{body}</svg>")).check_local().is_err(), "{body}");
        }
    }
}
