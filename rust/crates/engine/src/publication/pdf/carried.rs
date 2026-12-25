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
    pub grey: bool,
    /// The rest of the dictionary: colour space, depth and filter.
    pub fields: String,
    pub data: Cow<'a, [u8]>,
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
            0xda => break,
            _ => (),
        }
    }
    let (width, height, count) = frame?;
    let grey = match count {
        1 => true,
        3 => false,
        _ => return None,
    };
    let space = if grey { "DeviceGray" } else { "DeviceRGB" };
    let fields = format!("/ColorSpace /{space} /BitsPerComponent 8 /Filter /DCTDecode");
    Some(Carried { width, height, grey, fields, data: Cow::Borrowed(bytes) })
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
    let mut space = String::new();
    let colors = match (color, depth) {
        (0, 1 | 2 | 4 | 8) => {
            space.push_str("/DeviceGray");
            1
        }
        (2, 8) => {
            space.push_str("/DeviceRGB");
            3
        }
        (3, 1 | 2 | 4 | 8) if !palette.is_empty() && palette.len().is_multiple_of(3) && palette.len() <= 768 => {
            write!(space, "[/Indexed /DeviceRGB {} <", palette.len() / 3 - 1).ok()?;
            palette.iter().try_for_each(|b| write!(space, "{b:02x}")).ok()?;
            space.push_str(">]");
            1
        }
        _ => return None,
    };
    let data = match parts.as_slice() {
        [] => return None,
        [one] => Cow::Borrowed(*one),
        many => Cow::Owned(many.concat()),
    };
    let fields = format!(
        "/ColorSpace {space} /BitsPerComponent {depth} /Filter /FlateDecode /DecodeParms << /Predictor 15 /Colors \
         {colors} /BitsPerComponent {depth} /Columns {width} >>"
    );
    Some(Carried { width, height, grey: color == 0, fields, data })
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
        assert_eq!((c.width, c.height, c.grey), (64, 40, false));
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
        assert_eq!((c.width, c.height, c.grey), (64, 40, false));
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
