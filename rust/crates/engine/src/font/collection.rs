//! Checked, in-memory access to a single collection face. Shared tables
//! are referenced until the caller requests a standalone face.
use crate::{Error, Result};
use std::collections::BTreeMap;

pub(crate) type Tables<'a> = BTreeMap<[u8; 4], &'a [u8]>;
fn invalid() -> Error {
    Error::InvalidFont("malformed sfnt directory or table".into())
}

/// OpenType checksums use wrapping big-endian words, including padding.
pub(crate) fn checksum(src: &[u8]) -> u32 {
    src.as_chunks::<4>().0.iter().fold(0u32, |v, word| v.wrapping_add(u32::from_be_bytes(*word)))
}

pub(crate) fn assemble(
    version: [u8; 4],
    tables: &Tables<'_>,
    limit: usize,
    label: &'static str,
    mut modify: impl FnMut([u8; 4], &mut [u8]),
) -> Result<Vec<u8>> {
    let count = tables.len();
    if !(1..=4095).contains(&count) {
        return Err(invalid());
    }
    let mut offset = 12 + count * 16;
    let size = tables
        .values()
        .try_fold(offset, |n, bytes| n.checked_add(bytes.len().next_multiple_of(4)))
        .ok_or_else(invalid)?;
    if size > crate::font::MAX_FACE_BYTES || size > limit {
        return Err(Error::Limit(label));
    }
    let mut out = Vec::new();
    out.try_reserve_exact(size).map_err(|_| Error::Limit(label))?;
    out.resize(size, 0);
    out[..4].copy_from_slice(&version);
    let selector = count.ilog2() as u16;
    let search = 16u16 << selector;
    for (pair, num) in
        out[4..12].as_chunks_mut::<2>().0.iter_mut().zip([count as u16, search, selector, count as u16 * 16 - search])
    {
        pair.copy_from_slice(&num.to_be_bytes());
    }
    let mut adjustment = None;
    for (i, (&name, &original)) in tables.iter().enumerate() {
        let next = offset + original.len().next_multiple_of(4);
        let data = &mut out[offset..next];
        data[..original.len()].copy_from_slice(original);
        modify(name, &mut data[..original.len()]);
        if &name == b"head" && original.len() >= 12 {
            data[8..12].fill(0);
            adjustment = Some(offset + 8);
        }
        let sum = checksum(data);
        let r = 12 + i * 16;
        out[r..r + 4].copy_from_slice(&name);
        out[r + 4..r + 8].copy_from_slice(&sum.to_be_bytes());
        out[r + 8..r + 12].copy_from_slice(&(offset as u32).to_be_bytes());
        out[r + 12..r + 16].copy_from_slice(&(original.len() as u32).to_be_bytes());
        offset = next;
    }
    let at = adjustment.ok_or_else(invalid)?;
    let delta = 0xb1b0afbau32.wrapping_sub(checksum(&out));
    out[at..at + 4].copy_from_slice(&delta.to_be_bytes());
    Ok(out)
}

fn number(word: &[u8]) -> usize {
    u32::from_be_bytes(word[..4].try_into().unwrap()) as usize
}

/// An sfnt directory uses offsets relative to the beginning of the file,
/// including for collections whose directories start at a nonzero offset.
pub(crate) struct Directory<'a> {
    version: [u8; 4],
    records: &'a [[u8; 16]],
    bytes: &'a [u8],
}
impl<'a> Directory<'a> {
    pub(crate) fn read(bytes: &'a [u8], at: usize) -> Option<Self> {
        let dir = bytes.get(at..)?;
        let header = dir.get(..12)?;
        let version = header[..4].try_into().ok()?;
        let n = usize::from(u16::from_be_bytes([header[4], header[5]]));
        let records = dir[12..].as_chunks::<16>().0.get(..n)?;
        Some(Self { version, records, bytes })
    }
    pub(crate) fn entries(&self) -> impl Iterator<Item = ([u8; 4], Option<&'a [u8]>)> + '_ {
        self.records.iter().map(|record| {
            let tag = record[..4].try_into().unwrap();
            let at = number(&record[8..]);
            let len = number(&record[12..]);
            (tag, self.bytes.get(at..).and_then(|b| b.get(..len)))
        })
    }
}

/// A borrowed TrueType or OpenType collection. Access by original face
/// index even when a sibling is corrupt. Registration can instead use
/// [super::FontDescriptor::index] with the original bytes. Extraction
/// alone does not grant permission to embed or redistribute a font.
#[derive(Clone, Copy, Debug)]
pub struct FontCollection<'a> {
    bytes: &'a [u8],
    offsets: &'a [[u8; 4]],
}
impl<'a> FontCollection<'a> {
    /// Validate the collection header without allocating or reading tables.
    pub fn parse(bytes: &'a [u8]) -> Result<Self> {
        let offsets = bytes
            .get(12..)
            .filter(|_| bytes.starts_with(b"ttcf"))
            .and_then(|s| s.as_chunks::<4>().0.get(..number(&bytes[8..])))
            .filter(|s| !s.is_empty())
            .ok_or_else(invalid)?;
        Ok(Self { bytes, offsets })
    }
    /// Number of original slots, including any malformed faces.
    pub fn len(&self) -> usize {
        self.offsets.len()
    }
    /// Empty collections are rejected by [Self::parse].
    pub fn is_empty(&self) -> bool {
        self.offsets.is_empty()
    }
    /// Rebuild one standalone sfnt, omitting obsolete signatures and
    /// retaining all other tables, original names and embedding permissions.
    pub fn face(&self, index: usize) -> Result<Vec<u8>> {
        self.face_with_limit(index, super::MAX_FACE_BYTES)
    }
    /// Extract under a caller-supplied byte budget and the engine's face
    /// limit. The directory and each padded table count toward the budget.
    pub fn face_with_limit(&self, index: usize, limit: usize) -> Result<Vec<u8>> {
        let at = number(self.offsets.get(index).ok_or_else(invalid)?);
        let dir = Directory::read(self.bytes, at).ok_or_else(invalid)?;
        if !matches!(&dir.version, b"OTTO" | b"true" | b"\x00\x01\x00\x00") || dir.records.len() > 4096 {
            return Err(invalid());
        }
        let mut tables = Tables::new();
        for (tag, data) in dir.entries() {
            let table = data.ok_or_else(invalid)?;
            if &tag != b"DSIG" && tables.insert(tag, table).is_some() {
                return Err(invalid());
            }
        }
        if tables.get(b"head").is_none_or(|head| head.len() < 12) {
            return Err(invalid());
        }
        assemble(dir.version, &tables, limit, "collection face bytes", |_, _| {})
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const FONT: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    fn data() -> Vec<u8> {
        let mut bytes = b"ttcf\0\x01\0\0\0\0\0\x03\0\0\0\x18\xff\xff\xff\xff\0\0\0\x18".to_vec();
        bytes.extend_from_slice(FONT);
        let count = u16::from_be_bytes([FONT[4], FONT[5]]) as usize;
        for record in bytes[36..].as_chunks_mut::<16>().0.iter_mut().take(count) {
            let offset = number(&record[8..]) + 24;
            record[8..12].copy_from_slice(&(offset as u32).to_be_bytes());
        }
        bytes
    }
    #[test]
    fn shares_input_preserves_indices_and_respects_limits() {
        let src = data();
        let col = FontCollection::parse(&src).unwrap();
        assert_eq!(col.len(), 3);
        assert!(col.face(1).is_err());
        assert!(col.face(3).is_err());
        let face = col.face(2).unwrap();
        assert_eq!(face, col.face_with_limit(0, face.len()).unwrap());
        assert!(matches!(col.face_with_limit(0, face.len() - 1), Err(Error::Limit(_))));
        assert_eq!(checksum(&face), 0xb1b0afba);
        let before = super::super::FontDescriptor::inspect(FONT, 0).unwrap();
        let after = super::super::FontDescriptor::inspect(face, 0).unwrap();
        assert_eq!(before.family, after.family);
        assert_eq!(before.redistributable, after.redistributable);
    }
    #[test]
    fn truncated_headers_and_overflowing_table_offsets() {
        let mut bytes = data();
        for n in 0..24 {
            assert!(FontCollection::parse(&bytes[..n]).is_err());
        }
        for n in 24..256 {
            assert!(FontCollection::parse(&bytes[..n]).unwrap().face(0).is_err());
        }
        bytes[44..52].fill(0xff);
        assert!(FontCollection::parse(&bytes).unwrap().face(0).is_err());
        bytes[8..12].fill(0xff);
        assert!(FontCollection::parse(&bytes).is_err());
    }
}
