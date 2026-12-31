//! Pure-Rust zero-dependency compression codec for postext (#2404):
//! - RFC 1951 raw DEFLATE (`inflate_raw`, `deflate_raw`)
//! - RFC 1950 zlib (`unzlib`, `zlib`)
//! - PKZIP (`zip`, `unzip`)
//! - Checksums (`crc32`, `adler32`)

mod checksum;
mod deflate;
mod inflate;
mod tables;
mod zip;

pub use checksum::{adler32, crc32};
pub use deflate::deflate_raw;
pub use inflate::{inflate_raw, inflate_raw_with_consumed};
pub use zip::{
    ZipEntryInput, ZipEntryOutput, ZipMember, ZipPacked, ZipReader, ZipScratch, ZipWriter, unzip, zip, zip_index,
};

/// Errors returned by decompression and archive decoding routines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum CompressError {
    InvalidHeader = 1,
    CorruptStream = 2,
    OutputLimitExceeded = 3,
    ChecksumMismatch = 4,
    InvalidZip = 5,
    UnsupportedMethod = 6,
}

impl CompressError {
    pub const fn code(self) -> u32 {
        self as u32
    }
}

/// Decompresses an RFC 1950 zlib stream, validating the header and Adler-32
/// trailer.
///
/// When `max_output_bytes > 0`, returns `CompressError::OutputLimitExceeded`
/// immediately if output would exceed the cap without allocating past it.
pub fn unzlib(input: &[u8], max_output_bytes: usize) -> Result<Vec<u8>, CompressError> {
    if input.len() < 6 {
        return Err(CompressError::InvalidHeader);
    }
    let cmf = input[0];
    let flg = input[1];
    // CM must be 8 (DEFLATE) and CINFO <= 7 (32 KB window).
    if (cmf & 0x0f) != 8 || (cmf >> 4) > 7 {
        return Err(CompressError::InvalidHeader);
    }
    let header = (u16::from(cmf) << 8) | u16::from(flg);
    if !header.is_multiple_of(31) {
        return Err(CompressError::InvalidHeader);
    }
    // Preset dictionaries (FDICT) are not supported.
    if (flg & 0x20) != 0 {
        return Err(CompressError::InvalidHeader);
    }

    let payload = &input[2..input.len() - 4];
    let (out, consumed) = inflate_raw_with_consumed(payload, max_output_bytes)?;
    let trailer_pos = 2 + consumed;
    if trailer_pos + 4 > input.len() {
        return Err(CompressError::CorruptStream);
    }
    let expected = u32::from_be_bytes([
        input[trailer_pos],
        input[trailer_pos + 1],
        input[trailer_pos + 2],
        input[trailer_pos + 3],
    ]);
    if adler32(&out) != expected {
        return Err(CompressError::ChecksumMismatch);
    }
    Ok(out)
}

/// Compresses `input` into an RFC 1950 zlib stream with header and Adler-32
/// trailer.
pub fn zlib(input: &[u8], level: u8) -> Vec<u8> {
    let mut encoder = ZlibEncoder::default();
    encoder.compress(input, level);
    // One-shot callers may retain the result long after encoding.
    encoder.output.shrink_to_fit();
    encoder.output
}

/// Reusable storage for encoding independent RFC 1950 streams.
///
/// Create one per output job. Each call resets the dictionary, bit
/// alignment, header and checksum. Only the buffer capacities persist.
/// Drop the encoder to release the scratch space and largest output.
#[derive(Default)]
pub struct ZlibEncoder {
    buffers: deflate::Workspace,
    output: Vec<u8>,
}

impl ZlibEncoder {
    /// Encode a complete stream with the same bytes as [`zlib`].
    /// Level zero stores the input. Levels 1 through 9 compress it.
    /// The slice borrows the encoder until the next mutable operation.
    pub fn compress(&mut self, input: &[u8], level: u8) -> &[u8] {
        self.encode(input, level, deflate::append)
    }

    /// Encode a zlib stream using only distance-one matches. Useful after
    /// differencing image rows, where identical bytes repeat but longer
    /// patterns are uncommon. The ordinary decoder reads either format.
    pub fn compress_runs(&mut self, input: &[u8]) -> &[u8] {
        self.encode(input, 1, deflate::append_runs)
    }

    fn encode(
        &mut self,
        input: &[u8],
        level: u8,
        append: fn(&[u8], u8, &mut deflate::Workspace, &mut Vec<u8>),
    ) -> &[u8] {
        let cmf: u8 = 0x78; // DEFLATE, 32 KB window
        let flevel: u8 = match level {
            0..=1 => 0,
            2..=5 => 1,
            6 => 2,
            _ => 3,
        };
        let base_flg = flevel << 6;
        let rem = ((u16::from(cmf) << 8) | u16::from(base_flg)) % 31;
        let flg = base_flg + ((31 - rem) % 31) as u8;

        let out = &mut self.output;
        out.clear();
        out.reserve(2 + deflate::capacity(input.len(), level) + 4);
        out.extend_from_slice(&[cmf, flg]);
        append(input, level, &mut self.buffers, out);
        out.extend_from_slice(&adler32(input).to_be_bytes());
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksum_known_vectors() {
        assert_eq!(crc32(b""), 0x0000_0000);
        assert_eq!(crc32(b"123456789"), 0xcbf4_3926);
        assert_eq!(adler32(b""), 0x0000_0001);
        assert_eq!(adler32(b"Wikipedia"), 0x11e6_0398);
    }

    #[test]
    fn inflate_stored_fixed_dynamic_blocks() {
        // Stored block: BFINAL=1, BTYPE=00, LEN=5, NLEN=!5, "hello"
        let stored = [0x01, 0x05, 0x00, 0xfa, 0xff, b'h', b'e', b'l', b'l', b'o'];
        assert_eq!(inflate_raw(&stored, 0).unwrap(), b"hello");

        // Fixed Huffman: "hello" encoded with fixed tree
        let fixed = [0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x07, 0x00];
        assert_eq!(inflate_raw(&fixed, 0).unwrap(), b"hello");

        // Dynamic Huffman generated from repetitive structured text
        let sample = "Postext typesetter layout engine — Knuth-Plass line breaking! ".repeat(200);
        let compressed = deflate_raw(sample.as_bytes(), 6);
        // Verify dynamic block was chosen (BTYPE == 2 in bits 1..3 of byte 0).
        assert_eq!((compressed[0] >> 1) & 0x03, 2);
        assert!(compressed.len() < sample.len() / 10);
        assert_eq!(inflate_raw(&compressed, 0).unwrap(), sample.as_bytes());
    }

    #[test]
    fn deflate_roundtrip_all_levels_and_edge_cases() {
        let mut pseudo_random = Vec::with_capacity(100_000);
        let mut x = 0x1234_5678u32;
        for _ in 0..100_000 {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            pseudo_random.push((x & 0xff) as u8);
        }

        let cases: Vec<Vec<u8>> = vec![
            vec![],
            vec![0],
            vec![42; 1],
            vec![b'A'; 70_000], // exceeds 65535 stored block & 32K window
            (0..=255u8).cycle().take(10_000).collect(),
            b"The quick brown fox jumps over the lazy dog. ".repeat(3000),
            pseudo_random,
        ];

        for level in [0u8, 1, 3, 6, 9] {
            for (idx, data) in cases.iter().enumerate() {
                let comp = deflate_raw(data, level);
                let decomp = inflate_raw(&comp, 0)
                    .unwrap_or_else(|e| panic!("inflate_raw failed on case {idx} level {level}: {e:?}"));
                assert_eq!(decomp, *data, "mismatch on case {idx} level {level}");

                let z = zlib(data, level);
                let uz = unzlib(&z, 0).unwrap_or_else(|e| panic!("unzlib failed on case {idx} level {level}: {e:?}"));
                assert_eq!(uz, *data, "zlib mismatch on case {idx} level {level}");
            }
        }
    }

    #[test]
    fn reused_members_share_only_storage() {
        let mut writer = ZlibEncoder::default();
        let repeated = b"Morning train. ".repeat(6000);
        let mut seed = 0x1234_5678u32;
        let noise: Vec<_> = (0..100_000)
            .map(|_| {
                seed ^= seed << 13;
                seed ^= seed >> 17;
                seed ^= seed << 5;
                seed as u8
            })
            .collect();
        assert_eq!(writer.compress(&noise, 0), zlib(&noise, 0));
        for level in [9u8, 0, 6, 1, 5, 2, 4, 3, 7, 8, 10, 255] {
            for input in [repeated.as_slice(), b"", b"M", b"Mo", &noise, b"Morning train. ", b""] {
                let fresh = zlib(input, level);
                let bytes = writer.compress(input, level);
                assert_eq!(bytes, fresh);
                assert_eq!(unzlib(bytes, input.len()).unwrap(), input);
                let payload = &bytes[2..bytes.len() - 4];
                assert_eq!(payload, deflate_raw(input, level));
                assert_eq!(inflate_raw_with_consumed(payload, 0).unwrap().1, payload.len());
            }
        }
        let buffer = writer.compress(&repeated, 9).as_ptr();
        assert_eq!(writer.compress(b"Morning train. ", 6).as_ptr(), buffer);
        assert_eq!(writer.compress(b"", 0).as_ptr(), buffer);
        assert_eq!(writer.compress(&repeated, 0).as_ptr(), buffer);
        assert_eq!(writer.compress(b"", 6), [0x78, 0x9c, 3, 0, 0, 0, 0, 1]);
    }

    #[test]
    fn independent_encoders_can_run_concurrently() {
        let jobs = (*b"XYZ").map(|byte| {
            std::thread::spawn(move || {
                let mut writer = ZlibEncoder::default();
                let input = vec![byte; 131_075];
                for _ in 0..4 {
                    assert_eq!(unzlib(writer.compress(&input, 6), 0).unwrap(), input);
                    assert_eq!(writer.compress(b"next", 9), zlib(b"next", 9));
                }
            })
        });
        for job in jobs {
            job.join().unwrap();
        }
    }

    #[test]
    fn huffman_depth_clamping_fibonacci_stress() {
        // Construct an input with Fibonacci-like byte frequencies so an unbounded
        // Huffman tree exceeds 15 bits, forcing Kraft-sum length clamping.
        let mut data = Vec::new();
        let mut a = 1usize;
        let mut b = 1usize;
        for byte in 0u8..26 {
            for _ in 0..a {
                data.push(byte);
            }
            let next = a + b;
            a = b;
            b = next;
        }
        // Interleave slightly so LZ77 doesn't collapse every run completely.
        let comp = deflate_raw(&data, 1);
        let decomp = inflate_raw(&comp, 0).unwrap();
        assert_eq!(decomp, data);
    }

    #[test]
    fn decompression_bomb_capped_early() {
        let bomb = zlib(&vec![0u8; 4 * 1024 * 1024], 9);
        assert!(bomb.len() < 10_000);
        assert_eq!(unzlib(&bomb, 4096), Err(CompressError::OutputLimitExceeded));
        assert_eq!(inflate_raw(&bomb[2..bomb.len() - 4], 4096), Err(CompressError::OutputLimitExceeded));
    }

    #[test]
    fn corrupt_and_truncated_streams_rejected() {
        assert_eq!(inflate_raw(&[], 0), Err(CompressError::CorruptStream));
        // Invalid BTYPE = 3
        assert_eq!(inflate_raw(&[0x07], 0), Err(CompressError::CorruptStream));
        // Stored block with bad NLEN
        assert_eq!(inflate_raw(&[0x01, 0x02, 0x00, 0x00, 0x00, b'a', b'b'], 0), Err(CompressError::CorruptStream));
        // Truncated zlib header
        assert_eq!(unzlib(&[0x78, 0x9c], 0), Err(CompressError::InvalidHeader));
        // Bad FCHECK
        assert_eq!(unzlib(&[0x78, 0x9d, 0x03, 0x00, 0x00, 0x00, 0x00, 0x01], 0), Err(CompressError::InvalidHeader));
        // Bad Adler-32 checksum
        let mut z = zlib(b"hello world", 6);
        let last = z.len() - 1;
        z[last] ^= 0x01;
        assert_eq!(unzlib(&z, 0), Err(CompressError::ChecksumMismatch));
    }

    #[test]
    fn zip_and_unzip_roundtrip() {
        let utf8_name = "capítulos/01-niño-日本語.md".as_bytes();
        let text = b"# Title\n\nLorem ipsum dolor sit amet, consectetur adipiscing elit.\n".repeat(40);
        let png = [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 1, 2, 3, 4];

        let archive = zip(&[
            ZipEntryInput {
                name: b"preset.json",
                data: br#"{"version":2}"#,
                level: 6,
                dos_time: 0,
                dos_date: (1 << 5) | 1,
            },
            ZipEntryInput { name: utf8_name, data: &text, level: 9, dos_time: 0x1234, dos_date: 0x5678 },
            ZipEntryInput { name: b"resources/img.png", data: &png, level: 0, dos_time: 0, dos_date: (1 << 5) | 1 },
            ZipEntryInput { name: b"empty.txt", data: b"", level: 6, dos_time: 0, dos_date: (1 << 5) | 1 },
        ]);

        // Verify DOS date/time in first Local File Header
        assert_eq!(u16::from_le_bytes([archive[10], archive[11]]), 0);
        assert_eq!(u16::from_le_bytes([archive[12], archive[13]]), (1 << 5) | 1);

        let entries = unzip(&archive, 0).unwrap();
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].name, b"preset.json");
        assert_eq!(entries[0].data, br#"{"version":2}"#);
        assert_eq!(entries[1].name, utf8_name);
        assert_eq!(entries[1].data, text);
        assert_eq!(entries[2].name, b"resources/img.png");
        assert_eq!(entries[2].data, png);
        assert_eq!(entries[3].name, b"empty.txt");
        assert_eq!(entries[3].data, b"");

        // Archive with comment appended to EOCD still unzips cleanly.
        let mut with_comment = archive.clone();
        let eocd_comment_len = with_comment.len() - 2;
        with_comment[eocd_comment_len] = 4;
        with_comment[eocd_comment_len + 1] = 0;
        with_comment.extend_from_slice(b"note");
        assert_eq!(unzip(&with_comment, 0).unwrap().len(), 4);

        // Corrupt archive rejected.
        assert_eq!(unzip(b"not a zip", 0).err(), Some(CompressError::InvalidZip));
        let mut bad_crc = archive.clone();
        // Flip a byte in the stored PNG payload
        let png_pos = bad_crc.windows(png.len()).position(|w| w == png).expect("stored png");
        bad_crc[png_pos + 8] ^= 0xff;
        assert_eq!(unzip(&bad_crc, 0).err(), Some(CompressError::ChecksumMismatch));
    }

    #[test]
    fn zip_data_descriptor_and_max_output_limit() {
        let mut archive = zip(&[ZipEntryInput {
            name: b"a.txt",
            data: b"hello world hello world hello world",
            level: 6,
            dos_time: 0,
            dos_date: 33,
        }]);
        // Simulate a data-descriptor entry: set GPBF bit 3 and zero LFH crc/sizes.
        archive[6] |= 0x08;
        archive[14..26].fill(0);
        let out = unzip(&archive, 0).unwrap();
        assert_eq!(out[0].data, b"hello world hello world hello world");
        assert_eq!(unzip(&archive, 10).err(), Some(CompressError::OutputLimitExceeded));
    }

    #[test]
    fn zip_prefix_is_reusable_with_independent_byte_limits() {
        let a = ZipEntryInput { name: b"a", data: b"first", level: 9, dos_date: 33, dos_time: 0 };
        let b = ZipEntryInput { name: b"b", data: b"second", level: 0, ..a };
        let mut prefix = ZipWriter::new(1024).unwrap();
        prefix.push(&a).unwrap();
        let size = prefix.encoded_len();
        assert!(matches!(prefix.fork(size - 1), Err(CompressError::OutputLimitExceeded)));
        let mut exact = prefix.fork(size).unwrap();
        assert!(exact.push(&b).is_err());
        let mut larger = prefix.fork(4096).unwrap();
        larger.push(&b).unwrap();
        assert_eq!(larger.finish(), zip(&[ZipEntryInput { ..a }, b]));
        assert_eq!(prefix.finish(), exact.finish());
    }

    #[test]
    fn lazy_members_respect_their_own_budget_and_verify_crc() {
        let first = ZipEntryInput { name: b"a", data: b"abcd", level: 0, dos_date: 33, dos_time: 0 };
        let empty = ZipEntryInput { name: b"b", data: b"", level: 6, ..first };
        let ok = zip(&[ZipEntryInput { ..first }, empty]);
        assert!(unzip(&ok, 4).unwrap()[1].data.is_empty());
        let extra = ZipEntryInput { name: b"c", data: &[b'x'; 2000], level: 6, ..first };
        let mut bytes = zip(&[first, extra]);
        // A bad declaration must not turn a zero remaining budget into unlimited inflation.
        let last = bytes.len() - 22 - 47;
        bytes[last + 24..last + 28].fill(0);
        let entries = zip_index(&bytes, 4).unwrap();
        assert_eq!(entries[0].read(&bytes).unwrap(), b"abcd");
        assert_eq!(entries[1].read(&bytes), Err(CompressError::OutputLimitExceeded));
        assert_eq!(entries[0].read(&[]), Err(CompressError::InvalidZip));
        bytes[31] ^= 1;
        assert_eq!(entries[0].read(&bytes), Err(CompressError::ChecksumMismatch));
        bytes[30] ^= 1;
        assert_eq!(zip_index(&bytes, 4).unwrap_err(), CompressError::InvalidZip);
    }

    #[test]
    fn overlapping_lz77_copy_distances() {
        for pat in [b"x".as_slice(), b"ab", b"abc", b"abcd", b"1234567"] {
            let data: Vec<u8> = pat.iter().copied().cycle().take(5000).collect();
            let comp = deflate_raw(&data, 9);
            assert!(comp.len() < 128);
            assert_eq!(inflate_raw(&comp, 0).unwrap(), data);
        }
    }
}
