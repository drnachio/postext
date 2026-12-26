//! The composite image that Photoshop keeps beside the layers, in documents
//! and large documents. Layers are not composed here: a file saved without
//! its composite has nothing to read.
use super::{Original, bad, pack_bits, profile, size, within};
use crate::Result;
use crate::color::ColorSpace;

pub(super) fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"8BPS")
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8]> {
        let part = within(self.bytes, self.at, length)?;
        self.at += length;
        Ok(part)
    }
    fn number(&mut self, length: usize) -> Result<usize> {
        let v = self.take(length)?.iter().fold(0u64, |a, &b| a << 8 | u64::from(b));
        usize::try_from(v).map_err(|_| bad("a length out of reach"))
    }
    fn section(&mut self, length: usize) -> Result<&'a [u8]> {
        let n = self.number(length)?;
        self.take(n)
    }
}

pub(super) fn read(bytes: &[u8], max_pixels: u64) -> Result<Original> {
    let mut r = Reader { bytes, at: 4 };
    let big = match r.number(2)? {
        1 => false,
        2 => true,
        n => return Err(bad(format!("Photoshop version {n}"))),
    };
    r.take(6)?;
    let channels = r.number(2)?;
    let (height, width) = (r.number(4)?, r.number(4)?);
    let depth = r.number(2)?;
    let space = match r.number(2)? {
        1 | 8 => ColorSpace::Gray,
        3 => ColorSpace::Rgb,
        4 => ColorSpace::Cmyk,
        n => return Err(bad(format!("Photoshop colour mode {n}"))),
    };
    if !matches!(depth, 8 | 16) {
        return Err(bad(format!("a Photoshop document of {depth} bits")));
    }
    let count = space.channels();
    if channels < count {
        return Err(bad("colour channels are missing"));
    }
    size(width, height, channels, max_pixels)?;
    r.section(4)?;
    let profile = embedded(r.section(4)?).and_then(|b| profile(b, space));
    r.section(if big { 8 } else { 4 })?;

    let compression = r.number(2)?;
    let step = depth / 8;
    let row = width * step;
    let lengths: Vec<usize> = match compression {
        0 => vec![],
        1 => {
            let each = if big { 4 } else { 2 };
            let table = r.take(channels * height * each)?;
            table.chunks_exact(each).map(|b| b.iter().fold(0, |a, &v| a << 8 | usize::from(v))).collect()
        }
        n => return Err(bad(format!("Photoshop compression {n}"))),
    };
    // The file has to hold the picture before anything is allocated for it.
    if compression == 0 {
        within(bytes, r.at, row * height * count)?;
    } else if lengths.iter().sum::<usize>().saturating_mul(64) < row * height * count {
        return Err(bad("its rows cannot hold the picture"));
    }
    let mut data = vec![0; width * height * count];
    for channel in 0..count {
        for y in 0..height {
            let unpacked;
            let line = if compression == 0 {
                r.take(row)?
            } else {
                unpacked = pack_bits(r.take(lengths[channel * height + y])?, row);
                &unpacked
            };
            if line.len() < row {
                return Err(bad("a row is cut short"));
            }
            let out = data[(y * width * count) + channel..].iter_mut().step_by(count);
            for (v, &s) in out.zip(line.iter().step_by(step)) {
                // Photoshop writes 255 for no ink.
                *v = if space == ColorSpace::Cmyk { 255 - s } else { s };
            }
        }
    }
    Ok(Original { width: width as u32, height: height as u32, space, data, alpha: None, profile })
}

/// The profile among the image resources.
fn embedded(resources: &[u8]) -> Option<&[u8]> {
    let mut rest = resources;
    loop {
        let after = rest.strip_prefix(b"8BIM")?;
        let id = u16::from_be_bytes(*after.first_chunk()?);
        // A counted name, padded to an even length with its count.
        let name = (usize::from(*after.get(2)?) + 2) & !1;
        let after = after.get(2 + name..)?;
        let length = u32::from_be_bytes(*after.first_chunk()?) as usize;
        let data = after.get(4..4usize.checked_add(length)?)?;
        if id == 1039 {
            return Some(data);
        }
        rest = after.get(4 + length + (length & 1)..)?;
    }
}
