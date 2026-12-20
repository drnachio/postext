use super::super::{PVDT_FLAG_CHECKSUM, take_delta, take_uint, vdt_verify_frame, zigzag_decode};
use super::*;
use std::{borrow::Cow, collections::HashSet};
mod owned;
pub use owned::OwnedFrame;
use owned::{Span, Strings};

// Addresses preserve the running delta across nonadjacent arrays.
// All three streams together are shorter than the u32 payload limit.
#[derive(Clone, Copy, Debug, Default)]
struct Address {
    tree: u32,
    number: u32,
    delta: u32,
    previous: i32,
}
#[derive(Clone, Default, Debug)]
struct Index {
    fields: Vec<(usize, Address)>,
    pages: Vec<Address>,
    blocks: Vec<Address>,
}
#[derive(Debug)]
struct Pools<'a> {
    info: Info,
    strings: Strings<'a>,
    numbers: &'a [u8],
    deltas: &'a [u8],
    tree: &'a [u8],
}

fn storage<T>(n: usize) -> Result<Vec<T>> {
    let mut v = Vec::new();
    v.try_reserve_exact(n).map_err(|_| Error::Limit("allocation"))?;
    Ok(v)
}

fn take<'a>(input: &'a [u8], at: &mut usize, n: usize) -> Result<&'a [u8]> {
    let end = at.checked_add(n).ok_or(Error::Malformed)?;
    let value = input.get(*at..end).ok_or(Error::Malformed)?;
    *at = end;
    Ok(value)
}

impl<'a> Pools<'a> {
    fn open(input: &'a [u8], limits: Limits, mut spans: Option<&mut Vec<Span>>) -> Result<Self> {
        if input.len() > limits.bytes {
            return Err(Error::Limit("frame bytes"));
        }
        if input.len() < DATA || !vdt_verify_frame(input) {
            return Err(Error::Frame);
        }
        let directory = |at: usize| u32::from_le_bytes(input[at..at + 4].try_into().unwrap()) as usize;
        let info = Info {
            version: PVDT_VERSION,
            bytes: input.len(),
            checksum: u16::from_le_bytes([input[6], input[7]]) & PVDT_FLAG_CHECKSUM != 0,
            strings: directory(20),
            floats: directory(28),
            delta_integers: directory(32),
        };
        if info.strings > limits.strings {
            return Err(Error::Limit("string table"));
        }
        if info.delta_integers > limits.values {
            return Err(Error::Limit("dense integers"));
        }
        let mut offset = DATA;
        let text = take(input, &mut offset, directory(24))?;
        let numbers = take(input, &mut offset, info.floats.checked_mul(8).ok_or(Error::Sections)?)?;
        let deltas = take(input, &mut offset, directory(36))?;
        let tree = &input[offset..];
        if info.strings > text.len() || info.delta_integers > deltas.len() || tree.is_empty() {
            return Err(Error::Sections);
        }
        let mut strings = storage(info.strings)?;
        if let Some(spans) = &mut spans {
            spans.try_reserve_exact(info.strings).map_err(|_| Error::Limit("string table"))?;
        }
        let mut unique = HashSet::new();
        unique.try_reserve(info.strings).map_err(|_| Error::Limit("string table"))?;
        let mut pos = 0;
        for _ in 0..info.strings {
            let n = take_uint(text, &mut pos).ok_or(Error::StringTable)? as usize;
            let start = pos as u32;
            let s = std::str::from_utf8(take(text, &mut pos, n)?).map_err(|_| Error::StringTable)?;
            if !unique.insert(s) {
                return Err(Error::StringTable);
            }
            if let Some(spans) = &mut spans {
                spans.push(start..pos as u32);
            }
            strings.push(s);
        }
        if pos != text.len() {
            return Err(Error::Sections);
        }
        Ok(Self { info, strings: Strings::Borrowed(strings), numbers, deltas, tree })
    }
}

/// A validated archive with direct access to the top-level page and
/// block arrays. The directory, strings and item offsets are indexed
/// on open. The remaining pools stay in the original byte slice.
#[derive(Debug)]
pub struct Frame<'a> {
    pools: Pools<'a>,
    index: Cow<'a, Index>,
    limits: Limits,
}

impl<'a> Frame<'a> {
    /// Validate the complete payload with default budgets.
    pub fn open(bytes: &'a [u8]) -> Result<Self> {
        Self::open_with_limits(bytes, Limits::default())
    }
    /// Validate and index without materializing the object tree.
    pub fn open_with_limits(bytes: &'a [u8], limits: Limits) -> Result<Self> {
        Self::open_recording(bytes, limits, None)
    }
    fn open_recording(bytes: &'a [u8], limits: Limits, spans: Option<&mut Vec<Span>>) -> Result<Self> {
        let pools = Pools::open(bytes, limits, spans)?;
        let mut index = Index::default();
        Walk::new(&pools, limits, Address::default()).whole::<false>(Some(&mut index), &mut Value::Undefined)?;
        Ok(Self { pools, index: Cow::Owned(index), limits })
    }
    /// Counts from the validated section directory.
    pub fn info(&self) -> Info {
        self.pools.info
    }
    /// Number of entries in the top-level pages array.
    pub fn page_count(&self) -> usize {
        self.index.pages.len()
    }
    /// Number of entries in the top-level blocks array.
    pub fn block_count(&self) -> usize {
        self.index.blocks.len()
    }
    /// Materialize a single page in array order. The page's block
    /// references remain indexes into this same frame.
    pub fn page(&self, n: usize) -> Result<Option<Value<'a>>> {
        self.index.pages.get(n).map(|p| self.at(*p)).transpose()
    }
    /// Materialize a single block in array order.
    pub fn block(&self, n: usize) -> Result<Option<Value<'a>>> {
        self.index.blocks.get(n).map(|p| self.at(*p)).transpose()
    }
    /// Check for top-level pages and blocks arrays without expanding
    /// either one. Individual entries may still be application-specific.
    pub fn has_document_arrays(&self) -> bool {
        ["pages", "blocks"]
            .iter()
            .all(|key| self.field_address(key).is_some_and(|a| self.pools.tree.get(a.tree as usize) == Some(&ARRAY)))
    }
    fn field_address(&self, name: &str) -> Option<Address> {
        self.index.fields.iter().find(|(k, _)| self.pools.strings.get(*k) == Some(name)).map(|(_, a)| *a)
    }
    /// Materialize one top-level field, including extensions.
    pub fn field(&self, name: &str) -> Result<Option<Value<'a>>> {
        self.field_address(name).map(|a| self.at(a)).transpose()
    }
    /// Materialize the complete tree, retaining borrowed string and byte slices.
    pub fn root(&self) -> Result<Value<'a>> {
        self.at(Address::default())
    }
    /// Reuse existing vectors to read a different page from this frame.
    /// Returns false and sets the output to undefined for an absent page.
    /// On a budget error the output is also reset.
    pub fn page_into(&self, n: usize, out: &mut Value<'a>) -> Result<bool> {
        self.read_into(self.index.pages.get(n), out)
    }
    /// Reuse an existing block's vectors. See [Frame::page_into].
    pub fn block_into(&self, n: usize, out: &mut Value<'a>) -> Result<bool> {
        self.read_into(self.index.blocks.get(n), out)
    }
    fn read_into(&self, addr: Option<&Address>, out: &mut Value<'a>) -> Result<bool> {
        let Some(&address) = addr else {
            *out = Value::Undefined;
            return Ok(false);
        };
        let result = Walk::new(&self.pools, self.limits, address).value::<true>(0, None, out);
        if result.is_err() {
            *out = Value::Undefined;
        }
        result.map(|_| true)
    }
    fn at(&self, addr: Address) -> Result<Value<'a>> {
        let mut v = Value::Undefined;
        self.read_into(Some(&addr), &mut v)?;
        Ok(v)
    }
}

/// Decode one entire value with default limits, without building page indexes.
pub fn decode(bytes: &[u8]) -> Result<Value<'_>> {
    decode_with_limits(bytes, Limits::default())
}

/// Decode the complete frame within the given budgets.
pub fn decode_with_limits(bytes: &[u8], limits: Limits) -> Result<Value<'_>> {
    let mut value = Value::Undefined;
    decode_into(bytes, &mut value, limits)?;
    Ok(value)
}

/// Replace a value, reusing vectors in matching arrays and objects. Both
/// the prior and the new byte slices must outlive the borrowed values.
/// Every input is verified independently. On any failure the destination
/// is reset to [Value::Undefined] and no partial object is observable.
pub fn decode_into<'a>(bytes: &'a [u8], out: &mut Value<'a>, limits: Limits) -> Result<()> {
    let result = Pools::open(bytes, limits, None)
        .and_then(|pools| Walk::new(&pools, limits, Address::default()).whole::<true>(None, out));
    if result.is_err() {
        *out = Value::Undefined;
    }
    result
}

struct Walk<'s, 'a> {
    pools: &'s Pools<'a>,
    limits: Limits,
    pos: usize,
    number: usize,
    delta: usize,
    previous: i32,
    integers: usize,
    keys: Option<Keys>,
    index: Option<&'s mut Index>,
}

impl<'s, 'a> Walk<'s, 'a> {
    fn new(pools: &'s Pools<'a>, limits: Limits, at: Address) -> Self {
        Self {
            pools,
            limits,
            pos: at.tree as usize,
            number: at.number as usize,
            delta: at.delta as usize,
            previous: at.previous,
            integers: 0,
            keys: None,
            index: None,
        }
    }

    fn whole<const KEEP: bool>(mut self, index: Option<&'s mut Index>, out: &mut Value<'a>) -> Result<()> {
        self.index = index;
        let mut owner = storage(self.pools.info.strings)?;
        owner.resize(self.pools.info.strings, 0);
        self.keys = Some(Keys { owner, ..Keys::default() });
        self.value::<KEEP>(0, None, out)?;
        if self.pos != self.pools.tree.len()
            || self.number != self.pools.numbers.len()
            || self.delta != self.pools.deltas.len()
            || self.integers != self.pools.info.delta_integers
        {
            return Err(Error::Sections);
        }
        Ok(())
    }
    fn address(&self) -> Address {
        Address { tree: self.pos as u32, number: self.number as u32, delta: self.delta as u32, previous: self.previous }
    }
    fn reserve<T>(&mut self, out: &mut Vec<T>, n: usize) -> Result<()> {
        let bytes = n.checked_mul(size_of::<T>()).ok_or(Error::Limit("values"))?;
        self.limits.materialized_bytes =
            self.limits.materialized_bytes.checked_sub(bytes).ok_or(Error::Limit("materialized bytes"))?;
        out.try_reserve_exact(n.saturating_sub(out.len())).map_err(|_| Error::Limit("allocation"))
    }
    fn charge(&mut self, n: usize) -> Result<()> {
        self.limits.values = self.limits.values.checked_sub(n).ok_or(Error::Limit("values"))?;
        Ok(())
    }
    fn uint(&mut self) -> Result<u32> {
        take_uint(self.pools.tree, &mut self.pos).ok_or(Error::Malformed)
    }
    fn text(&mut self) -> Result<(usize, &'a str)> {
        let i = self.uint()? as usize;
        Ok((i, self.pools.strings.get(i).ok_or(Error::StringTable)?))
    }
    fn float(&mut self) -> Result<f64> {
        let b = take(self.pools.numbers, &mut self.number, 8)?;
        Ok(f64::from_le_bytes(b.try_into().unwrap()))
    }

    // The scan and the full decoder must accept exactly the same opcodes.
    // KEEP=false validates values and builds the offset index only.
    fn value<const KEEP: bool>(&mut self, depth: usize, field: Option<&str>, slot: &mut Value<'a>) -> Result<()> {
        if depth > self.limits.depth.min(MAX_DEPTH) {
            return Err(Error::Limit("depth"));
        }
        self.charge(1)?;
        let tag = *self.pools.tree.get(self.pos).ok_or(Error::Malformed)?;
        self.pos += 1;
        let value = match tag {
            NULL => Value::Null,
            UNDEFINED => Value::Undefined,
            FALSE | TRUE => Value::Bool(tag == TRUE),
            SMALL => Value::Number(zigzag_decode(self.uint()?) as f64),
            FLOAT => Value::Number(self.float()?),
            STRING => Value::String(self.text()?.1),
            BYTES => {
                let n = self.uint()? as usize;
                Value::Bytes(take(self.pools.tree, &mut self.pos, n)?)
            }
            BOUNDS => {
                self.charge(4)?;
                Value::Bounds([self.float()?, self.float()?, self.float()?, self.float()?])
            }
            INTEGERS => {
                let n = self.uint()? as usize;
                self.charge(n)?;
                if n > self.pools.deltas.len() - self.delta || n > self.pools.info.delta_integers - self.integers {
                    return Err(Error::Sections);
                }
                self.integers += n;
                let mut out = if let Value::Integers(items) = slot { std::mem::take(items) } else { Vec::new() };
                if KEEP {
                    out.clear();
                    self.reserve(&mut out, n)?;
                }
                for _ in 0..n {
                    let x =
                        take_delta(self.pools.deltas, &mut self.delta, &mut self.previous).ok_or(Error::Malformed)?;
                    if KEEP {
                        out.push(x)
                    }
                }
                Value::Integers(out)
            }
            ARRAY => self.array::<KEEP>(depth, field, slot)?,
            OBJECT => self.object::<KEEP>(depth, slot)?,
            _ => return Err(Error::Malformed),
        };
        if KEEP {
            *slot = value;
        }
        Ok(())
    }

    fn members(&mut self, minimum: usize) -> Result<usize> {
        let n = self.uint()? as usize;
        if n > self.limits.values {
            return Err(Error::Limit("values"));
        }
        if n > (self.pools.tree.len() - self.pos) / minimum {
            return Err(Error::Malformed);
        }
        Ok(n)
    }

    fn array<const KEEP: bool>(
        &mut self,
        depth: usize,
        field: Option<&str>,
        slot: &mut Value<'a>,
    ) -> Result<Value<'a>> {
        let n = self.members(1)?;
        let mut out = if let Value::Array(items) = slot { std::mem::take(items) } else { Vec::new() };
        if KEEP {
            self.reserve(&mut out, n)?;
            out.resize(n, Value::Undefined);
        }
        let mut slots = out.iter_mut();
        let mut ignored = Value::Undefined;
        let indexed = !KEEP && depth == 1 && matches!(field, Some("pages" | "blocks"));
        let mut entries = if indexed { storage(n)? } else { Vec::new() };
        for _ in 0..n {
            if indexed {
                entries.push(self.address());
            }
            self.value::<KEEP>(depth + 1, None, slots.next().unwrap_or(&mut ignored))?;
        }
        if indexed && let Some(index) = &mut self.index {
            if field == Some("pages") { index.pages = entries } else { index.blocks = entries }
        }
        Ok(Value::Array(out))
    }

    fn object<const KEEP: bool>(&mut self, depth: usize, slot: &mut Value<'a>) -> Result<Value<'a>> {
        let token = self.pos as u32;
        let n = self.members(2)?;
        if n > self.pools.info.strings {
            return Err(Error::DuplicateKey);
        }
        let mut out = if let Value::Object(items) = slot { std::mem::take(items) } else { Vec::new() };
        if KEEP {
            self.reserve(&mut out, n)?;
            out.resize(n, ("", Value::Undefined));
        }
        let mut slots = out.iter_mut();
        let mut ignored = Value::Undefined;
        let trail = self.keys.as_ref().map_or(0, |keys| keys.trail.len());
        for _ in 0..n {
            let (id, key) = self.text()?;
            if let Some(keys) = &mut self.keys {
                keys.insert(id, token)?;
            }
            if !KEEP && depth == 0 {
                let location = self.address();
                if let Some(index) = &mut self.index {
                    index.fields.push((id, location))
                }
            }
            let child = if let Some((name, slot)) = slots.next() {
                *name = key;
                slot
            } else {
                &mut ignored
            };
            self.value::<KEEP>(depth + 1, Some(key), child)?;
        }
        if let Some(keys) = &mut self.keys {
            keys.restore(trail);
        }
        Ok(Value::Object(out))
    }
}
