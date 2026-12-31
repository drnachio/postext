//! Physical density is optional. A pixel aspect ratio is not a DPI.
use super::{ImageInfo, be16, be32, le16, le32};

type Pair = (f64, f64);

fn valid(x: f64, y: f64, scale: f64) -> Option<Pair> {
    let round = |n: f64| (n * scale * 100.).round() / 100.;
    let (x, y) = (round(x), round(y));
    (x.is_finite() && y.is_finite() && x > 0. && y > 0.).then_some((x, y))
}

fn png(mut b: &[u8]) -> Option<Pair> {
    while !b.is_empty() {
        let n = be32(b, 0)? as usize;
        let kind = b.get(4..8)?;
        let payload = b.get(8..)?;
        let data = payload.get(..n)?;
        match kind {
            b"IDAT" | b"IEND" => return None,
            b"pHYs" if data.get(8) == Some(&1) => {
                return valid(f64::from(be32(data, 0)?), f64::from(be32(data, 4)?), 0.0254);
            }
            _ => {}
        }
        b = payload.get(n..)?.get(4..)?;
    }
    None
}

type Read = fn(&[u8], usize) -> Option<u32>;

/// The first TIFF directory, shared by EXIF density and the colour
/// model of the original artwork. Never follow a linked directory.
fn directory(b: &[u8]) -> Option<(Read, Read, &[[u8; 12]])> {
    let little = match b.get(..2)? {
        b"II" => true,
        b"MM" => false,
        _ => return None,
    };
    let short = if little { le16 } else { be16 };
    let long = if little { le32 } else { be32 };
    if short(b, 2)? != 42 {
        return None;
    }
    let dir = b.get(long(b, 4)? as usize..)?;
    let len = short(dir, 0)? as usize;
    let entries = dir.get(2..)?.as_chunks::<12>().0;
    Some((short, long, entries.get(..len)?))
}

impl ImageInfo {
    /// Colour for print belongs to the original. The preview still
    /// provides the dimensions against which to check a placement.
    pub(crate) fn print_space(b: &[u8]) -> Option<super::ColorSpace> {
        use super::ColorSpace::*;
        if b.starts_with(b"8BPS") {
            return match be16(b, 24)? {
                1 | 8 => Some(Gray),
                3 => Some(Rgb),
                4 => Some(Cmyk),
                _ => None,
            };
        }
        if let Some((short, _, entries)) = directory(b) {
            let tag = entries.iter().find(|e| short(*e, 0) == Some(262))?;
            return Some(match short(tag, 8)? {
                0 | 1 => Gray,
                5 => Cmyk,
                _ => Rgb,
            });
        }
        Self::read(b)?.space
    }
}

// Only the first directory carries the requested density. Never follow
// linked IFDs, offsets outside the current chunk, or a zero denominator.
fn exif(b: &[u8]) -> Option<Pair> {
    let b = b.strip_prefix(b"Exif\0\0").unwrap_or(b);
    let (short, long, entries) = directory(b)?;
    let (mut x, mut y, mut unit) = (None, None, 2);
    for e in entries {
        let kind = short(e, 2)?;
        let tag = short(e, 0)?;
        if tag == 0x128 {
            unit = match kind {
                3 => short(e, 8)?,
                4 => long(e, 8)?,
                _ => unit,
            };
        } else if matches!(tag, 0x11a | 0x11b) && kind == 5 && long(e, 4)? == 1 {
            let at = b.get(long(e, 8)? as usize..)?;
            let den = long(at, 4)?;
            if den == 0 {
                return None;
            }
            let n = f64::from(long(at, 0)?) / f64::from(den);
            if tag == 0x11a { x = Some(n) } else { y = Some(n) }
        }
    }
    valid(
        x?,
        y?,
        match unit {
            2 => 1.,
            3 => 2.54,
            _ => return None,
        },
    )
}

fn jpeg(mut b: &[u8]) -> Option<Pair> {
    let mut jfif = None;
    while !b.is_empty() {
        b = b.strip_prefix(&[0xff])?;
        while b.first() == Some(&0xff) {
            b = &b[1..];
        }
        let (&tag, rest) = b.split_first()?;
        b = rest;
        if matches!(tag,0xd9|0xda|0xc0..=0xc3|0xc5..=0xc7|0xc9..=0xcb|0xcd..=0xcf) {
            break;
        }
        if matches!(tag, 1 | 0xd0..=0xd8) {
            continue;
        }
        let size = be16(b, 0)? as usize;
        let data = b.get(2..size)?;
        b = b.get(size..)?;
        if tag == 0xe1
            && data.starts_with(b"Exif\0\0")
            && let Some(p) = exif(data)
        {
            return Some(p);
        }
        if tag == 0xe0 && jfif.is_none() && data.starts_with(b"JFIF\0") && data.len() >= 12 {
            let scale = match data[7] {
                1 => 1.,
                2 => 2.54,
                _ => continue,
            };
            jfif = valid(f64::from(be16(data, 8)?), f64::from(be16(data, 10)?), scale);
        }
    }
    jfif
}

fn webp(mut b: &[u8]) -> Option<Pair> {
    if !b.starts_with(b"VP8X") || b.get(8)? & 8 == 0 {
        return None;
    }
    while !b.is_empty() {
        let n = le32(b, 4)? as usize;
        let payload = b.get(8..)?;
        if b.starts_with(b"EXIF") {
            return exif(payload.get(..n)?);
        }
        b = payload.get(n..)?.get((n & 1)..)?;
    }
    None
}

impl ImageInfo {
    /// Physical horizontal and vertical pixel densities in pixels per inch,
    /// rounded to two decimal places. Reads PNG pHYs, JPEG EXIF or JFIF,
    /// WebP EXIF and TIFF IFD0. Returns `None` for unknown or unitless data.
    pub fn resolution(bytes: &[u8]) -> Option<(f64, f64)> {
        if let Some(b) = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n") {
            png(b)
        } else if let Some(b) = bytes.strip_prefix(b"\xff\xd8") {
            jpeg(b)
        } else if bytes.starts_with(b"RIFF") && bytes.get(8..12) == Some(b"WEBP") {
            webp(bytes.get(12..)?)
        } else {
            exif(bytes)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ignore_unitless_and_truncated_headers() {
        let png = b"\x89PNG\r\n\x1a\n\0\0\0\x09pHYs\0\0\x2e\x23\0\0\x17\x12\x01\0\0\0\0";
        assert_eq!(ImageInfo::resolution(png), Some((300., 150.01)));
        let jfif = b"\xff\xd8\xff\xe0\0\x0eJFIF\0\x01\x02\x02\0\x64\0\x32\xff\xd9";
        assert_eq!(ImageInfo::resolution(jfif), Some((254., 127.)));
        let mut unitless = *jfif;
        unitless[13] = 0;
        assert_eq!(ImageInfo::resolution(&unitless), None);
        for b in [&png[..], &jfif[..], b"RIFF\0\0\0\0WEBPVP8X\xff\xff\xff\xff\x08", b"II*\0\xff\xff\xff\xff"] {
            for i in 0..b.len() {
                let _ = ImageInfo::resolution(&b[..i]);
            }
        }
    }
    #[test]
    fn exif_overrides_the_jfif_and_obeys_the_segment_boundary() {
        let mut tiff = b"II*\0\x08\0\0\0\x02\0".to_vec();
        for (tag, offset) in [(0x1au8, 34), (0x1b, 42)] {
            tiff.extend([tag, 1, 5, 0, 1, 0, 0, 0, offset, 0, 0, 0]);
        }
        for value in [600u32, 1, 300, 1] {
            tiff.extend(value.to_le_bytes());
        }
        let mut jpeg = b"\xff\xd8\xff\xe0\0\x0eJFIF\0\x01\x02\x01\0\x60\0\x60\xff\xe1\0\x3aExif\0\0".to_vec();
        jpeg.extend(&tiff);
        jpeg.extend([255, 217]);
        assert_eq!(ImageInfo::resolution(&jpeg), Some((600., 300.)));
        jpeg[36..40].fill(255);
        assert_eq!(ImageInfo::resolution(&jpeg), Some((96., 96.)));
        tiff[38..42].fill(0);
        assert_eq!(ImageInfo::resolution(&tiff), None);
    }
}
