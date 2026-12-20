//! RFC 1951 raw DEFLATE inflater with hard output-size capping.

use crate::CompressError;
use crate::tables::{
    CLEN_ORDER, DIST_BASE, DIST_EXTRA, FIXED_DIST_LENGTHS, LEN_BASE, LEN_EXTRA, fixed_lit_lengths, reverse_bits,
};

const MAX_BITS: usize = 15;
const FAST_BITS: usize = 9;
const FAST_SIZE: usize = 1 << FAST_BITS;
const FAST_MASK: u64 = (FAST_SIZE as u64) - 1;

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit_buf: u64,
    bit_cnt: u32,
}

impl<'a> BitReader<'a> {
    #[inline]
    const fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0, bit_buf: 0, bit_cnt: 0 }
    }

    #[inline]
    fn fill(&mut self) {
        while self.bit_cnt <= 56 && self.pos < self.data.len() {
            self.bit_buf |= u64::from(self.data[self.pos]) << self.bit_cnt;
            self.pos += 1;
            self.bit_cnt += 8;
        }
    }

    #[inline]
    fn read_bits(&mut self, n: u32) -> Result<u32, CompressError> {
        if n == 0 {
            return Ok(0);
        }
        if self.bit_cnt < n {
            self.fill();
            if self.bit_cnt < n {
                return Err(CompressError::CorruptStream);
            }
        }
        let val = (self.bit_buf & ((1u64 << n) - 1)) as u32;
        self.bit_buf >>= n;
        self.bit_cnt -= n;
        Ok(val)
    }

    /// Discards remaining bits in the current byte and rewinds any whole bytes
    /// buffered ahead of the bit cursor.
    #[inline]
    fn align_byte(&mut self) {
        let discard = self.bit_cnt & 7;
        self.bit_buf >>= discard;
        self.bit_cnt -= discard;
        let whole_bytes = (self.bit_cnt / 8) as usize;
        self.pos -= whole_bytes;
        self.bit_buf = 0;
        self.bit_cnt = 0;
    }

    #[inline]
    fn read_u16_le(&mut self) -> Result<u16, CompressError> {
        if self.pos + 2 > self.data.len() {
            return Err(CompressError::CorruptStream);
        }
        let v = u16::from_le_bytes([self.data[self.pos], self.data[self.pos + 1]]);
        self.pos += 2;
        Ok(v)
    }

    #[inline]
    fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], CompressError> {
        if self.pos + len > self.data.len() {
            return Err(CompressError::CorruptStream);
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }
}

struct HuffTable {
    fast: [u32; FAST_SIZE],
    counts: [u16; MAX_BITS + 1],
    first_code: [u32; MAX_BITS + 1],
    first_sym: [u16; MAX_BITS + 1],
    symbols: [u16; 288],
    max_len: u8,
}

impl HuffTable {
    fn build(lengths: &[u8]) -> Result<Self, CompressError> {
        let mut counts = [0u16; MAX_BITS + 1];
        let mut max_len = 0u8;
        for &len in lengths {
            if len > MAX_BITS as u8 {
                return Err(CompressError::CorruptStream);
            }
            if len > 0 {
                counts[usize::from(len)] += 1;
                if len > max_len {
                    max_len = len;
                }
            }
        }

        let mut table = Self {
            fast: [0u32; FAST_SIZE],
            counts,
            first_code: [0u32; MAX_BITS + 1],
            first_sym: [0u16; MAX_BITS + 1],
            symbols: [0u16; 288],
            max_len,
        };

        if max_len == 0 {
            return Ok(table);
        }

        // Check for over-subscribed code tree (RFC 1951 §3.2.2).
        let mut left: i32 = 1;
        for &count in &counts[1..=MAX_BITS] {
            left = (left << 1) - i32::from(count);
            if left < 0 {
                return Err(CompressError::CorruptStream);
            }
        }

        let mut code = 0u32;
        let mut sym_idx = 0u16;
        for (bits, &count) in counts.iter().enumerate().skip(1) {
            code <<= 1;
            table.first_code[bits] = code;
            table.first_sym[bits] = sym_idx;
            code += u32::from(count);
            sym_idx += count;
        }

        let mut next_sym = table.first_sym;
        let mut next_code = table.first_code;
        for (sym, &len) in lengths.iter().enumerate() {
            if len == 0 {
                continue;
            }
            let b = usize::from(len);
            let idx = usize::from(next_sym[b]);
            table.symbols[idx] = sym as u16;
            next_sym[b] += 1;

            let c = next_code[b];
            next_code[b] += 1;

            if b <= FAST_BITS {
                let rev = reverse_bits(c, b) as usize;
                let entry = ((b as u32) << 16) | (sym as u32);
                let step = 1usize << b;
                let mut slot = rev;
                while slot < FAST_SIZE {
                    table.fast[slot] = entry;
                    slot += step;
                }
            }
        }

        Ok(table)
    }

    #[inline]
    fn decode(&self, br: &mut BitReader<'_>) -> Result<u16, CompressError> {
        if self.max_len == 0 {
            return Err(CompressError::CorruptStream);
        }
        if br.bit_cnt < u32::from(self.max_len) {
            br.fill();
        }
        let peek = (br.bit_buf & FAST_MASK) as usize;
        let entry = self.fast[peek];
        if entry != 0 {
            let len = entry >> 16;
            if len > br.bit_cnt {
                return Err(CompressError::CorruptStream);
            }
            br.bit_buf >>= len;
            br.bit_cnt -= len;
            return Ok((entry & 0xffff) as u16);
        }

        if usize::from(self.max_len) <= FAST_BITS {
            return Err(CompressError::CorruptStream);
        }

        let mut code = 0u32;
        let mut bits_in = br.bit_buf;
        let mut len = 0u32;
        let max_len = u32::from(self.max_len);
        while len < max_len {
            if len >= br.bit_cnt {
                return Err(CompressError::CorruptStream);
            }
            code = (code << 1) | ((bits_in & 1) as u32);
            bits_in >>= 1;
            len += 1;
            let b = len as usize;
            let count = u32::from(self.counts[b]);
            if count > 0 {
                let first = self.first_code[b];
                if code >= first && code - first < count {
                    let idx = usize::from(self.first_sym[b]) + (code - first) as usize;
                    br.bit_buf >>= len;
                    br.bit_cnt -= len;
                    return Ok(self.symbols[idx]);
                }
            }
        }
        Err(CompressError::CorruptStream)
    }
}

fn decode_huffman_block<const WINDOWED: bool>(
    br: &mut BitReader<'_>,
    lit_table: &HuffTable,
    dist_table: &HuffTable,
    out: &mut Vec<u8>,
    max_output_bytes: usize,
    pause: usize,
) -> Result<bool, CompressError> {
    loop {
        if WINDOWED && out.len() >= pause {
            return Ok(false);
        }
        let sym = lit_table.decode(br)?;
        if sym < 256 {
            if out.len() >= max_output_bytes {
                return Err(CompressError::OutputLimitExceeded);
            }
            out.push(sym as u8);
        } else if sym == 256 {
            return Ok(true);
        } else {
            let len_idx = usize::from(sym - 257);
            if len_idx >= LEN_BASE.len() {
                return Err(CompressError::CorruptStream);
            }
            let extra = u32::from(LEN_EXTRA[len_idx]);
            let length = usize::from(LEN_BASE[len_idx]) + br.read_bits(extra)? as usize;

            let dist_sym = usize::from(dist_table.decode(br)?);
            if dist_sym >= DIST_BASE.len() {
                return Err(CompressError::CorruptStream);
            }
            let dist_extra = u32::from(DIST_EXTRA[dist_sym]);
            let dist = usize::from(DIST_BASE[dist_sym]) + br.read_bits(dist_extra)? as usize;

            if dist == 0 || dist > out.len() {
                return Err(CompressError::CorruptStream);
            }
            if out.len().saturating_add(length) > max_output_bytes {
                return Err(CompressError::OutputLimitExceeded);
            }

            let start = out.len() - dist;
            if dist >= length {
                out.extend_from_within(start..start + length);
            } else if dist == 1 {
                let byte = out[start];
                out.resize(out.len() + length, byte);
            } else {
                out.reserve(length);
                let mut copied = 0;
                while copied < length {
                    let chunk = dist.min(length - copied);
                    let src = out.len() - dist;
                    out.extend_from_within(src..src + chunk);
                    copied += chunk;
                }
            }
        }
    }
}

fn decode_dynamic_tables(br: &mut BitReader<'_>) -> Result<(HuffTable, HuffTable), CompressError> {
    let hlit = br.read_bits(5)? as usize + 257;
    let hdist = br.read_bits(5)? as usize + 1;
    let hclen = br.read_bits(4)? as usize + 4;
    if hlit > 286 || hdist > 30 {
        return Err(CompressError::CorruptStream);
    }

    let mut clen_lens = [0u8; 19];
    for &idx in &CLEN_ORDER[..hclen] {
        clen_lens[idx] = br.read_bits(3)? as u8;
    }
    let clen_table = HuffTable::build(&clen_lens)?;

    let total = hlit + hdist;
    let mut lengths = [0u8; 286 + 30];
    let mut i = 0;
    while i < total {
        let sym = clen_table.decode(br)?;
        match sym {
            0..=15 => {
                lengths[i] = sym as u8;
                i += 1;
            }
            16 => {
                if i == 0 {
                    return Err(CompressError::CorruptStream);
                }
                let repeat = br.read_bits(2)? as usize + 3;
                if i + repeat > total {
                    return Err(CompressError::CorruptStream);
                }
                let prev = lengths[i - 1];
                lengths[i..i + repeat].fill(prev);
                i += repeat;
            }
            17 => {
                let repeat = br.read_bits(3)? as usize + 3;
                if i + repeat > total {
                    return Err(CompressError::CorruptStream);
                }
                lengths[i..i + repeat].fill(0);
                i += repeat;
            }
            18 => {
                let repeat = br.read_bits(7)? as usize + 11;
                if i + repeat > total {
                    return Err(CompressError::CorruptStream);
                }
                lengths[i..i + repeat].fill(0);
                i += repeat;
            }
            _ => return Err(CompressError::CorruptStream),
        }
    }

    // RFC 1951 §3.2.7: end-of-block symbol (256) must have a nonzero length.
    if lengths[256] == 0 {
        return Err(CompressError::CorruptStream);
    }

    let lit_table = HuffTable::build(&lengths[..hlit])?;
    let dist_table = HuffTable::build(&lengths[hlit..total])?;
    Ok((lit_table, dist_table))
}

#[derive(Clone, Copy)]
enum Block {
    Header,
    Fixed,
    Dynamic,
}

type Tables = (HuffTable, HuffTable);

/// Resumes on a symbol boundary. Both full and windowed reads use the
/// same block decoder, including dynamic-code and distance validation.
pub(crate) struct Inflater<'a> {
    br: BitReader<'a>,
    fixed: Option<Tables>,
    dynamic: Option<Tables>,
    block: Block,
    last: bool,
}

impl<'a> Inflater<'a> {
    pub(crate) fn new(input: &'a [u8]) -> Self {
        Self { br: BitReader::new(input), fixed: None, dynamic: None, block: Block::Header, last: false }
    }

    /// The limit and the yield point include any history already in
    /// `out`. A stored block or copy operation can straddle the yield
    /// point, but never the hard limit. True means end of stream.
    pub(crate) fn pump<const WINDOWED: bool>(
        &mut self,
        out: &mut Vec<u8>,
        limit: usize,
        pause: usize,
    ) -> Result<bool, CompressError> {
        loop {
            if WINDOWED && out.len() >= pause {
                return Ok(false);
            }
            if matches!(self.block, Block::Header) {
                self.last = self.br.read_bits(1)? != 0;
                match self.br.read_bits(2)? {
                    0 => {
                        self.br.align_byte();
                        let len = self.br.read_u16_le()?;
                        if len != !self.br.read_u16_le()? {
                            return Err(CompressError::CorruptStream);
                        }
                        let len = usize::from(len);
                        if out.len().saturating_add(len) > limit {
                            return Err(CompressError::OutputLimitExceeded);
                        }
                        out.extend_from_slice(self.br.read_bytes(len)?);
                    }
                    1 => {
                        if self.fixed.is_none() {
                            self.fixed =
                                Some((HuffTable::build(&fixed_lit_lengths())?, HuffTable::build(&FIXED_DIST_LENGTHS)?));
                        }
                        self.block = Block::Fixed;
                    }
                    2 => {
                        self.dynamic = Some(decode_dynamic_tables(&mut self.br)?);
                        self.block = Block::Dynamic;
                    }
                    _ => return Err(CompressError::CorruptStream),
                }
            }
            let tables = match self.block {
                Block::Header => None,
                Block::Fixed => self.fixed.as_ref(),
                Block::Dynamic => self.dynamic.as_ref(),
            };
            if let Some((lit, dist)) = tables
                && !decode_huffman_block::<WINDOWED>(&mut self.br, lit, dist, out, limit, pause)?
            {
                return Ok(false);
            }
            if self.last {
                self.br.align_byte();
                return Ok(true);
            }
            self.block = Block::Header;
        }
    }
}

/// Inflates a raw RFC 1951 DEFLATE stream, returning `(decompressed, bytes_consumed)`.
///
/// When `max_output_bytes > 0`, returns `CompressError::OutputLimitExceeded`
/// as soon as output would exceed the cap without allocating past it.
pub fn inflate_raw_with_consumed(input: &[u8], max_output_bytes: usize) -> Result<(Vec<u8>, usize), CompressError> {
    let initial_cap = if max_output_bytes > 0 {
        input.len().saturating_mul(2).min(max_output_bytes)
    } else {
        input.len().saturating_mul(2).min(1024 * 1024)
    };
    let mut out = Vec::with_capacity(initial_cap);
    let mut decoder = Inflater::new(input);
    let limit = if max_output_bytes == 0 { usize::MAX } else { max_output_bytes };
    decoder.pump::<false>(&mut out, limit, 0)?;
    Ok((out, decoder.br.pos))
}

/// Inflates a raw RFC 1951 DEFLATE stream.
///
/// When `max_output_bytes > 0`, returns `CompressError::OutputLimitExceeded`
/// if the decompressed output would exceed `max_output_bytes`.
pub fn inflate_raw(input: &[u8], max_output_bytes: usize) -> Result<Vec<u8>, CompressError> {
    let (out, _) = inflate_raw_with_consumed(input, max_output_bytes)?;
    Ok(out)
}
