//! Sequential access to indexed ZIP members. Bytes are provisional
//! until the reader has reached EOF and verified the entry checksum.
use super::ZipMember;
use crate::{CompressError, checksum::crc32_extend, inflate::Inflater};
use std::io::{self, BufRead, Read};

const HISTORY: usize = 32768;
const CHUNK: usize = 65536;

enum Input<'a> {
    Stored(&'a [u8]),
    Compressed(Box<Inflater<'a>>),
}

/// A sequential ZIP member, including CRC and expanded length verification.
///
/// Read through EOF or call [`finish`](Self::finish) before accepting
/// output. Dropping an unfinished reader abandons the operation. In
/// particular, the first available bytes do not attest to the integrity
/// of the rest of the member.
pub struct ZipReader<'a> {
    input: Input<'a>,
    window: Vec<u8>,
    cursor: usize,
    size: usize,
    emitted: usize,
    crc: u32,
    expected: u32,
    done: bool,
    failed: Option<CompressError>,
}

impl ZipMember {
    /// Materialize a verified member with cancellation between decode
    /// batches. Returning false from `keep_going` drops all provisional
    /// data and returns `Ok(None)`. The output holds its own DEFLATE
    /// history, so a second sliding buffer and final copy are unnecessary.
    pub fn read_while(
        &self,
        archive: &[u8],
        mut keep_going: impl FnMut() -> bool,
    ) -> Result<Option<Vec<u8>>, CompressError> {
        if !keep_going() {
            return Ok(None);
        }
        let mut reader = self.reader(archive)?;
        // A declared size can be corrupt. Cap speculative reservation even
        // after the central directory has passed its expansion budget.
        reader.window.try_reserve_exact(self.size.min(1 << 20)).map_err(|_| CompressError::OutputLimitExceeded)?;
        loop {
            reader.pump(true)?;
            if !keep_going() {
                return Ok(None);
            }
            if reader.done {
                return Ok(Some(reader.window));
            }
        }
    }

    /// Stream this member from the same immutable archive used for
    /// [`zip_index`](crate::zip_index). A DEFLATE window retains only
    /// the last 32 KiB and one bounded batch of decoded bytes.
    pub fn reader<'a>(&self, archive: &'a [u8]) -> Result<ZipReader<'a>, CompressError> {
        let bytes = archive.get(self.payload.clone()).ok_or(CompressError::InvalidZip)?;
        let input = match self.method {
            0 if bytes.len() == self.size => Input::Stored(bytes),
            0 => return Err(CompressError::CorruptStream),
            8 => Input::Compressed(Box::new(Inflater::new(bytes))),
            _ => return Err(CompressError::UnsupportedMethod),
        };
        Ok(ZipReader {
            input,
            window: Vec::new(),
            cursor: 0,
            size: self.size,
            emitted: 0,
            crc: 0,
            expected: self.crc,
            done: false,
            failed: None,
        })
    }
}

impl ZipReader<'_> {
    fn pump(&mut self, retain_all: bool) -> Result<(), CompressError> {
        if !retain_all && self.window.len() > HISTORY {
            let from = self.window.len() - HISTORY;
            self.window.copy_within(from.., 0);
            self.window.truncate(HISTORY);
        }
        let keep = self.window.len();
        self.cursor = keep;
        self.done = match &mut self.input {
            Input::Stored(rest) => {
                let (head, tail) = rest.split_at(rest.len().min(CHUNK));
                self.window.extend_from_slice(head);
                *rest = tail;
                tail.is_empty()
            }
            Input::Compressed(decoder) => {
                let limit = self.size - self.emitted + keep;
                decoder.pump::<true>(&mut self.window, limit, keep.saturating_add(CHUNK))?
            }
        };
        let batch = &self.window[keep..];
        self.emitted += batch.len();
        self.crc = crc32_extend(self.crc, batch);
        if self.done {
            if self.emitted != self.size {
                return Err(CompressError::CorruptStream);
            }
            if self.crc != self.expected {
                return Err(CompressError::ChecksumMismatch);
            }
        }
        Ok(())
    }

    fn refill(&mut self) -> Result<(), CompressError> {
        if let Some(e) = self.failed {
            return Err(e);
        }
        if !self.done && self.cursor == self.window.len() {
            self.pump(false).inspect_err(|&e| self.failed = Some(e))?;
        }
        Ok(())
    }

    /// Consume any unread suffix and verify length and CRC. Errors are
    /// sticky, including errors already surfaced through [`Read`].
    pub fn finish(mut self) -> Result<(), CompressError> {
        loop {
            self.cursor = self.window.len();
            self.refill()?;
            if self.done {
                return Ok(());
            }
        }
    }
}

impl BufRead for ZipReader<'_> {
    fn fill_buf(&mut self) -> io::Result<&[u8]> {
        self.refill().map_err(|e| io::Error::new(io::ErrorKind::InvalidData, format!("ZIP member: {e:?}")))?;
        Ok(&self.window[self.cursor..])
    }

    fn consume(&mut self, amount: usize) {
        self.cursor = self.cursor.saturating_add(amount).min(self.window.len());
    }
}

impl Read for ZipReader<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let bytes = self.fill_buf()?;
        let n = bytes.len().min(buf.len());
        buf[..n].copy_from_slice(&bytes[..n]);
        self.consume(n);
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ZipEntryInput, crc32, deflate_raw, zip, zip_index};

    fn encoded(raw: &[u8], level: u8) -> (Vec<u8>, ZipMember) {
        let data = deflate_raw(raw, level);
        let entry =
            ZipMember { name: b"text".to_vec(), payload: 0..data.len(), size: raw.len(), method: 8, crc: crc32(raw) };
        (data, entry)
    }
    #[test]
    fn windows_preserve_matches_and_carry_across_short_reads() {
        let mut sample = Vec::new();
        for i in 0..65537_u32 {
            sample.extend_from_slice(&((i.wrapping_mul(1237)) % 131071).to_le_bytes());
        }
        let history = sample[sample.len() - HISTORY..].to_vec();
        for _ in 0..4 {
            sample.extend(&history);
        }
        sample.extend("Draft — résumé 世 🐈\n".repeat(21517).as_bytes());
        for level in [0, 1, 6, 9] {
            let (bytes, entry) = encoded(&sample, level);
            assert_eq!(entry.read_while(&bytes, || true).unwrap().as_deref(), Some(sample.as_slice()));
            let mut turns = 0;
            assert_eq!(
                entry
                    .read_while(&bytes, || {
                        turns += 1;
                        turns < 3
                    })
                    .unwrap(),
                None
            );
            assert_eq!(turns, 3);
            let mut reader = entry.reader(&bytes).unwrap();
            let mut actual = vec![];
            let mut buf = [0; 257];
            assert_eq!(reader.read(&mut []).unwrap(), 0);
            loop {
                let n = reader.read(&mut buf).unwrap();
                if n == 0 {
                    break;
                }
                actual.extend_from_slice(&buf[..n]);
                assert!(reader.window.len() <= HISTORY + 2 * CHUNK);
            }
            assert_eq!(actual, sample);
            assert!(reader.fill_buf().unwrap().is_empty());
            reader.finish().unwrap();
        }
    }

    #[test]
    fn stored_and_compressed_entries_match_full_reader_at_window_edges() {
        for len in [0, 1, HISTORY - 1, HISTORY, CHUNK - 1, CHUNK, CHUNK + 1, 2 * CHUNK, 2 * CHUNK + 259] {
            for level in [0, 6] {
                let raw = vec![b'e'; len];
                let archive = zip(&[ZipEntryInput { name: b"entry", data: &raw, level, dos_date: 0, dos_time: 0 }]);
                let entry = zip_index(&archive, len.max(1)).unwrap().remove(0);
                let mut stream = entry.reader(&archive).unwrap();
                let mut all = vec![];
                stream.read_to_end(&mut all).unwrap();
                assert_eq!(all, entry.read(&archive).unwrap());
                assert_eq!(entry.read_while(&archive, || true).unwrap().unwrap(), raw);
                assert_eq!(entry.read_while(&archive, || false).unwrap(), None);
                assert_eq!(all, raw);
                stream.finish().unwrap();
            }
        }
    }

    #[test]
    fn a_valid_prefix_cannot_hide_a_corrupt_suffix_or_stale_size() {
        let sample = vec![42_u8; CHUNK * 5 + 10];
        let (data, mut entry) = encoded(&sample, 6);
        entry.crc ^= 1;
        let mut reader = entry.reader(&data).unwrap();
        assert_eq!(entry.read_while(&data, || true), Err(CompressError::ChecksumMismatch));
        let mut head = [0; 9];
        reader.read_exact(&mut head).unwrap();
        assert_eq!(head, [42; 9]);
        assert_eq!(reader.finish(), Err(CompressError::ChecksumMismatch));
        let mut reader = entry.reader(&data).unwrap();
        let mut all = vec![];
        assert!(reader.read_to_end(&mut all).is_err());
        assert!(all.len() < sample.len());
        assert!(reader.fill_buf().is_err());
        assert_eq!(reader.finish(), Err(CompressError::ChecksumMismatch));

        entry.crc ^= 1;
        entry.size += 1;
        assert_eq!(entry.read_while(&data, || true), Err(CompressError::CorruptStream));
        assert_eq!(entry.reader(&data).unwrap().finish(), Err(CompressError::CorruptStream));
        for n in [0, 1, CHUNK - 1, CHUNK, CHUNK + 1, sample.len() - 1] {
            entry.size = n;
            assert_eq!(entry.read_while(&data, || true), Err(CompressError::OutputLimitExceeded));
            let mut reader = entry.reader(&data).unwrap();
            let mut all = vec![];
            assert!(reader.read_to_end(&mut all).is_err());
            assert!(all.len() <= n);
            assert_eq!(reader.finish(), Err(CompressError::OutputLimitExceeded));
        }
        entry.size = sample.len();
        assert!(entry.reader(&data[..data.len() - 1]).is_err());
        entry.payload.end -= 1;
        assert!(entry.reader(&data).unwrap().finish().is_err());
    }
}
