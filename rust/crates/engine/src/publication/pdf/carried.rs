//! Picture files that a PDF stores without decoding them.
//!
//! A JPEG is already the data of a DCTDecode stream, and the data of a PNG
//! without transparency is a FlateDecode stream with a predictor. The size and
//! the colours of both are read from their headers. Anything unusual or
//! damaged gives None, and the decoder has the last word.
use super::super::raster::codec::guard;
use crate::Result;
use postext_compress::crc32;
use std::{borrow::Cow, fmt::Write};

pub(super) struct Carried<'a> {
    pub width: u32,
    pub height: u32,
    /// Channels of a pixel: one of gray, three of RGB or four of ink.
    pub channels: u8,
    /// The colours that the samples stand for, in hexadecimal.
    palette: Option<String>,
    /// Ink written as Photoshop does, where 255 is none.
    inverted: bool,
    /// Depth and filter.
    fields: String,
    pub data: Cow<'a, [u8]>,
}

impl Carried<'_> {
    pub fn device(&self) -> &'static str {
        match self.channels {
            1 => "/DeviceGray",
            3 => "/DeviceRGB",
            _ => "/DeviceCMYK",
        }
    }
    /// The dictionary of the picture, its colours in `space`.
    pub fn dictionary(&self, space: &str) -> String {
        let (w, h) = (self.width, self.height);
        let mut out = format!("/Type /XObject /Subtype /Image /Width {w} /Height {h} {} /ColorSpace ", self.fields);
        match &self.palette {
            Some(hex) => out.extend(["[/Indexed ", space, &format!(" {} <{hex}>]", hex.len() / 6 - 1)]),
            None => out.push_str(space),
        }
        if self.inverted {
            out.push_str(" /Decode [1 0 1 0 1 0 1 0]");
        }
        out
    }
}

pub(super) fn read(bytes: &[u8], max_pixels: u64) -> Result<Option<Carried<'_>>> {
    let found = jpeg(bytes).or_else(|| png(bytes));
    if let Some(c) = &found {
        guard(c.width, c.height, max_pixels)?;
    }
    Ok(found)
}

fn jpeg(bytes: &[u8]) -> Option<Carried<'_>> {
    let mut rest = bytes.strip_prefix(&[0xff, 0xd8])?;
    // The end is there, perhaps with some padding after it.
    let tail = &bytes[bytes.len().saturating_sub(64)..];
    if !tail.windows(2).any(|w| w == [0xff, 0xd9]) {
        return None;
    }
    let mut frame = None;
    let mut adobe = false;
    loop {
        let (&[0xff, marker], after) = rest.split_first_chunk::<2>()? else { return None };
        if marker == 0xff {
            // A byte of padding before the marker.
            rest = &rest[1..];
            continue;
        }
        let length = usize::from(u16::from_be_bytes(*after.first_chunk()?));
        let segment = after.get(2..length)?;
        rest = &after[length..];
        match marker {
            // Baseline, extended and progressive, with Huffman codes.
            0xc0..=0xc2 => {
                let &[depth, h1, h0, w1, w0, count] = segment.first_chunk::<6>()?;
                let size = (u16::from_be_bytes([w1, w0]), u16::from_be_bytes([h1, h0]));
                if depth != 8 || size.0 == 0 || size.1 == 0 || frame.is_some() {
                    return None;
                }
                frame = Some((u32::from(size.0), u32::from(size.1), count));
            }
            0xc3 | 0xc5..=0xc7 | 0xc9..=0xcb | 0xcd..=0xcf => return None,
            0xee => adobe |= segment.starts_with(b"Adobe"),
            0xda => break,
            _ => (),
        }
    }
    let (width, height, count) = frame?;
    if !matches!(count, 1 | 3 | 4) {
        return None;
    }
    Some(Carried {
        width,
        height,
        channels: count,
        palette: None,
        inverted: count == 4 && adobe,
        fields: "/BitsPerComponent 8 /Filter /DCTDecode".into(),
        data: Cow::Borrowed(bytes),
    })
}

fn png(bytes: &[u8]) -> Option<Carried<'_>> {
    let mut rest = bytes.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let mut header = None;
    let mut palette: &[u8] = &[];
    let mut parts: Vec<&[u8]> = Vec::new();
    loop {
        let length = u32::from_be_bytes(*rest.first_chunk()?) as usize;
        let chunk = rest.get(4..length.checked_add(8)?)?;
        let sum = rest.get(length + 8..)?.first_chunk::<4>()?;
        if crc32(chunk) != u32::from_be_bytes(*sum) {
            return None;
        }
        rest = &rest[length + 12..];
        let (kind, data) = chunk.split_first_chunk::<4>()?;
        match kind {
            b"IHDR" => header = Some(*data.first_chunk::<13>()?),
            b"PLTE" => palette = data,
            b"IDAT" => parts.push(data),
            b"IEND" => break,
            // Transparency needs a mask, and an animation a choice.
            b"tRNS" | b"acTL" => return None,
            _ => (),
        }
    }
    let [w3, w2, w1, w0, h3, h2, h1, h0, depth, color, 0, 0, 0] = header? else { return None };
    let (width, height) = (u32::from_be_bytes([w3, w2, w1, w0]), u32::from_be_bytes([h3, h2, h1, h0]));
    let mut colors = None;
    let (channels, samples) = match (color, depth) {
        (0, 1 | 2 | 4 | 8) => (1, 1),
        (2, 8) => (3, 3),
        (3, 1 | 2 | 4 | 8) if !palette.is_empty() && palette.len().is_multiple_of(3) && palette.len() <= 768 => {
            let mut hex = String::with_capacity(palette.len() * 2);
            palette.iter().try_for_each(|b| write!(hex, "{b:02x}")).ok()?;
            colors = Some(hex);
            (3, 1)
        }
        _ => return None,
    };
    let data = match parts.as_slice() {
        [] => return None,
        [one] => Cow::Borrowed(*one),
        many => Cow::Owned(many.concat()),
    };
    let fields = format!(
        "/BitsPerComponent {depth} /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors {samples} \
         /BitsPerComponent {depth} /Columns {width} >>"
    );
    Some(Carried { width, height, channels, palette: colors, inverted: false, fields, data })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::publication::{Format, raster::Bitmap};

    fn bitmap() -> Bitmap {
        let rgba = (0..64 * 40).flat_map(|n| [n as u8, (n / 64) as u8, 90, 255]).collect();
        Bitmap { x: 0, y: 0, width: 64, height: 40, rgba }
    }

    #[test]
    fn a_jpeg_is_kept_unless_it_is_damaged() {
        let file = bitmap().encode(Format::Jpeg, 80).unwrap();
        let c = read(&file, 10_000).unwrap().unwrap();
        assert_eq!((c.width, c.height, c.channels), (64, 40, 3));
        assert!(c.fields.contains("/DCTDecode") && c.data.as_ref() == file);
        assert!(read(&file, 100).is_err());
        assert!(read(&file[..file.len() / 2], 10_000).unwrap().is_none());
        for end in 0..file.len().min(200) {
            assert!(jpeg(&file[..end]).is_none());
        }
    }

    #[test]
    fn an_opaque_png_is_kept_unless_it_is_damaged() {
        let mut file = Vec::new();
        let rgb: Vec<u8> = bitmap().rgba.chunks(4).flat_map(|p| p[..3].to_vec()).collect();
        let encoder = image::codecs::png::PngEncoder::new(&mut file);
        image::ImageEncoder::write_image(encoder, &rgb, 64, 40, image::ExtendedColorType::Rgb8).unwrap();
        let c = read(&file, 10_000).unwrap().unwrap();
        assert_eq!((c.width, c.height, c.channels), (64, 40, 3));
        let raw = postext_compress::unzlib(&c.data, 1 << 20).unwrap();
        assert_eq!(raw.len(), 40 * (1 + 64 * 3));
        // With alpha it needs a mask.
        assert!(read(&bitmap().encode(Format::Png, 0).unwrap(), 10_000).unwrap().is_none());
        for at in [20, file.len() / 2, file.len() - 6] {
            let mut damaged = file.clone();
            damaged[at] ^= 0x40;
            assert!(read(&damaged, 10_000).unwrap().is_none(), "{at}");
        }
        for end in 0..file.len() {
            assert!(png(&file[..end]).is_none());
        }
    }
}
