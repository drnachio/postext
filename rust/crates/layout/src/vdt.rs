//! Compact Flat-Buffer VDT wire-format primitives (#2408).
//!
//! Provides fast 64-bit FNV-1a frame integrity hashing, header validation,
//! delta + zigzag + LEB128 varint encoding for monotonic `sourceMap` / integer
//! streams, and bulk IEEE-754 little-endian f64 packing.

pub mod compact;

/// 4-byte magic header `"PVDT"`.
pub const PVDT_MAGIC: [u8; 4] = *b"PVDT";

/// Wire-format version 1.
pub const PVDT_VERSION: u16 = 1;

/// Fixed frame header size in bytes:
/// - `0..4`: magic `"PVDT"`
/// - `4..6`: version (`u16` LE)
/// - `6..8`: flags (`u16` LE, bit 0 = has FNV-1a64 checksum)
/// - `8..16`: checksum (`u64` LE over bytes `16..`)
/// - `16..20`: payload length (`u32` LE)
pub const PVDT_HEADER_LEN: usize = 20;

/// Flag indicating bytes `8..16` hold the FNV-1a64 checksum of bytes `16..`.
pub const PVDT_FLAG_CHECKSUM: u16 = 1 << 0;

/// 64-bit FNV-1a hash over `bytes` (deterministic, zero-dependency, fast on WASM).
#[inline]
pub fn vdt_fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf29ce484222325;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x00000100000001b3);
    }
    hash
}

/// Validates a `PVDT` frame header and (when `PVDT_FLAG_CHECKSUM` is set)
/// verifies its 64-bit FNV-1a checksum against the frame body.
pub fn vdt_verify_frame(frame: &[u8]) -> bool {
    if frame.len() < PVDT_HEADER_LEN {
        return false;
    }
    if frame[0..4] != PVDT_MAGIC {
        return false;
    }
    let version = u16::from_le_bytes([frame[4], frame[5]]);
    if version != PVDT_VERSION {
        return false;
    }
    let flags = u16::from_le_bytes([frame[6], frame[7]]);
    let expected_payload_len = u32::from_le_bytes([frame[16], frame[17], frame[18], frame[19]]) as usize;
    if expected_payload_len != frame.len() - PVDT_HEADER_LEN {
        return false;
    }
    if (flags & PVDT_FLAG_CHECKSUM) != 0 {
        let stored =
            u64::from_le_bytes([frame[8], frame[9], frame[10], frame[11], frame[12], frame[13], frame[14], frame[15]]);
        let actual = vdt_fnv1a64(&frame[16..]);
        if stored != actual {
            return false;
        }
    }
    true
}

#[inline]
fn zigzag_encode(v: i32) -> u32 {
    ((v << 1) ^ (v >> 31)) as u32
}

#[inline]
fn zigzag_decode(v: u32) -> i32 {
    ((v >> 1) as i32) ^ (-((v & 1) as i32))
}

fn put_uint(out: &mut Vec<u8>, mut x: u32) {
    while x >= 0x80 {
        out.push((x as u8 & 0x7f) | 0x80);
        x >>= 7;
    }
    out.push(x as u8);
}

fn take_uint(input: &[u8], pos: &mut usize) -> Option<u32> {
    let mut x = 0;
    for shift in [0, 7, 14, 21, 28] {
        let b = *input.get(*pos)?;
        *pos += 1;
        if shift == 28 && b > 0x0f {
            return None;
        }
        x |= ((b & 0x7f) as u32) << shift;
        if b & 0x80 == 0 {
            return Some(x);
        }
    }
    None
}

fn put_delta(out: &mut Vec<u8>, prev: &mut i32, v: i32) {
    put_uint(out, zigzag_encode(v.wrapping_sub(*prev)));
    *prev = v;
}

fn take_delta(input: &[u8], pos: &mut usize, prev: &mut i32) -> Option<i32> {
    *prev = prev.wrapping_add(zigzag_decode(take_uint(input, pos)?));
    Some(*prev)
}

/// Encodes a slice of `i32` values (such as `sourceMap` offsets) using delta +
/// zigzag + unsigned LEB128 varints into `out`.
pub fn vdt_delta_encode_i32(input: &[i32], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(input.len() + input.len() / 4);
    let mut prev: i32 = 0;
    for &v in input {
        put_delta(out, &mut prev, v);
    }
}

/// Decodes `count` delta+zigzag+LEB128 `i32` values from `input` into `out`.
/// Returns `true` if `count` values were cleanly decoded.
pub fn vdt_delta_decode_i32(input: &[u8], count: usize, out: &mut Vec<i32>) -> bool {
    out.clear();
    if count > input.len() || out.try_reserve(count).is_err() {
        return false;
    }
    let mut pos = 0_usize;
    let mut prev: i32 = 0;
    for _ in 0..count {
        let Some(v) = take_delta(input, &mut pos, &mut prev) else { return false };
        out.push(v);
    }
    true
}

/// Packs IEEE-754 `f64` values as little-endian bytes.
pub fn vdt_pack_f64s(input: &[f64], out: &mut Vec<u8>) {
    out.clear();
    out.reserve(input.len() * 8);
    for &v in input {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Unpacks `count` IEEE-754 little-endian `f64` values from `input`.
pub fn vdt_unpack_f64s(input: &[u8], count: usize, out: &mut Vec<f64>) -> bool {
    let need = count.saturating_mul(8);
    if input.len() < need {
        return false;
    }
    out.clear();
    out.reserve(count);
    for chunk in input[..need].as_chunks::<8>().0 {
        out.push(f64::from_le_bytes(*chunk));
    }
    true
}
