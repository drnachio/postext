use crate::{Document, Error, Result, vdt::Image};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::sync::Arc;

#[derive(Clone)]
pub(super) struct Asset {
    pub bytes: Arc<[u8]>,
    pub mime: &'static str,
}
impl Asset {
    pub fn read(doc: &Document, image: &Image) -> Result<Self> {
        if let Some(svg) = image.svg.as_deref() {
            return Ok(Self::svg(svg));
        }
        let resource = doc.resource(&image.id);
        let file = image
            .file
            .as_deref()
            .or_else(|| resource.and_then(|r| r.file()))
            .ok_or_else(|| Error::Resource(image.id.to_string()))?;
        let bytes = doc.file(file)?;
        let mime = identify(&bytes).ok_or_else(|| Error::Unsupported(format!("image type for {file}")))?;
        Ok(Self { bytes, mime })
    }
    pub fn svg(svg: &str) -> Self {
        Self { bytes: Arc::from(svg.as_bytes()), mime: "image/svg+xml" }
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
