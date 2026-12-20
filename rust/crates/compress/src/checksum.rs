//! IEEE 802.3 CRC-32 and RFC 1950 Adler-32 checksums.

const fn build_crc32_table() -> [u32; 256] {
    let mut table = [0u32; 256];
    let mut i = 0;
    while i < 256 {
        let mut c = i as u32;
        let mut k = 0;
        while k < 8 {
            c = if (c & 1) != 0 { 0xedb8_8320 ^ (c >> 1) } else { c >> 1 };
            k += 1;
        }
        table[i] = c;
        i += 1;
    }
    table
}

const fn crc32_tables() -> [[u32; 256]; 8] {
    let mut tables = [[0; 256]; 8];
    tables[0] = build_crc32_table();
    let mut j = 1;
    while j < tables.len() {
        let mut i = 0;
        while i < 256 {
            let c = tables[j - 1][i];
            tables[j][i] = tables[0][(c & 255) as usize] ^ (c >> 8);
            i += 1;
        }
        j += 1;
    }
    tables
}
static TABLES: std::sync::OnceLock<[[u32; 256]; 8]> = std::sync::OnceLock::new();

/// Computes the IEEE 802.3 CRC-32 checksum of `data`.
pub fn crc32(data: &[u8]) -> u32 {
    crc32_extend(0, data)
}

pub(crate) fn crc32_extend(current: u32, data: &[u8]) -> u32 {
    let tables = TABLES.get_or_init(crc32_tables);
    let mut c = !current;
    // Each row includes the effect of one more following byte. Explicit
    // little-endian lanes support unaligned input on every target.
    let (blocks, tail) = data.as_chunks::<8>();
    for block in blocks {
        let first = (c ^ u32::from_le_bytes([block[0], block[1], block[2], block[3]])).to_le_bytes();
        c = tables[7][usize::from(first[0])]
            ^ tables[6][usize::from(first[1])]
            ^ tables[5][usize::from(first[2])]
            ^ tables[4][usize::from(first[3])]
            ^ tables[3][usize::from(block[4])]
            ^ tables[2][usize::from(block[5])]
            ^ tables[1][usize::from(block[6])]
            ^ tables[0][usize::from(block[7])];
    }
    for &b in tail {
        c = tables[0][((c ^ u32::from(b)) & 255) as usize] ^ (c >> 8);
    }
    !c
}

/// Computes the RFC 1950 Adler-32 checksum of `data`.
pub fn adler32(data: &[u8]) -> u32 {
    const MOD: u32 = 65521;
    // Largest n such that 255*n*(n+1)/2 + (n+1)*(MOD-1) <= u32::MAX.
    const NMAX: usize = 5552;
    let mut s1: u32 = 1;
    let mut s2: u32 = 0;
    for chunk in data.chunks(NMAX) {
        for &b in chunk {
            s1 += u32::from(b);
            s2 += s1;
        }
        s1 %= MOD;
        s2 %= MOD;
    }
    (s2 << 16) | s1
}

#[cfg(test)]
mod tests {
    use super::*;
    fn original(current: u32, data: &[u8]) -> u32 {
        const BYTE: [u32; 256] = build_crc32_table();
        let mut c = !current;
        for &b in data {
            c = BYTE[((c ^ u32::from(b)) & 255) as usize] ^ (c >> 8);
        }
        !c
    }
    #[test]
    fn every_tail_alignment_and_stream_boundary_matches_byte_reader() {
        let mut v = 1234567u32;
        let src: Vec<u8> = (0..200011)
            .map(|_| {
                v = v.wrapping_mul(1664525).wrapping_add(1013904223);
                (v >> 24) as u8
            })
            .collect();
        for start in 0..16 {
            for n in 0..=96 {
                let bytes = &src[start..start + n];
                assert_eq!(crc32(bytes), original(0, bytes));
                let seed = 0x456789ab;
                let wanted = original(seed, bytes);
                for i in 0..=n {
                    let (a, b) = bytes.split_at(i);
                    assert_eq!(crc32_extend(crc32_extend(seed, a), b), wanted);
                }
            }
        }
        let expected = original(0, &src);
        for n in [1, 2, 3, 7, 8, 9, 17, 4095, 16384, 65535, 65536, 65537, src.len()] {
            assert_eq!(src.chunks(n).fold(0, crc32_extend), expected);
        }
    }
}
