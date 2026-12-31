//! Image metadata without a raster decoder, device APIs or file I/O.
//! Reads dimensions for preflight, not a validation of complete image data.
pub(crate) mod crop;
mod density;
#[cfg(all(feature = "pdf", feature = "raster"))]
pub(crate) mod original;
pub(crate) mod svg;
pub use postext_layout::qr;
pub(crate) mod video;
use crate::color::{ColorSpace, IccProfile};

/// Dimensions, encoding and color information for a bitmap. The encoded
/// bytes are not retained except for an optional embedded ICC profile.
#[derive(Clone, Debug, Default)]
pub struct ImageInfo {
    /// Width and height in physical pixels.
    pub pixels: Option<(u32, u32)>,
    /// Device color space before conversion.
    pub space: Option<ColorSpace>,
    /// Validated embedded ICC profile, if available.
    pub profile: Option<IccProfile>,
    /// Number of bits per channel if supplied.
    pub bits: Option<u8>,
    /// Adobe APP14 transform for four-component JPEGs.
    pub adobe_transform: Option<u8>,
}
fn be16(b: &[u8], i: usize) -> Option<u32> {
    Some(u16::from_be_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32)
}
fn le16(b: &[u8], i: usize) -> Option<u32> {
    Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?) as u32)
}
fn le32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
fn be32(b: &[u8], i: usize) -> Option<u32> {
    Some(u32::from_be_bytes(b.get(i..i + 4)?.try_into().ok()?))
}
/// The most that an embedded profile may inflate to.
const MAX_PROFILE: usize = 16 << 20;

/// The profile before the pixels: a name, a compression method and a zlib
/// stream.
fn png_profile(bytes: &[u8]) -> Option<IccProfile> {
    let mut rest = bytes.get(33..)?;
    loop {
        let length = be32(rest, 0)? as usize;
        let (kind, data) = (rest.get(4..8)?, rest.get(8..8usize.checked_add(length)?)?);
        match kind {
            b"iCCP" => {
                let name = data.iter().take(80).position(|&b| b == 0)?;
                let stream = data.get(name + 1..)?.strip_prefix(&[0])?;
                return IccProfile::parse(postext_compress::unzlib(stream, MAX_PROFILE).ok()?).ok();
            }
            b"IDAT" | b"IEND" => return None,
            _ => rest = rest.get(length + 12..)?,
        }
    }
}
fn space(n: u8) -> Option<ColorSpace> {
    match n {
        1 => Some(ColorSpace::Gray),
        3 => Some(ColorSpace::Rgb),
        4 => Some(ColorSpace::Cmyk),
        _ => None,
    }
}
impl ImageInfo {
    /// Examine PNG, JPEG, GIF or WebP headers. Partial and unsupported
    /// headers produce None. Never allocates in proportion to the pixel count.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut v = Self::default();
        let size = if bytes.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR") {
            v.bits = Some(*bytes.get(24)?);
            v.space = match bytes.get(25)? {
                0 | 4 => Some(ColorSpace::Gray),
                2 | 3 | 6 => Some(ColorSpace::Rgb),
                _ => return None,
            };
            v.profile = png_profile(bytes);
            (be32(bytes, 16)?, be32(bytes, 20)?)
        } else if bytes.starts_with(b"\xff\xd8\xff") {
            v.jpeg(bytes)?
        } else if bytes.starts_with(b"GIF87a") || bytes.starts_with(b"GIF89a") {
            v.space = Some(ColorSpace::Rgb);
            (le16(bytes, 6)?, le16(bytes, 8)?)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            v.space = Some(ColorSpace::Rgb);
            match bytes.get(12..16)? {
                b"VP8X" => ((le32(bytes, 23)? >> 8) + 1, (le32(bytes, 26)? >> 8) + 1),
                b"VP8L" if bytes.get(20) == Some(&0x2f) => {
                    let bits = le32(bytes, 21)?;
                    ((bits & 0x3fff) + 1, ((bits >> 14) & 0x3fff) + 1)
                }
                b"VP8 " if bytes.get(23..26) == Some(&[0x9d, 1, 0x2a]) => {
                    (le16(bytes, 26)? & 0x3fff, le16(bytes, 28)? & 0x3fff)
                }
                _ => return None,
            }
        } else {
            return None;
        };
        if size.0 == 0 || size.1 == 0 {
            return None;
        }
        v.pixels = Some(size);
        Some(v)
    }
    fn jpeg(&mut self, bytes: &[u8]) -> Option<(u32, u32)> {
        let mut at = 2;
        let mut size = None;
        let mut segments = Vec::new();
        let mut invalid = false;
        while at < bytes.len() {
            if bytes.get(at) != Some(&0xff) {
                return None;
            }
            while bytes.get(at) == Some(&0xff) {
                at += 1
            }
            let tag = *bytes.get(at)?;
            at += 1;
            if matches!(tag, 0xd9 | 0xda) {
                break;
            }
            if matches!(tag, 1 | 0xd0..=0xd8) {
                continue;
            }
            let len = be16(bytes, at)? as usize;
            let data = bytes.get(at + 2..at + len)?;
            match tag {
                0xc0..=0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => {
                    self.bits = Some(*data.first()?);
                    self.space = space(*data.get(5)?);
                    size = Some((be16(data, 3)?, be16(data, 1)?));
                }
                0xee if data.starts_with(b"Adobe") => self.adobe_transform = data.get(11).copied(),
                0xe2 if data.starts_with(b"ICC_PROFILE\0") && data.len() >= 14 => {
                    let index = data[12] as usize;
                    let count = data[13] as usize;
                    if segments.is_empty() {
                        segments.resize(count, None)
                    }
                    if index == 0 || count != segments.len() || index > count || segments[index - 1].is_some() {
                        invalid = true
                    } else {
                        segments[index - 1] = Some(&data[14..])
                    }
                }
                _ => (),
            }
            at += len;
        }
        if !invalid && !segments.is_empty() && segments.iter().all(Option::is_some) {
            let mut profile = vec![];
            for chunk in segments.into_iter().flatten() {
                profile.extend_from_slice(chunk)
            }
            self.profile = IccProfile::parse(profile).ok()
        }
        size
    }
}

/// Intrinsic SVG dimensions in CSS pixels. A missing dimension can be
/// inferred from a positive viewBox. DTDs and external entities are disabled.
pub fn svg_size(bytes: &[u8]) -> Option<(f64, f64)> {
    let source = std::str::from_utf8(bytes).ok()?;
    let doc = roxmltree::Document::parse_with_options(
        source,
        roxmltree::ParsingOptions { allow_dtd: false, nodes_limit: 250_000, ..Default::default() },
    )
    .ok()?;
    let root = doc.root_element();
    if root.tag_name().name() != "svg" {
        return None;
    }
    let positive = |v: &str| v.parse::<f64>().ok().filter(|n| n.is_finite() && *n > 0.);
    let length = |key| {
        let raw = root.attribute(key)?.trim();
        for (unit, factor) in
            [("px", 1.), ("in", 96.), ("pt", 96. / 72.), ("pc", 16.), ("mm", 96. / 25.4), ("cm", 96. / 2.54)]
        {
            if let Some(n) = raw.strip_suffix(unit) {
                return Some(positive(n.trim())? * factor);
            }
        }
        positive(raw)
    };
    let view = root.attribute("viewBox").and_then(|s| {
        let mut parts = s.split(|c: char| c == ',' || c.is_whitespace()).filter(|s| !s.is_empty()).skip(2);
        Some((positive(parts.next()?)?, positive(parts.next()?)?))
    });
    let (w, h) = match (length("width"), length("height"), view) {
        (Some(w), Some(h), _) => (w, h),
        (Some(w), _, Some((x, y))) => (w, w * y / x),
        (_, Some(h), Some((x, y))) => (h * x / y, h),
        (_, _, v) => v?,
    };
    (w.is_finite() && h.is_finite() && w > 0. && h > 0.).then_some((w, h))
}
