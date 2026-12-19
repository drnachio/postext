//! Image metadata without a raster decoder, device APIs or file I/O.
//! Reads dimensions for preflight, not a validation of complete image data.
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
