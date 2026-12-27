//! The filters of a stream, as far as they do not hold a picture.
use super::{
    object::{Object, Stream},
    source::Source,
};
use postext_compress::inflate_raw_with_consumed;

/// A stream with its general filters undone.
pub(super) struct Decoded {
    pub data: Vec<u8>,
    /// What is left, with its settings: the filter of a picture, or one that
    /// is not known here.
    pub rest: Vec<(Vec<u8>, Object)>,
}

/// The filters of a stream and the settings of each.
pub(super) fn list(source: &Source<'_>, s: &Stream) -> Vec<(Vec<u8>, Object)> {
    let get = |key: &str| s.dict.get(key.as_bytes()).map_or(Object::Null, |v| source.resolve(v));
    let settings = get("DecodeParms");
    let one = |o: &Object| source.resolve(o).name().unwrap_or_default().to_vec();
    match get("Filter") {
        Object::Name(n) => {
            let own = settings.array().and_then(|a| a.first()).map(|o| source.resolve(o));
            vec![(n.to_vec(), own.unwrap_or(settings))]
        }
        Object::Array(names) => {
            let own = |i: usize| match settings.array() {
                Some(a) => a.get(i).map_or(Object::Null, |o| source.resolve(o)),
                None if names.len() == 1 => settings.clone(),
                None => Object::Null,
            };
            names.iter().take(32).enumerate().map(|(i, n)| (one(n), own(i))).collect()
        }
        _ => vec![],
    }
}

/// Undo what can be undone. A damaged stream, or one that is larger than
/// what the file may still use, is `None`.
pub(super) fn decode(source: &Source<'_>, s: &Stream) -> Option<Decoded> {
    // The data is in another file.
    if s.dict.contains_key(&b"F"[..]) {
        return None;
    }
    let filters = list(source, s);
    let mut data = source.raw(s).to_vec();
    source.spend(data.len())?;
    let mut rest = filters.into_iter();
    while let Some((name, settings)) = rest.next() {
        let limit = source.left();
        data = match name.as_slice() {
            b"FlateDecode" | b"Fl" => predicted(source, flate(&data, limit)?, &settings)?,
            b"LZWDecode" | b"LZW" => {
                let early = field(source, &settings, "EarlyChange").unwrap_or(1) != 0;
                predicted(source, lzw(&data, early, limit)?, &settings)?
            }
            b"ASCIIHexDecode" | b"AHx" => hex(&data),
            b"ASCII85Decode" | b"A85" => base85(&data)?,
            b"RunLengthDecode" | b"RL" => runs(&data, limit)?,
            _ => return Some(Decoded { data, rest: std::iter::once((name, settings)).chain(rest).collect() }),
        };
        source.spend(data.len())?;
    }
    Some(Decoded { data, rest: vec![] })
}
/// The bytes of a stream that holds no picture.
pub(super) fn bytes(source: &Source<'_>, s: &Stream) -> Option<Vec<u8>> {
    decode(source, s).filter(|d| d.rest.is_empty()).map(|d| d.data)
}

fn field(source: &Source<'_>, settings: &Object, key: &str) -> Option<i64> {
    source.resolve(settings.dict()?.get(key.as_bytes())?).int()
}

fn flate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let &[method, _, ..] = data else { return data.is_empty().then(Vec::new) };
    if method & 0x0f != 8 || limit == 0 {
        return None;
    }
    // A wrong sum at the end does not matter to any reader.
    inflate_raw_with_consumed(&data[2..], limit).ok().map(|d| d.0)
}

fn predicted(source: &Source<'_>, data: Vec<u8>, settings: &Object) -> Option<Vec<u8>> {
    let field = |key, other| field(source, settings, key).unwrap_or(other);
    let kind = field("Predictor", 1);
    if kind < 2 {
        return Some(data);
    }
    let size = |key, other, most| usize::try_from(field(key, other)).ok().filter(|n| (1..=most).contains(n));
    let (colors, bits) = (size("Colors", 1, 64)?, size("BitsPerComponent", 8, 16)?);
    // No row is longer than the data, whatever the settings say.
    let row = (size("Columns", 1, 1 << 24)? * colors * bits).div_ceil(8).min(data.len().max(1));
    let pixel = (colors * bits).div_ceil(8);
    if kind == 2 {
        return tiff(data, row, colors, bits);
    }
    let mut out: Vec<u8> = Vec::with_capacity(data.len());
    let mut above = vec![0; row];
    let mut line = vec![0; row];
    for part in data.chunks(row + 1) {
        let (&filter, given) = part.split_first()?;
        line[..given.len()].copy_from_slice(given);
        line[given.len()..].fill(0);
        for i in 0..row {
            let left = if i >= pixel { line[i - pixel] } else { 0 };
            let corner = if i >= pixel { above[i - pixel] } else { 0 };
            let up = above[i];
            let guess = match filter {
                1 => left,
                2 => up,
                3 => ((u16::from(left) + u16::from(up)) / 2) as u8,
                4 => {
                    let [a, b, c] = [left, up, corner].map(i32::from);
                    let p = a + b - c;
                    let [da, db, dc] = [a, b, c].map(|v| (p - v).abs());
                    if da <= db && da <= dc {
                        left
                    } else if db <= dc {
                        up
                    } else {
                        corner
                    }
                }
                _ => 0,
            };
            line[i] = line[i].wrapping_add(guess);
        }
        out.extend_from_slice(&line[..given.len()]);
        std::mem::swap(&mut above, &mut line);
    }
    Some(out)
}
fn tiff(mut data: Vec<u8>, row: usize, colors: usize, bits: usize) -> Option<Vec<u8>> {
    if bits != 8 {
        return None;
    }
    for line in data.chunks_mut(row) {
        for i in colors..line.len() {
            line[i] = line[i].wrapping_add(line[i - colors]);
        }
    }
    Some(data)
}

/// Codes of 9 to 12 bits, the high bit first. Each string of the table was
/// written before, so its place says what it is.
fn lzw(raw: &[u8], early: bool, limit: usize) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = vec![];
    let mut table: Vec<(usize, usize)> = vec![];
    let mut previous: Option<(usize, usize)> = None;
    let (mut width, mut held, mut pool) = (9u32, 0u32, 0u32);
    let mut input = raw.iter();
    loop {
        while held < width {
            let Some(&b) = input.next() else { return Some(out) };
            pool = pool << 8 | u32::from(b);
            held += 8;
        }
        held -= width;
        let code = (pool >> held) as usize & ((1 << width) - 1);
        match code {
            256 => {
                table.clear();
                (width, previous) = (9, None);
                continue;
            }
            257 => return Some(out),
            _ => (),
        }
        // The new string is the last one and the first byte of this one.
        if let Some((from, length)) = previous
            && table.len() < 4096 - 258
        {
            table.push((from, length + 1));
        }
        let start = out.len();
        if code < 256 {
            out.push(code as u8);
        } else {
            let &(from, length) = table.get(code - 258)?;
            if out.len() + length > limit {
                return None;
            }
            for i in from..from + length {
                out.push(out[i]);
            }
        }
        previous = Some((start, out.len() - start));
        // The table grows with the next code.
        let next = table.len() + 258 + usize::from(early);
        width = if next >= 2048 { 12 } else { (next + 1).next_power_of_two().ilog2().max(9) };
    }
}

fn hex(data: &[u8]) -> Vec<u8> {
    let digits = data.iter().take_while(|b| **b != b'>').filter_map(|&b| (b as char).to_digit(16));
    let digits = digits.collect::<Vec<_>>();
    digits.chunks(2).map(|p| (p[0] << 4 | p.get(1).unwrap_or(&0)) as u8).collect()
}

fn base85(data: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() / 5 * 4);
    let mut group = [0u8; 5];
    let mut n = 0;
    let mut word = |group: &[u8; 5], keep: usize| {
        let v = group.iter().fold(0u32, |v, d| v.wrapping_mul(85).wrapping_add(u32::from(*d)));
        out.extend_from_slice(&v.to_be_bytes()[..keep]);
    };
    for &b in data {
        match b {
            b'~' => break,
            b'z' if n == 0 => word(&[0; 5], 4),
            b'!'..=b'u' => {
                group[n] = b - b'!';
                n += 1;
                if n == 5 {
                    word(&group, 4);
                    n = 0;
                }
            }
            _ if super::object::space(b) => (),
            _ => return None,
        }
    }
    if n > 1 {
        group[n..].fill(84);
        word(&group, n - 1);
    }
    Some(out)
}

fn runs(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = vec![];
    let mut rest = data;
    while let Some((&n, tail)) = rest.split_first() {
        let n = usize::from(n);
        match n {
            128 => break,
            0..128 => {
                let (run, after) = tail.split_at_checked(n + 1)?;
                out.extend_from_slice(run);
                rest = after;
            }
            _ => {
                let (&b, after) = tail.split_first()?;
                out.resize(out.len() + 257 - n, b);
                rest = after;
            }
        }
        if out.len() > limit {
            return None;
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_filters_of_text_read_their_examples() {
        assert_eq!(hex(b"48 65 6C 6c 7>"), b"Hellp");
        assert_eq!(base85(b"87cURD]i,\"Ebo80~>").unwrap(), b"Hello World!");
        assert_eq!(base85(b"z!!~>").unwrap(), [0, 0, 0, 0, 0]);
        assert!(base85(b"\x7f").is_none());
        assert_eq!(runs(&[2, 1, 2, 3, 254, 9, 128, 7], 10).unwrap(), [1, 2, 3, 9, 9, 9]);
        assert!(runs(&[129, 0], 10).is_none() && runs(&[5, 1], 10).is_none());
        // The example of the PDF standard.
        let packed = [0x80, 0x0B, 0x60, 0x50, 0x22, 0x0C, 0x0C, 0x85, 0x01];
        assert_eq!(lzw(&packed, true, 100).unwrap(), [45, 45, 45, 45, 45, 65, 45, 45, 45, 66]);
        assert!(lzw(&[0xff; 9], true, 100).is_none());
    }

    #[test]
    fn wide_codes_start_where_the_setting_says() {
        // A writer of literals alone, with a full table.
        for early in [true, false] {
            let text = (0..3000u32).map(|n| (n * 7 % 251) as u8).collect::<Vec<_>>();
            let (mut bits, mut held, mut out) = (0u64, 0, vec![]);
            let mut put = |code: u64, width: u32| {
                bits = bits << width | code;
                held += width;
                while held >= 8 {
                    held -= 8;
                    out.push((bits >> held) as u8);
                }
            };
            put(256, 9);
            for (n, &b) in text.iter().enumerate() {
                let next = n + 258 - usize::from(n > 0) + usize::from(early);
                let width = [(511, 9), (1023, 10), (2047, 11)].iter().find(|w| next <= w.0).map_or(12, |w| w.1);
                put(b.into(), width);
            }
            put(257, 12);
            put(0, 8);
            assert_eq!(lzw(&out, early, 5000).unwrap(), text, "{early}");
        }
    }
}
