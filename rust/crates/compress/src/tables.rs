//! RFC 1951 DEFLATE constant tables.

/// Order of code-length alphabet symbols in dynamic Huffman headers (RFC 1951 §3.2.7).
pub const CLEN_ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];

/// Base lengths for symbols 257..=285.
pub const LEN_BASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];

/// Extra bits for length symbols 257..=285.
pub const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];

/// Base distances for distance codes 0..=29.
pub const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];

/// Extra bits for distance codes 0..=29.
pub const DIST_EXTRA: [u8; 30] =
    [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Fixed Huffman literal/length code lengths (RFC 1951 §3.2.6).
pub const fn fixed_lit_lengths() -> [u8; 288] {
    let mut lens = [0u8; 288];
    let mut i = 0;
    while i <= 143 {
        lens[i] = 8;
        i += 1;
    }
    while i <= 255 {
        lens[i] = 9;
        i += 1;
    }
    while i <= 279 {
        lens[i] = 7;
        i += 1;
    }
    while i <= 287 {
        lens[i] = 8;
        i += 1;
    }
    lens
}

/// Fixed Huffman distance code lengths (RFC 1951 §3.2.6).
pub const FIXED_DIST_LENGTHS: [u8; 32] = [5u8; 32];

/// Reverses the lowest `bits` bits of `code` (`1 <= bits <= 15`).
#[inline]
pub const fn reverse_bits(code: u32, bits: usize) -> u32 {
    code.reverse_bits() >> (32 - bits)
}
