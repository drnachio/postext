//! The first image of a TIFF file, in strips or tiles, chunky or planar:
//! plain, LZW, Deflate or PackBits, with 1, 8 or 16 bits a sample.
use super::{Original, bad, pack_bits, profile, size, within};
use crate::Result;
use crate::color::ColorSpace;
use std::collections::BTreeMap;

pub(super) fn is(bytes: &[u8]) -> bool {
    bytes.starts_with(b"II*\0") || bytes.starts_with(b"MM\0*")
}

#[derive(Clone, Copy)]
struct Entry {
    kind: u16,
    count: usize,
    at: usize,
}
struct Directory<'a> {
    bytes: &'a [u8],
    little: bool,
    entries: BTreeMap<u16, Entry>,
}

fn short(bytes: &[u8], at: usize, little: bool) -> Result<u16> {
    let v = [bytes.get(at), bytes.get(at + 1)];
    let [Some(&a), Some(&b)] = v else { return Err(bad("the file is cut short")) };
    Ok(if little { u16::from_le_bytes([a, b]) } else { u16::from_be_bytes([a, b]) })
}
fn long(bytes: &[u8], at: usize, little: bool) -> Result<usize> {
    let v: [u8; 4] = within(bytes, at, 4)?.try_into().expect("four bytes");
    Ok(if little { u32::from_le_bytes(v) } else { u32::from_be_bytes(v) } as usize)
}

impl<'a> Directory<'a> {
    fn read(bytes: &'a [u8]) -> Result<Self> {
        let little = bytes.starts_with(b"II");
        let start = long(bytes, 4, little)?;
        let count = usize::from(short(bytes, start, little)?);
        within(bytes, start + 2, count * 12)?;
        let mut entries = BTreeMap::new();
        for e in (0..count).map(|i| start + 2 + i * 12) {
            let kind = short(bytes, e + 2, little)?;
            let count = long(bytes, e + 4, little)?;
            let width = match kind {
                3 | 8 => 2,
                4 | 9 | 11 => 4,
                5 | 10 | 12 | 16 => 8,
                _ => 1,
            };
            let length = count.checked_mul(width).ok_or_else(|| bad("a tag of no possible length"))?;
            let at = if length <= 4 { e + 8 } else { long(bytes, e + 8, little)? };
            within(bytes, at, length)?;
            entries.insert(short(bytes, e, little)?, Entry { kind, count, at });
        }
        Ok(Self { bytes, little, entries })
    }
    fn values(&self, tag: u16) -> Result<Vec<usize>> {
        let Some(e) = self.entries.get(&tag) else { return Ok(vec![]) };
        (0..e.count)
            .map(|i| match e.kind {
                3 => short(self.bytes, e.at + i * 2, self.little).map(usize::from),
                4 => long(self.bytes, e.at + i * 4, self.little),
                1 | 2 | 6 | 7 => Ok(usize::from(self.bytes[e.at + i])),
                _ => Err(bad(format!("tag {tag} of type {}", e.kind))),
            })
            .collect()
    }
    fn one(&self, tag: u16, default: usize) -> Result<usize> {
        Ok(self.values(tag)?.first().copied().unwrap_or(default))
    }
}

pub(super) fn read(bytes: &[u8], max_pixels: u64) -> Result<Original> {
    let dir = Directory::read(bytes)?;
    let (width, height) = (dir.one(256, 0)?, dir.one(257, 0)?);
    let (bits, compression) = (dir.one(258, 1)?, dir.one(259, 1)?);
    let (photometric, samples) = (dir.one(262, 1)?, dir.one(277, 1)?);
    size(width, height, samples, max_pixels)?;
    // The most a stored byte can unpack to.
    let ratio = match compression {
        1 => 1,
        5 => 4096,
        8 | 32946 => 1032,
        32773 => 64,
        n => return Err(bad(format!("TIFF compression {n}"))),
    };
    if !matches!(bits, 1 | 8 | 16) {
        return Err(bad(format!("{bits} bits a sample")));
    }
    let space = match photometric {
        0 | 1 => ColorSpace::Gray,
        2 | 3 => ColorSpace::Rgb,
        5 => ColorSpace::Cmyk,
        n => return Err(bad(format!("TIFF photometric interpretation {n}"))),
    };
    let palette = photometric == 3;
    let channels = if palette { 1 } else { space.channels() };
    if samples < channels {
        return Err(bad("colour samples are missing"));
    }
    // 1 says that the colours are multiplied by the opacity already.
    let extra = dir.one(338, 0)?;
    let alpha = samples > channels && matches!(extra, 1 | 2);

    let tiled = dir.entries.contains_key(&322);
    let (tile_w, tile_h) =
        if tiled { (dir.one(322, 0)?, dir.one(323, 0)?) } else { (width, dir.one(278, height)?.min(height)) };
    if tile_w == 0 || tile_h == 0 {
        return Err(bad("empty strips or tiles"));
    }
    if tiled {
        size(tile_w, tile_h, samples, max_pixels)?;
    }
    let planar = dir.one(284, 1)? == 2;
    let (planes, per_pixel) = if planar { (samples, 1) } else { (1, samples) };
    let (across, down) = (width.div_ceil(tile_w), height.div_ceil(tile_h));
    let row = (tile_w * per_pixel * bits).div_ceil(8);
    let blocks = planes * across * down;
    let (offsets, counts) = if tiled { (324, 325) } else { (273, 279) };
    let (offsets, counts) = (dir.values(offsets)?, dir.values(counts)?);
    if offsets.len() < blocks || counts.len() < blocks {
        return Err(bad("strips or tiles are missing"));
    }
    // A header of a few bytes cannot ask for the memory of a poster.
    let stored = counts[..blocks].iter().fold(0u64, |a, &n| a.saturating_add(n as u64));
    if stored.saturating_mul(ratio) < (width as u64 * height as u64 * samples as u64 * bits as u64) / 8 {
        return Err(bad("its strips cannot hold the picture"));
    }
    let differences = dir.one(317, 1)? == 2;
    let kept = channels + usize::from(alpha);
    let mut data = vec![0; width * height * kept];
    for (index, (&at, &length)) in offsets.iter().zip(&counts).take(blocks).enumerate() {
        let (plane, tile) = (index / (across * down), index % (across * down));
        if plane >= kept {
            break;
        }
        let (left, top) = (tile % across * tile_w, tile / across * tile_h);
        let rows = if tiled { tile_h } else { tile_h.min(height - top) };
        let mut block = unpack(within(bytes, at, length)?, compression, row * rows)?;
        if differences {
            undo_differences(&mut block, row, per_pixel, bits, dir.little);
        }
        for (y, line) in block.chunks_exact(row).enumerate().take_while(|(y, _)| top + y < height) {
            let out = &mut data[((top + y) * width + left) * kept..(top + y + 1) * width * kept];
            let first = if planar { plane } else { 0 };
            for (x, px) in out.chunks_exact_mut(kept).take(tile_w).enumerate() {
                for (s, v) in px[first..].iter_mut().take(per_pixel).enumerate() {
                    *v = sample(line, x * per_pixel + s, bits, dir.little);
                }
            }
        }
    }
    let mut alpha = alpha.then(|| {
        let plane = data.iter().skip(channels).step_by(kept).copied().collect::<Vec<_>>();
        data = data.chunks_exact(kept).flat_map(|p| &p[..channels]).copied().collect();
        plane
    });
    match photometric {
        0 => data.iter_mut().for_each(|v| *v = 255 - *v),
        3 => data = colors(&data, &dir.values(320)?, bits)?,
        _ => (),
    }
    if let Some(a) = alpha.as_ref().filter(|_| extra == 1 && space != ColorSpace::Cmyk) {
        for (px, &a) in data.chunks_exact_mut(space.channels()).zip(a).filter(|(_, a)| !matches!(a, 0 | 255)) {
            for v in px {
                *v = ((f64::from(*v) * 255. / f64::from(a)).round()).min(255.) as u8
            }
        }
    }
    alpha = alpha.filter(|a| a.iter().any(|&v| v != 255));
    let profile = dir.entries.get(&34675).and_then(|e| profile(bytes.get(e.at..e.at + e.count)?, space));
    Ok(Original { width: width as u32, height: height as u32, space, data, alpha, profile })
}

/// Sixteen-bit tables of all reds, then the greens and the blues.
fn colors(index: &[u8], map: &[usize], bits: usize) -> Result<Vec<u8>> {
    let count = if bits == 1 { 2 } else { 256 };
    if bits == 16 || map.len() < 3 * count {
        return Err(bad("a palette without its colours"));
    }
    let entry = |v: u8| if bits == 1 { usize::from(v != 0) } else { usize::from(v) };
    Ok(index.iter().flat_map(|&v| [0, 1, 2].map(|c| (map[c * count + entry(v)] >> 8) as u8)).collect())
}

fn sample(row: &[u8], index: usize, bits: usize, little: bool) -> u8 {
    match bits {
        8 => row[index],
        16 => row[index * 2 + usize::from(little)],
        _ if row[index / 8] >> (7 - index % 8) & 1 != 0 => 255,
        _ => 0,
    }
}

fn unpack(raw: &[u8], compression: usize, expected: usize) -> Result<Vec<u8>> {
    let mut out = match compression {
        1 => raw.to_vec(),
        5 => lzw(raw, expected)?,
        32773 => pack_bits(raw, expected),
        _ => postext_compress::unzlib(raw, expected).map_err(|_| bad("a damaged strip"))?,
    };
    if out.len() < expected {
        return Err(bad("a strip is cut short"));
    }
    out.truncate(expected);
    Ok(out)
}

/// Codes of 9 to 12 bits, the high bit first, widened one code early. Each
/// string of the table was written before, so its place says what it is.
fn lzw(raw: &[u8], expected: usize) -> Result<Vec<u8>> {
    let mut out = Vec::with_capacity(expected);
    let mut table: Vec<(usize, usize)> = Vec::with_capacity(4096);
    let mut previous = None;
    let (mut width, mut held, mut pool) = (9, 0, 0u32);
    let mut input = raw.iter();
    while out.len() < expected {
        while held < width {
            let Some(&b) = input.next() else { return Ok(out) };
            pool = pool << 8 | u32::from(b);
            held += 8;
        }
        held -= width;
        let code = (pool >> held) as usize & ((1 << width) - 1);
        match code {
            256 => {
                table.clear();
                width = 9;
                previous = None;
                continue;
            }
            257 => break,
            _ => (),
        }
        let start = out.len();
        // The new string is the last one and the first byte of this one.
        if let Some((from, length)) = previous
            && table.len() < 4096 - 258
        {
            table.push((from, length + 1));
        }
        if code < 256 {
            out.push(code as u8);
        } else {
            let &(from, length) =
                table.get(code - 258).filter(|_| previous.is_some()).ok_or_else(|| bad("damaged LZW data"))?;
            for i in from..from + length {
                let v = out[i];
                out.push(v);
            }
        }
        previous = Some((start, out.len() - start));
        if table.len() + 258 >= (1 << width) - 1 && width < 12 {
            width += 1;
        }
    }
    Ok(out)
}

fn undo_differences(block: &mut [u8], row: usize, per_pixel: usize, bits: usize, little: bool) {
    for line in block.chunks_exact_mut(row) {
        if bits == 8 {
            for i in per_pixel..line.len() {
                line[i] = line[i].wrapping_add(line[i - per_pixel]);
            }
        } else if bits == 16 {
            let read = |b: [u8; 2]| if little { u16::from_le_bytes(b) } else { u16::from_be_bytes(b) };
            for i in (per_pixel * 2..line.len() - 1).step_by(2) {
                let before = i - per_pixel * 2;
                let v = read([line[i], line[i + 1]]).wrapping_add(read([line[before], line[before + 1]]));
                line[i..i + 2].copy_from_slice(&if little { v.to_le_bytes() } else { v.to_be_bytes() });
            }
        }
    }
}
