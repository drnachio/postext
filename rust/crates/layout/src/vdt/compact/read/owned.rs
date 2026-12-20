//! An owned index carries only relative offsets between requests.
//! Reborrowing the archive never copies the bytes or the index.
use super::{Cow, DATA, Frame, Index, Info, Limits, Pools, Result};
use std::{ops::Range, sync::OnceLock};

// The complete string section has a u32 byte length in the frame.
pub(super) type Span = Range<u32>;
#[derive(Debug)]
pub(super) enum Strings<'a> {
    Borrowed(Vec<&'a str>),
    Indexed(&'a [u8], &'a [Span]),
}

impl<'a> Strings<'a> {
    pub(super) fn get(&self, i: usize) -> Option<&'a str> {
        match self {
            Self::Borrowed(values) => values.get(i).copied(),
            Self::Indexed(text, spans) => {
                let r = spans.get(i)?;
                std::str::from_utf8(text.get(r.start as usize..r.end as usize)?).ok()
            }
        }
    }
}

/// A validated archive that owns its input, suitable for a long-lived
/// viewer or a language binding with a temporary request buffer. Use
/// [OwnedFrame::view] for the same queries as a borrowed [Frame].
#[derive(Debug)]
pub struct OwnedFrame {
    bytes: Vec<u8>,
    spans: Vec<Span>,
    numbers: usize,
    deltas: usize,
    tree: usize,
    index: Index,
    limits: Limits,
    info: Info,
    // None inside a successful result means the input is already canonical.
    canonical: OnceLock<Result<Option<Vec<u8>>>>,
}

impl OwnedFrame {
    /// Move a complete input buffer into an immutable archive.
    pub fn open(bytes: Vec<u8>) -> Result<Self> {
        Self::open_with_limits(bytes, Limits::default())
    }
    /// Validate and index the buffer, retaining the read budgets.
    pub fn open_with_limits(bytes: Vec<u8>, limits: Limits) -> Result<Self> {
        let mut spans = Vec::new();
        let frame = Frame::open_recording(&bytes, limits, Some(&mut spans))?;
        let info = frame.info();
        let tree = bytes.len() - frame.pools.tree.len();
        let deltas = tree - frame.pools.deltas.len();
        let numbers = deltas - frame.pools.numbers.len();
        let index = frame.index.into_owned();
        Ok(Self { bytes, spans, numbers, deltas, tree, index, limits, info, canonical: OnceLock::new() })
    }
    /// Borrow the validated directory and its original streams in constant
    /// time. Values can outlive this view while the owner stays alive.
    pub fn view(&self) -> Frame<'_> {
        let pools = Pools {
            info: self.info,
            strings: Strings::Indexed(&self.bytes[DATA..self.numbers], &self.spans),
            numbers: &self.bytes[self.numbers..self.deltas],
            deltas: &self.bytes[self.deltas..self.tree],
            tree: &self.bytes[self.tree..],
        };
        Frame { pools, index: Cow::Borrowed(&self.index), limits: self.limits }
    }
    /// Get checksummed v1 bytes. The first call uses the full decoder and
    /// encoder under this archive's budgets. It remembers the result,
    /// including any error, until the owner is dropped. A canonical input
    /// shares its original allocation. A different encoding keeps a separate
    /// buffer. Page and block queries never initialize this cache.
    pub fn canonical_bytes(&self) -> Result<&[u8]> {
        match self.canonical.get_or_init(|| {
            let rebuilt = super::super::encode(&self.view().root()?)?;
            if rebuilt.len() > self.limits.bytes {
                return Err(super::Error::Limit("frame bytes"));
            }
            Ok((rebuilt != self.bytes).then_some(rebuilt))
        }) {
            Ok(None) => Ok(&self.bytes),
            Ok(Some(bytes)) => Ok(bytes),
            Err(error) => Err(*error),
        }
    }
    /// Discard the directory and recover the original, unmodified buffer.
    pub fn into_bytes(self) -> Vec<u8> {
        self.bytes
    }
}
