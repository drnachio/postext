use super::super::{PVDT_FLAG_CHECKSUM, PVDT_MAGIC, put_delta, put_uint, vdt_fnv1a64, zigzag_encode};
use super::*;
use std::{borrow::Borrow, collections::HashMap, hash::Hash};

/// Encode an ordered value into a transferable, checksummed PVDT v1 frame.
/// Arrays of four or more i32s and exact x/y/width/height records select
/// the same specialized opcodes as the 1.x writer.
pub fn encode(value: &Value<'_>) -> Result<Vec<u8>> {
    encode_source(value)
}

/// Encode an ordered tree in its original representation. Strings remain
/// borrowed for the lifetime of the call.
pub fn encode_source<V: ValueSource>(value: &V) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    Encoder::default().write_source(value, &mut out)?;
    Ok(out)
}

/// Encode a document whose final property is an array named `pages`.
/// The preceding fields must not include `pages`. Each page record is consumed
/// and released before the next, with one shared string table and delta
/// stream. The iterator must yield exactly its declared length of objects.
pub fn encode_pages<V: ValueSource>(
    fields: &[(V::Key, V)],
    pages: impl ExactSizeIterator<Item = V>,
) -> Result<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf = Encoder::default();
    // Only the distinct symbols live longer than their page.
    let mut writer: Writer<'_, Box<str>> = buf.start(&mut out);
    if fields.iter().any(|(key, _)| key.as_ref() == "pages") {
        return Err(Error::DuplicateKey);
    }
    writer.count(OBJECT, fields.len().checked_add(1).ok_or(Error::Limit("fields"))?)?;
    writer.fields(fields, 0)?;
    let id = writer.string("pages")?;
    put_uint(&mut writer.buf.tree, id);
    let mut remaining = pages.len();
    writer.count(ARRAY, remaining)?;
    for page in pages {
        if !matches!(page.view(), ValueRef::Object(_)) {
            return Err(Error::Malformed);
        }
        remaining = remaining.checked_sub(1).ok_or(Error::Malformed)?;
        writer.value(&page, 2)?;
    }
    if remaining != 0 {
        return Err(Error::Malformed);
    }
    writer.finish()?;
    Ok(out)
}

/// Encode using a caller-owned output allocation. On error the output is
/// empty. The writer emits array-index keys first in JavaScript enumeration
/// order, followed by the other string keys in their original order.
pub fn encode_into(value: &Value<'_>, out: &mut Vec<u8>) -> Result<()> {
    Encoder::default().write(value, out)
}

/// Reusable storage for the numeric and tree streams. This never borrows
/// a previous document. Keep one per worker and use [Encoder::write]
/// for successive frames. Drop it to release the scratch capacity.
#[derive(Default)]
pub struct Encoder {
    numbers: Vec<u8>,
    deltas: Vec<u8>,
    tree: Vec<u8>,
    keys: Keys,
    strings: usize,
}

impl Encoder {
    /// Write a complete checksummed frame into caller-owned storage.
    /// On failure the output is empty. An error does not poison the encoder.
    pub fn write(&mut self, value: &Value<'_>, out: &mut Vec<u8>) -> Result<()> {
        self.write_source(value, out)
    }
    fn start<'o, K>(&'o mut self, out: &'o mut Vec<u8>) -> Writer<'o, K> {
        self.numbers.clear();
        self.deltas.clear();
        self.tree.clear();
        self.keys.owner.clear();
        self.keys.trail.clear();
        out.clear();
        out.resize(DATA, 0);
        Writer { symbols: HashMap::with_capacity(self.strings), out, buf: self, integers: 0, previous: 0 }
    }
    fn write_source<V: ValueSource>(&mut self, value: &V, out: &mut Vec<u8>) -> Result<()> {
        let mut writer: Writer<'_, &str> = self.start(out);
        let result = writer.value(value, 0).and_then(|_| writer.finish());
        if result.is_err() {
            out.clear()
        }
        result
    }
}

fn size(n: usize) -> Result<u32> {
    n.try_into().map_err(|_| Error::Limit("v1 length"))
}

fn extend(buf: &mut Vec<u8>, bytes: &[u8]) -> Result<()> {
    if bytes.len() > (u32::MAX as usize).saturating_sub(buf.len()) {
        return Err(Error::Limit("v1 length"));
    }
    buf.try_reserve(bytes.len()).map_err(|_| Error::Limit("output"))?;
    buf.extend_from_slice(bytes);
    Ok(())
}

struct Writer<'o, K> {
    // Place the header and interned strings directly in the final buffer.
    out: &'o mut Vec<u8>,
    symbols: HashMap<K, u32>,
    buf: &'o mut Encoder,
    integers: usize,
    previous: i32,
}

// JavaScript reserves 2^32 - 1 as a non-index. Only canonical decimal
// spellings are indexes. In particular neither "01" nor "-0" is one.
fn key_order(s: &str) -> u32 {
    if s.len() > 10 || (s.len() > 1 && s.starts_with('0')) || !s.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return u32::MAX;
    }
    s.parse().unwrap_or(u32::MAX)
}

fn integer<V: ValueSource>(value: &V) -> Option<i32> {
    let ValueRef::Number(n) = value.view() else { return None };
    (n.to_bits() != (-0f64).to_bits() && n as i32 as f64 == n).then_some(n as i32)
}

fn bounds<V: ValueSource>(fields: &[(V::Key, V)]) -> Option<[f64; 4]> {
    let [(a, x), (b, y), (c, w), (d, h)] = fields else { return None };
    if [a.as_ref(), b.as_ref(), c.as_ref(), d.as_ref()] != ["x", "y", "width", "height"] {
        return None;
    }
    use ValueRef::Number;
    let (Number(x), Number(y), Number(w), Number(h)) = (x.view(), y.view(), w.view(), h.view()) else {
        return None;
    };
    Some([x, y, w, h])
}

impl<K: Eq + Hash + Borrow<str>> Writer<'_, K> {
    fn string<'v>(&mut self, s: &'v str) -> Result<u32>
    where
        K: From<&'v str>,
    {
        if let Some(&id) = self.symbols.get(s) {
            return Ok(id);
        }
        let id = size(self.symbols.len())?;
        put_uint(self.out, size(s.len())?);
        extend(self.out, s.as_bytes())?;
        self.symbols.insert(s.into(), id);
        self.buf.keys.owner.push(0);
        Ok(id)
    }
    fn count(&mut self, tag: u8, n: usize) -> Result<()> {
        self.buf.tree.push(tag);
        put_uint(&mut self.buf.tree, size(n)?);
        Ok(())
    }
    fn number(&mut self, n: f64) {
        if (-1073741824.0..=1073741823.0).contains(&n) && n as i32 as f64 == n && n.to_bits() != (-0f64).to_bits() {
            self.buf.tree.push(SMALL);
            put_uint(&mut self.buf.tree, zigzag_encode(n as i32))
        } else {
            self.buf.tree.push(FLOAT);
            self.buf.numbers.extend_from_slice(&n.to_le_bytes())
        }
    }
    fn bounds(&mut self, b: [f64; 4]) {
        self.buf.tree.push(BOUNDS);
        for n in b {
            self.buf.numbers.extend_from_slice(&n.to_le_bytes())
        }
    }
    fn integers(&mut self, n: usize, items: impl Iterator<Item = Option<i32>>) -> Result<()> {
        self.count(INTEGERS, n)?;
        self.integers = self.integers.checked_add(n).ok_or(Error::Limit("dense integers"))?;
        for i in items {
            put_delta(&mut self.buf.deltas, &mut self.previous, i.ok_or(Error::Malformed)?);
        }
        Ok(())
    }
    fn value<'v, V: ValueSource>(&mut self, v: &'v V, depth: usize) -> Result<()>
    where
        K: From<&'v str>,
    {
        if depth > MAX_DEPTH {
            return Err(Error::Limit("depth"));
        }
        match v.view() {
            ValueRef::Null => self.buf.tree.push(NULL),
            ValueRef::Undefined => self.buf.tree.push(UNDEFINED),
            ValueRef::Bool(v) => self.buf.tree.push(if v { TRUE } else { FALSE }),
            ValueRef::Number(n) => self.number(n),
            ValueRef::String(s) => {
                let id = self.string(s)?;
                self.count(STRING, id as usize)?;
            }
            ValueRef::Bytes(bytes) => {
                self.count(BYTES, bytes.len())?;
                extend(&mut self.buf.tree, bytes)?;
            }
            ValueRef::Bounds(b) => self.bounds(b),
            ValueRef::Integers(items) if items.len() >= 4 => {
                self.integers(items.len(), items.iter().copied().map(Some))?
            }
            ValueRef::Integers(items) => {
                self.count(ARRAY, items.len())?;
                for &n in items {
                    self.number(n as f64)
                }
            }
            ValueRef::Array(items) if items.len() >= 4 && items.iter().all(|v| integer(v).is_some()) => {
                self.integers(items.len(), items.iter().map(integer))?;
            }
            ValueRef::Array(items) => {
                self.count(ARRAY, items.len())?;
                for child in items {
                    self.value(child, depth + 1)?
                }
            }
            ValueRef::Object(fields) => {
                if let Some(b) = bounds(fields) {
                    self.bounds(b)
                } else {
                    self.count(OBJECT, fields.len())?;
                    self.fields(fields, depth)?;
                }
            }
        }
        Ok(())
    }
    fn fields<'v, V: ValueSource>(&mut self, fields: &'v [(V::Key, V)], depth: usize) -> Result<()>
    where
        K: From<&'v str>,
    {
        if fields.iter().map(|(key, _)| key_order(key.as_ref())).is_sorted() {
            self.object(fields.iter(), depth)
        } else {
            let mut sorted: Vec<_> = fields.iter().collect();
            sorted.sort_by_key(|(key, _)| key_order(key.as_ref()));
            self.object(sorted, depth)
        }
    }
    fn object<'v, V: ValueSource + 'v>(
        &mut self,
        items: impl IntoIterator<Item = &'v (V::Key, V)>,
        depth: usize,
    ) -> Result<()>
    where
        K: From<&'v str>,
    {
        let token = size(self.buf.tree.len())?;
        let start = self.buf.keys.trail.len();
        for (k, v) in items {
            let i = self.string(k.as_ref())?;
            self.buf.keys.insert(i as usize, token)?;
            put_uint(&mut self.buf.tree, i);
            self.value(v, depth + 1)?;
        }
        self.buf.keys.restore(start);
        Ok(())
    }
    fn finish(self) -> Result<()> {
        self.buf.strings = self.symbols.len();
        let directory = [
            self.symbols.len(),
            self.out.len() - DATA,
            self.buf.numbers.len() / 8,
            self.integers,
            self.buf.deltas.len(),
        ];
        for (n, item) in directory.into_iter().enumerate() {
            let at = PVDT_HEADER_LEN + 4 * n;
            self.out[at..at + 4].copy_from_slice(&size(item)?.to_le_bytes());
        }
        drop(self.symbols);
        let streams = [&self.buf.numbers, &self.buf.deltas, &self.buf.tree];
        let length =
            streams.iter().try_fold(self.out.len(), |a, b| a.checked_add(b.len())).ok_or(Error::Limit("v1 length"))?;
        size(length)?;
        self.out.try_reserve_exact(length - self.out.len()).map_err(|_| Error::Limit("output"))?;
        for bytes in streams {
            extend(self.out, bytes)?;
        }
        let length = size(self.out.len() - PVDT_HEADER_LEN)?;
        self.out[0..4].copy_from_slice(&PVDT_MAGIC);
        self.out[4..6].copy_from_slice(&PVDT_VERSION.to_le_bytes());
        self.out[6..8].copy_from_slice(&PVDT_FLAG_CHECKSUM.to_le_bytes());
        self.out[16..20].copy_from_slice(&length.to_le_bytes());
        let hash = vdt_fnv1a64(&self.out[16..]);
        self.out[8..16].copy_from_slice(&hash.to_le_bytes());
        Ok(())
    }
}
