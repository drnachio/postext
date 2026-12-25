//! Standard PKZIP archive writer and reader (STORE + DEFLATE, UTF-8 names, CRC-32).

mod reader;
pub use reader::ZipReader;

use crate::CompressError;
use crate::checksum::crc32;
use crate::deflate::{Workspace, deflate_with};
use crate::inflate::inflate_raw;

const SIG_LFH: u32 = 0x0403_4b50;
const SIG_CDH: u32 = 0x0201_4b50;
const SIG_EOCD: u32 = 0x0605_4b50;
const GPBF_UTF8: u16 = 1 << 11;

/// Input entry for [`zip`].
pub struct ZipEntryInput<'a> {
    pub name: &'a [u8],
    pub data: &'a [u8],
    /// `0` = STORE, `1..=9` = DEFLATE.
    pub level: u8,
    pub dos_time: u16,
    pub dos_date: u16,
}

/// Buffers that a thread keeps between members.
#[derive(Default)]
pub struct ZipScratch(Workspace);

/// The stored form of a member, ready for [`ZipWriter::push_packed`].
pub struct ZipPacked {
    data: Option<Vec<u8>>,
    crc: u32,
}

impl ZipEntryInput<'_> {
    /// Compress the member apart from its archive, for example in another
    /// thread. The archive has the same bytes as with [`ZipWriter::push`].
    pub fn pack(&self, scratch: &mut ZipScratch) -> ZipPacked {
        ZipPacked { data: compress(self, &mut scratch.0), crc: crc32(self.data) }
    }
}

/// Output entry from [`unzip`].
pub struct ZipEntryOutput {
    pub name: Vec<u8>,
    pub data: Vec<u8>,
}

#[inline]
fn read_u16(b: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([b[at], b[at + 1]])
}

#[inline]
fn read_u32(b: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

#[inline]
fn read_u64(b: &[u8], at: usize) -> u64 {
    u64::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3], b[at + 4], b[at + 5], b[at + 6], b[at + 7]])
}

/// Writes a standard PKZIP archive containing `entries` in order.
/// Use [ZipWriter] for checked ZIP32 limits and incremental output.
pub fn zip(entries: &[ZipEntryInput<'_>]) -> Vec<u8> {
    let mut w =
        ZipWriter { out: Vec::new(), cd: Vec::new(), count: 0, limit: usize::MAX, scratch: ZipScratch::default() };
    for entry in entries {
        let packed = entry.pack(&mut w.scratch);
        w.append(entry, &packed);
    }
    w.finish()
}

fn compress(entry: &ZipEntryInput<'_>, scratch: &mut Workspace) -> Option<Vec<u8>> {
    (entry.level != 0).then(|| deflate_with(entry.data, entry.level, scratch))
}

/// Deterministic ZIP32 assembly without retaining uncompressed entries.
/// All offsets and the exact encoded byte budget are checked before
/// appending a member. No ZIP64 or data descriptors are emitted.
pub struct ZipWriter {
    out: Vec<u8>,
    cd: Vec<u8>,
    count: usize,
    limit: usize,
    scratch: ZipScratch,
}

impl ZipWriter {
    /// Set a total output limit including the central directory and
    /// the 22-byte end record. A zero limit rejects even an empty archive.
    pub fn new(max_bytes: usize) -> Result<Self, CompressError> {
        if max_bytes < 22 {
            return Err(CompressError::OutputLimitExceeded);
        }
        Ok(Self {
            out: Vec::new(),
            cd: Vec::new(),
            count: 0,
            scratch: ZipScratch::default(),
            limit: max_bytes.min(u32::MAX as usize - 1),
        })
    }

    /// Start another archive with the same encoded prefix. This reuses the
    /// compression of immutable members without exposing raw offsets, CRCs
    /// or unchecked payloads to callers. The new budget includes the prefix.
    pub fn fork(&self, max_bytes: usize) -> Result<Self, CompressError> {
        let mut copy = Self::new(max_bytes)?;
        if self.encoded_len() > copy.limit {
            return Err(CompressError::OutputLimitExceeded);
        }
        copy.out.clone_from(&self.out);
        copy.cd.clone_from(&self.cd);
        copy.count = self.count;
        Ok(copy)
    }

    /// Final byte length if the archive were finished now.
    pub fn encoded_len(&self) -> usize {
        self.out.len() + self.cd.len() + 22
    }
    /// Compress and append a borrowed member. Failure leaves the previous
    /// archive intact. Callers are responsible for path policy and duplicates.
    pub fn push(&mut self, entry: &ZipEntryInput<'_>) -> Result<(), CompressError> {
        let remaining = self.room(entry)?;
        let packed = entry.pack(&mut self.scratch);
        self.place(entry, &packed, remaining)
    }
    /// Append a member that [`ZipEntryInput::pack`] made from this entry.
    pub fn push_packed(&mut self, entry: &ZipEntryInput<'_>, packed: &ZipPacked) -> Result<(), CompressError> {
        let remaining = self.room(entry)?;
        self.place(entry, packed, remaining)
    }
    /// The bytes that are left for the payload of a member.
    fn room(&self, entry: &ZipEntryInput<'_>) -> Result<usize, CompressError> {
        if self.count >= usize::from(u16::MAX) - 1
            || entry.name.len() > usize::from(u16::MAX)
            || entry.data.len() >= u32::MAX as usize
        {
            return Err(CompressError::OutputLimitExceeded);
        }
        let remaining = self.limit - self.encoded_len();
        let overhead = 76 + 2 * entry.name.len();
        remaining.checked_sub(overhead).ok_or(CompressError::OutputLimitExceeded)
    }
    fn place(&mut self, entry: &ZipEntryInput<'_>, packed: &ZipPacked, room: usize) -> Result<(), CompressError> {
        if packed.data.as_deref().unwrap_or(entry.data).len() > room {
            return Err(CompressError::OutputLimitExceeded);
        }
        self.append(entry, packed);
        Ok(())
    }
    fn append(&mut self, entry: &ZipEntryInput<'_>, packed: &ZipPacked) {
        let compressed = packed.data.as_deref();
        let out = &mut self.out;
        let cd = &mut self.cd;
        let method: u16 = if compressed.is_some() { 8 } else { 0 };
        let payload = compressed.unwrap_or(entry.data);
        let lfh_offset = out.len() as u32;
        let crc = packed.crc;
        let uncomp_len = entry.data.len() as u32;

        let comp_len = payload.len() as u32;
        let name_len = entry.name.len() as u16;

        // Local File Header (30 bytes + name + payload)
        out.extend_from_slice(&SIG_LFH.to_le_bytes());
        out.extend_from_slice(&20u16.to_le_bytes()); // version needed: 2.0
        out.extend_from_slice(&GPBF_UTF8.to_le_bytes());
        out.extend_from_slice(&method.to_le_bytes());
        out.extend_from_slice(&entry.dos_time.to_le_bytes());
        out.extend_from_slice(&entry.dos_date.to_le_bytes());
        out.extend_from_slice(&crc.to_le_bytes());
        out.extend_from_slice(&comp_len.to_le_bytes());
        out.extend_from_slice(&uncomp_len.to_le_bytes());
        out.extend_from_slice(&name_len.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // extra len
        out.extend_from_slice(entry.name);
        out.extend_from_slice(payload);

        // Central Directory Header (46 bytes + name)
        cd.extend_from_slice(&SIG_CDH.to_le_bytes());
        cd.extend_from_slice(&20u16.to_le_bytes()); // version made by
        cd.extend_from_slice(&20u16.to_le_bytes()); // version needed
        cd.extend_from_slice(&GPBF_UTF8.to_le_bytes());
        cd.extend_from_slice(&method.to_le_bytes());
        cd.extend_from_slice(&entry.dos_time.to_le_bytes());
        cd.extend_from_slice(&entry.dos_date.to_le_bytes());
        cd.extend_from_slice(&crc.to_le_bytes());
        cd.extend_from_slice(&comp_len.to_le_bytes());
        cd.extend_from_slice(&uncomp_len.to_le_bytes());
        cd.extend_from_slice(&name_len.to_le_bytes());
        cd.extend_from_slice(&0u16.to_le_bytes()); // extra len
        cd.extend_from_slice(&0u16.to_le_bytes()); // comment len
        cd.extend_from_slice(&0u16.to_le_bytes()); // disk number
        cd.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        cd.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        cd.extend_from_slice(&lfh_offset.to_le_bytes());
        cd.extend_from_slice(entry.name);

        self.count += 1;
    }

    /// Append the directory to the completed members and return one archive.
    pub fn finish(self) -> Vec<u8> {
        let Self { mut out, cd, count, .. } = self;
        let count = count as u16;

        let cd_offset = out.len() as u32;
        let cd_size = cd.len() as u32;
        out.extend_from_slice(&cd);

        // End of Central Directory (22 bytes)
        out.extend_from_slice(&SIG_EOCD.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk number
        out.extend_from_slice(&0u16.to_le_bytes()); // cd start disk
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len

        out
    }
}

/// Parses a ZIP64 extended information extra field (`0x0001`) if any 32-bit
/// size or offset sentinel (`0xffff_ffff`) is present.
fn resolve_zip64_extra(
    extra: &[u8],
    uncomp_size: &mut usize,
    comp_size: &mut usize,
    local_offset: &mut usize,
) -> Result<(), CompressError> {
    let need_uncomp = *uncomp_size == 0xffff_ffff;
    let need_comp = *comp_size == 0xffff_ffff;
    let need_offset = *local_offset == 0xffff_ffff;
    if !need_uncomp && !need_comp && !need_offset {
        return Ok(());
    }
    let mut pos = 0;
    while pos + 4 <= extra.len() {
        let tag = read_u16(extra, pos);
        let size = usize::from(read_u16(extra, pos + 2));
        pos += 4;
        if pos + size > extra.len() {
            return Err(CompressError::InvalidZip);
        }
        if tag == 0x0001 {
            let mut cur = pos;
            let end = pos + size;
            if need_uncomp {
                if cur + 8 > end {
                    return Err(CompressError::InvalidZip);
                }
                *uncomp_size = usize::try_from(read_u64(extra, cur)).map_err(|_| CompressError::InvalidZip)?;
                cur += 8;
            }
            if need_comp {
                if cur + 8 > end {
                    return Err(CompressError::InvalidZip);
                }
                *comp_size = usize::try_from(read_u64(extra, cur)).map_err(|_| CompressError::InvalidZip)?;
                cur += 8;
            }
            if need_offset {
                if cur + 8 > end {
                    return Err(CompressError::InvalidZip);
                }
                *local_offset = usize::try_from(read_u64(extra, cur)).map_err(|_| CompressError::InvalidZip)?;
            }
            return Ok(());
        }
        pos += size;
    }
    Err(CompressError::InvalidZip)
}

/// Reads all entries from a PKZIP archive, supporting STORE (0) and DEFLATE (8).
///
/// Validates CRC-32 on every entry. When `max_output_bytes > 0`, rejects archives
/// whose total uncompressed payload exceeds `max_output_bytes`.
pub fn unzip(input: &[u8], max_output_bytes: usize) -> Result<Vec<ZipEntryOutput>, CompressError> {
    zip_index(input, max_output_bytes)?
        .into_iter()
        .map(|member| Ok(ZipEntryOutput { data: member.read(input)?, name: member.name }))
        .collect()
}

/// A checked member location. Keep the original ZIP bytes to read it on demand.
#[derive(Clone, Debug)]
pub struct ZipMember {
    name: Vec<u8>,
    payload: std::ops::Range<usize>,
    size: usize,
    method: u16,
    crc: u32,
}

impl ZipMember {
    /// Central directory name, before any application-specific normalization.
    pub fn name(&self) -> &[u8] {
        &self.name
    }

    /// Declared uncompressed length. Verified against the decoded bytes on read.
    pub fn size(&self) -> usize {
        self.size
    }

    /// Bytes of the file as it is stored.
    pub fn stored(&self) -> usize {
        self.payload.len()
    }

    /// Decode from the same immutable archive used for [`zip_index`].
    /// The entry cannot consume the budget belonging to other entries.
    pub fn read(&self, input: &[u8]) -> Result<Vec<u8>, CompressError> {
        let bytes = input.get(self.payload.clone()).ok_or(CompressError::InvalidZip)?;
        let data = match self.method {
            0 => bytes.to_vec(),
            // Zero means no cap in inflate_raw. An empty stream must still
            // decode with bounded space, even at the exact archive limit.
            8 => inflate_raw(bytes, self.size.max(1))?,
            _ => return Err(CompressError::UnsupportedMethod),
        };
        if data.len() != self.size {
            return Err(CompressError::CorruptStream);
        }
        if crc32(&data) != self.crc {
            return Err(CompressError::ChecksumMismatch);
        }
        Ok(data)
    }
}

/// Check the central directory and total output budget without inflating
/// every file. Zero disables the aggregate limit. CRCs are checked on read.
pub fn zip_index(input: &[u8], max_output_bytes: usize) -> Result<Vec<ZipMember>, CompressError> {
    if input.len() < 22 {
        return Err(CompressError::InvalidZip);
    }

    // Search backwards for End of Central Directory (max 65535-byte comment).
    let min_eocd = input.len().saturating_sub(22 + 65_535);
    let mut eocd_pos = None;
    let mut scan = input.len() - 22;
    loop {
        if read_u32(input, scan) == SIG_EOCD {
            let comment_len = usize::from(read_u16(input, scan + 20));
            if input.len() - scan - 22 == comment_len {
                eocd_pos = Some(scan);
                break;
            }
        }
        if scan == min_eocd {
            break;
        }
        scan -= 1;
    }

    let eocd = eocd_pos.ok_or(CompressError::InvalidZip)?;
    let total_entries = usize::from(read_u16(input, eocd + 10));
    let cd_size = read_u32(input, eocd + 12) as usize;
    let cd_offset = read_u32(input, eocd + 16) as usize;

    let cd_end = cd_offset.checked_add(cd_size).ok_or(CompressError::InvalidZip)?;
    if cd_end > eocd {
        return Err(CompressError::InvalidZip);
    }

    let mut entries = Vec::with_capacity(total_entries);
    let mut total_out = 0usize;
    let mut cd_pos = cd_offset;

    for _ in 0..total_entries {
        if cd_end - cd_pos < 46 || read_u32(input, cd_pos) != SIG_CDH {
            return Err(CompressError::InvalidZip);
        }
        let method = read_u16(input, cd_pos + 10);
        let expected_crc = read_u32(input, cd_pos + 16);
        let mut comp_size = read_u32(input, cd_pos + 20) as usize;
        let mut uncomp_size = read_u32(input, cd_pos + 24) as usize;
        let name_len = usize::from(read_u16(input, cd_pos + 28));
        let extra_len = usize::from(read_u16(input, cd_pos + 30));
        let comment_len = usize::from(read_u16(input, cd_pos + 32));
        let mut local_offset = read_u32(input, cd_pos + 42) as usize;

        let name_start = cd_pos + 46;
        let extra_start = name_start + name_len;
        let next_cd = extra_start
            .checked_add(extra_len)
            .and_then(|v| v.checked_add(comment_len))
            .ok_or(CompressError::InvalidZip)?;
        if next_cd > cd_end {
            return Err(CompressError::InvalidZip);
        }

        let name = input[name_start..extra_start].to_vec();
        let extra = &input[extra_start..extra_start + extra_len];
        resolve_zip64_extra(extra, &mut uncomp_size, &mut comp_size, &mut local_offset)?;

        if local_offset.checked_add(30).is_none_or(|v| v > input.len()) || read_u32(input, local_offset) != SIG_LFH {
            return Err(CompressError::InvalidZip);
        }
        let local_name_len = usize::from(read_u16(input, local_offset + 26));
        let local_extra_len = usize::from(read_u16(input, local_offset + 28));
        let data_start = local_offset
            .checked_add(30)
            .and_then(|v| v.checked_add(local_name_len))
            .and_then(|v| v.checked_add(local_extra_len))
            .ok_or(CompressError::InvalidZip)?;
        let data_end = data_start.checked_add(comp_size).ok_or(CompressError::InvalidZip)?;
        if data_end > cd_offset
            || read_u16(input, local_offset + 8) != method
            || read_u16(input, local_offset + 6) & 1 != 0
            || read_u16(input, cd_pos + 8) & 1 != 0
            || input[local_offset + 30..local_offset + 30 + local_name_len] != name
        {
            return Err(CompressError::InvalidZip);
        }

        match method {
            0 if comp_size != uncomp_size => return Err(CompressError::InvalidZip),
            0 | 8 => (),
            _ => return Err(CompressError::UnsupportedMethod),
        }
        total_out = total_out.checked_add(uncomp_size).ok_or(CompressError::OutputLimitExceeded)?;
        if max_output_bytes > 0 && total_out > max_output_bytes {
            return Err(CompressError::OutputLimitExceeded);
        }
        entries.push(ZipMember { name, payload: data_start..data_end, size: uncomp_size, method, crc: expected_crc });
        cd_pos = next_cd;
    }

    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn incremental_zip_matches_batch_and_accounts_for_every_byte() {
        let body = b"fractional widths and a footnote.\n".repeat(300);
        let entries = [
            ZipEntryInput { name: b"mimetype", data: b"application/epub+zip", level: 0, dos_time: 0, dos_date: 33 },
            ZipEntryInput { name: b"OEBPS/page1.xhtml", data: &body, level: 6, dos_time: 0, dos_date: 33 },
            ZipEntryInput { name: b"empty", data: b"", level: 9, dos_time: 0, dos_date: 33 },
        ];
        let bytes = zip(&entries);
        let mut writer = ZipWriter::new(bytes.len()).unwrap();
        assert_eq!(writer.encoded_len(), 22);
        for (i, e) in entries.iter().enumerate() {
            writer.push(e).unwrap();
            assert_eq!(writer.encoded_len(), zip(&entries[..=i]).len());
        }
        assert_eq!(writer.push(&entries[0]), Err(CompressError::OutputLimitExceeded));
        assert_eq!(writer.finish(), bytes);
        let mut short = ZipWriter::new(bytes.len() - 1).unwrap();
        short.push(&entries[0]).unwrap();
        short.push(&entries[1]).unwrap();
        assert_eq!(short.push(&entries[2]), Err(CompressError::OutputLimitExceeded));
        assert_eq!(short.finish(), zip(&entries[..2]));
    }
    #[test]
    fn every_member_matches_a_fresh_deflater_across_sizes_levels_and_wraps() {
        let mut writer = ZipWriter::new(usize::MAX).unwrap();
        let mut bytes = Vec::new();
        let mut levels = Vec::new();
        let mut seed = 0x5ca1_ab1eu32;
        for i in 0..55 {
            let n = [0, 1, 2, 3, 44, 32767, 32768, 32769, 65535, 65536, 131073][i % 11];
            let data = (0..n)
                .map(|p| {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    match (i + p / 8191) % 4 {
                        0 => b'.',
                        1 => (p % 37) as u8,
                        2 => b"spread page 42 text story "[p % 26],
                        _ => (seed >> 24) as u8,
                    }
                })
                .collect::<Vec<_>>();
            let level = (i % 10) as u8;
            let name = format!("part-{i}");
            writer
                .push(&ZipEntryInput { name: name.as_bytes(), data: &data, level, dos_date: 33, dos_time: 0 })
                .unwrap();
            bytes.push(data);
            levels.push(level);
        }
        let archive = writer.finish();
        let index = zip_index(&archive, bytes.iter().map(Vec::len).sum()).unwrap();
        assert_eq!(index.len(), bytes.len());
        for ((item, data), level) in index.iter().zip(bytes).zip(levels) {
            let isolated = if level == 0 { data.clone() } else { crate::deflate_raw(&data, level) };
            assert_eq!(archive[item.payload.clone()], isolated);
            assert_eq!(item.read(&archive).unwrap(), data);
        }
    }

    #[test]
    fn failed_compression_and_forks_cannot_influence_subsequent_members() {
        let head = b"full page line with shared prefixes ".repeat(512);
        let tail = b"page line with shared prefixes ".repeat(100);
        let first = ZipEntryInput { name: b"head", data: &head, level: 9, dos_date: 33, dos_time: 0 };
        let last = ZipEntryInput { name: b"tail", data: &tail, level: 6, dos_date: 33, dos_time: 0 };
        let expected = zip(&[
            ZipEntryInput { name: b"head", data: &head, level: 9, dos_date: 33, dos_time: 0 },
            ZipEntryInput { name: b"tail", data: &tail, level: 6, dos_date: 33, dos_time: 0 },
        ]);
        let mut w = ZipWriter::new(expected.len()).unwrap();
        w.push(&first).unwrap();
        let mut fork = w.fork(expected.len()).unwrap();
        let before = w.encoded_len();
        let large: Vec<_> = (0..32768).map(|i| (i % 251) as u8).collect();
        let rejected = ZipEntryInput { name: b"x", data: &large, level: 1, dos_date: 33, dos_time: 0 };
        assert_eq!(w.push(&rejected), Err(CompressError::OutputLimitExceeded));
        assert_eq!(w.encoded_len(), before);
        w.push(&last).unwrap();
        fork.push(&last).unwrap();
        assert_eq!(w.finish(), expected);
        assert_eq!(fork.finish(), expected);
    }

    #[test]
    fn zip32_limits_reject_without_mutating_previous_members() {
        assert!(ZipWriter::new(21).is_err());
        assert_eq!(ZipWriter::new(22).unwrap().finish(), zip(&[]));
        let long = vec![b'a'; 65536];
        let mut writer = ZipWriter::new(usize::MAX).unwrap();
        let mut e = ZipEntryInput { name: &long, data: &[], level: 0, dos_time: 0, dos_date: 33 };
        assert_eq!(writer.push(&e), Err(CompressError::OutputLimitExceeded));
        assert_eq!(writer.encoded_len(), 22);
        e.name = b"x";
        writer.count = 65534;
        assert_eq!(writer.push(&e), Err(CompressError::OutputLimitExceeded));
        assert_eq!(writer.encoded_len(), 22);
    }
}
