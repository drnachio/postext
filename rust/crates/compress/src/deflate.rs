//! RFC 1951 raw DEFLATE compressor (hash-chain LZ77 + optimal stored/fixed/dynamic Huffman).

use crate::tables::{
    CLEN_ORDER, DIST_BASE, DIST_EXTRA, FIXED_DIST_LENGTHS, LEN_BASE, LEN_EXTRA, fixed_lit_lengths, reverse_bits,
};

mod runs;
pub(crate) use runs::append_runs;

const W_SIZE: usize = 32_768;
const W_MASK: usize = W_SIZE - 1;
const HASH_BITS: usize = 15;
const HASH_SIZE: usize = 1 << HASH_BITS;
const HASH_MASK: usize = HASH_SIZE - 1;
const MIN_MATCH: usize = 3;
const MAX_MATCH: usize = 258;
const MAX_BLOCK_TOKENS: usize = 32_768;
const MAX_STORED_BLOCK: usize = 65_535;

struct BitWriter<'a> {
    out: &'a mut Vec<u8>,
    bit_buf: u64,
    bit_cnt: u32,
}

impl<'a> BitWriter<'a> {
    fn new(out: &'a mut Vec<u8>) -> Self {
        Self { out, bit_buf: 0, bit_cnt: 0 }
    }

    #[inline]
    fn write_bits(&mut self, bits: u32, count: u32) {
        if count == 0 {
            return;
        }
        self.bit_buf |= u64::from(bits) << self.bit_cnt;
        self.bit_cnt += count;
        // At most 31 bits wait here, and a code adds 15.
        if self.bit_cnt >= 32 {
            self.out.extend_from_slice(&(self.bit_buf as u32).to_le_bytes());
            self.bit_buf >>= 32;
            self.bit_cnt -= 32;
        }
    }

    #[inline]
    fn align_byte(&mut self) {
        let bytes = self.bit_cnt.div_ceil(8) as usize;
        self.out.extend_from_slice(&self.bit_buf.to_le_bytes()[..bytes]);
        self.bit_buf = 0;
        self.bit_cnt = 0;
    }

    fn write_bytes_aligned(&mut self, bytes: &[u8]) {
        self.align_byte();
        self.out.extend_from_slice(bytes);
    }

    fn finish(mut self) {
        self.align_byte();
    }
}

#[derive(Clone, Copy)]
struct LevelConfig {
    max_chain: usize,
    nice_len: usize,
    good_len: usize,
    lazy: bool,
}

const fn level_config(level: u8) -> LevelConfig {
    match level {
        1 => LevelConfig { max_chain: 4, nice_len: 16, good_len: 4, lazy: false },
        2 => LevelConfig { max_chain: 8, nice_len: 24, good_len: 6, lazy: false },
        3 => LevelConfig { max_chain: 16, nice_len: 32, good_len: 8, lazy: false },
        4 => LevelConfig { max_chain: 16, nice_len: 48, good_len: 8, lazy: true },
        5 => LevelConfig { max_chain: 32, nice_len: 64, good_len: 12, lazy: true },
        6 => LevelConfig { max_chain: 64, nice_len: 128, good_len: 16, lazy: true },
        7 => LevelConfig { max_chain: 128, nice_len: 128, good_len: 32, lazy: true },
        8 => LevelConfig { max_chain: 256, nice_len: 258, good_len: 64, lazy: true },
        _ => LevelConfig { max_chain: 512, nice_len: 258, good_len: 128, lazy: true },
    }
}

#[inline]
fn hash3(data: &[u8], pos: usize) -> usize {
    ((usize::from(data[pos]) << 10) ^ (usize::from(data[pos + 1]) << 5) ^ usize::from(data[pos + 2])) & HASH_MASK
}

#[inline]
fn length_code(len: usize) -> (usize, u8, u32) {
    if len == 258 {
        return (285, 0, 0);
    }
    let mut lo = 0usize;
    let mut hi = 28usize;
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if usize::from(LEN_BASE[mid]) <= len {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (257 + lo, LEN_EXTRA[lo], (len - usize::from(LEN_BASE[lo])) as u32)
}

#[inline]
fn dist_code(dist: usize) -> (usize, u8, u32) {
    let mut lo = 0usize;
    let mut hi = 29usize;
    while lo < hi {
        let mid = (lo + hi + 1) >> 1;
        if usize::from(DIST_BASE[mid]) <= dist {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    (lo, DIST_EXTRA[lo], (dist - usize::from(DIST_BASE[lo])) as u32)
}

/// Builds canonical bit-reversed Huffman codes from symbol code lengths.
fn build_canonical_codes(lengths: &[u8]) -> Vec<u16> {
    let mut bl_count = [0u16; 16];
    for &l in lengths {
        if l > 0 {
            bl_count[usize::from(l)] += 1;
        }
    }
    let mut next_code = [0u32; 16];
    let mut code = 0u32;
    for bits in 1..=15 {
        code = (code + u32::from(bl_count[bits - 1])) << 1;
        next_code[bits] = code;
    }
    let mut codes = vec![0u16; lengths.len()];
    for (sym, &l) in lengths.iter().enumerate() {
        if l > 0 {
            let b = usize::from(l);
            let c = next_code[b];
            next_code[b] += 1;
            codes[sym] = reverse_bits(c, b) as u16;
        }
    }
    codes
}

/// Builds optimal length-limited Huffman code lengths (`1..=max_bits`) for
/// symbols with nonzero frequency.
fn build_code_lengths(freqs: &[u32], max_bits: u8) -> Vec<u8> {
    let mut lens = vec![0u8; freqs.len()];
    let mut active: Vec<(u64, usize)> =
        freqs.iter().enumerate().filter_map(|(sym, &f)| (f > 0).then_some((u64::from(f), sym))).collect();

    if active.is_empty() {
        return lens;
    }
    if active.len() == 1 {
        lens[active[0].1] = 1;
        return lens;
    }

    // Tiny in-place shell sort (active.len() <= 286) to avoid pulling std's
    // large driftsort machinery into the WASM binary.
    let n = active.len();
    let mut gap = n / 2;
    while gap > 0 {
        for i in gap..n {
            let cur = active[i];
            let mut j = i;
            while j >= gap && active[j - gap] > cur {
                active[j] = active[j - gap];
                j -= gap;
            }
            active[j] = cur;
        }
        gap /= 2;
    }

    // Two-queue Huffman tree construction: leaf queue and internal node queue.
    let mut weights = vec![0u64; 2 * n - 1];
    let mut parent = vec![0usize; 2 * n - 1];
    for (i, &(w, _)) in active.iter().enumerate() {
        weights[i] = w;
    }

    let mut leaf_i = 0usize;
    let mut int_i = n;

    for node in n..(2 * n - 1) {
        let mut pick = || -> usize {
            let take_leaf = if leaf_i < n && int_i < node { weights[leaf_i] <= weights[int_i] } else { leaf_i < n };
            if take_leaf {
                let idx = leaf_i;
                leaf_i += 1;
                idx
            } else {
                let idx = int_i;
                int_i += 1;
                idx
            }
        };
        let c1 = pick();
        let c2 = pick();
        weights[node] = weights[c1] + weights[c2];
        parent[c1] = node;
        parent[c2] = node;
    }

    let root = 2 * n - 2;
    let mut depth = vec![0usize; 2 * n - 1];
    for i in (0..root).rev() {
        depth[i] = depth[parent[i]] + 1;
    }

    let max_b = usize::from(max_bits);
    let mut leaf_lens: Vec<usize> = depth[..n].iter().map(|&d| d.min(max_b)).collect();

    // Enforce Kraft equality sum(1 << (max_b - l_i)) == 1 << max_b.
    let limit = 1u64 << max_b;
    let mut kraft: u64 = leaf_lens.iter().map(|&l| 1u64 << (max_b - l)).sum();

    while kraft > limit {
        // Increment the longest length < max_b (smallest frequency among non-max leaves).
        if let Some(slot) = leaf_lens.iter_mut().find(|l| **l < max_b) {
            kraft -= 1u64 << (max_b - *slot - 1);
            *slot += 1;
        } else {
            break;
        }
    }

    while kraft < limit {
        let diff = limit - kraft;
        // Decrement the highest-frequency leaf whose delta fits in `diff`.
        let mut changed = false;
        for slot in leaf_lens.iter_mut().rev() {
            if *slot > 1 {
                let delta = 1u64 << (max_b - *slot);
                if delta <= diff {
                    *slot -= 1;
                    kraft += delta;
                    changed = true;
                    break;
                }
            }
        }
        if !changed {
            break;
        }
    }

    for (i, &(_, sym)) in active.iter().enumerate() {
        lens[sym] = leaf_lens[i] as u8;
    }
    lens
}

/// RLE-encodes combined literal/length + distance code lengths for dynamic headers.
fn rle_code_lengths(combined: &[u8]) -> (Vec<(u8, u8)>, [u32; 19]) {
    let mut ops: Vec<(u8, u8)> = Vec::with_capacity(combined.len());
    let mut freqs = [0u32; 19];
    let mut i = 0;
    while i < combined.len() {
        let v = combined[i];
        let mut run = 1usize;
        while i + run < combined.len() && combined[i + run] == v {
            run += 1;
        }
        if v == 0 {
            let mut rem = run;
            while rem >= 11 {
                let take = rem.min(138);
                ops.push((18, (take - 11) as u8));
                freqs[18] += 1;
                rem -= take;
            }
            if rem >= 3 {
                ops.push((17, (rem - 3) as u8));
                freqs[17] += 1;
                rem = 0;
            }
            for _ in 0..rem {
                ops.push((0, 0));
                freqs[0] += 1;
            }
        } else {
            ops.push((v, 0));
            freqs[usize::from(v)] += 1;
            let mut rem = run - 1;
            while rem >= 3 {
                let take = rem.min(6);
                ops.push((16, (take - 3) as u8));
                freqs[16] += 1;
                rem -= take;
            }
            for _ in 0..rem {
                ops.push((v, 0));
                freqs[usize::from(v)] += 1;
            }
        }
        i += run;
    }
    (ops, freqs)
}

fn write_stored_blocks(bw: &mut BitWriter<'_>, data: &[u8], final_chunk: bool) {
    if data.is_empty() {
        bw.write_bits(u32::from(final_chunk), 1);
        bw.write_bits(0, 2);
        bw.align_byte();
        bw.out.extend_from_slice(&[0, 0, 0xff, 0xff]);
        return;
    }
    let mut offset = 0;
    while offset < data.len() {
        let len = (data.len() - offset).min(MAX_STORED_BLOCK);
        let is_last = final_chunk && offset + len == data.len();
        bw.write_bits(u32::from(is_last), 1);
        bw.write_bits(0, 2);
        bw.align_byte();
        let len16 = len as u16;
        let nlen16 = !len16;
        bw.out.extend_from_slice(&len16.to_le_bytes());
        bw.out.extend_from_slice(&nlen16.to_le_bytes());
        bw.write_bytes_aligned(&data[offset..offset + len]);
        offset += len;
    }
}

/// Token encoding:
/// - Literal byte `b`: `b as u32` (dist == 0)
/// - Match `(len, dist)`: `((dist as u32) << 9) | (len as u32)` (`len` in `3..=258`, `dist` in `1..=32768`)
#[inline]
const fn tok_lit(b: u8) -> u32 {
    b as u32
}

#[inline]
const fn tok_match(len: usize, dist: usize) -> u32 {
    ((dist as u32) << 9) | (len as u32)
}

fn emit_tokens(
    bw: &mut BitWriter<'_>,
    tokens: &[u32],
    lit_codes: &[u16],
    lit_lens: &[u8],
    dist_codes: &[u16],
    dist_lens: &[u8],
) {
    for &tok in tokens {
        let dist = (tok >> 9) as usize;
        if dist == 0 {
            let sym = (tok & 0xff) as usize;
            bw.write_bits(u32::from(lit_codes[sym]), u32::from(lit_lens[sym]));
        } else {
            let len = (tok & 0x1ff) as usize;
            let (lsym, lextra, lval) = length_code(len);
            bw.write_bits(u32::from(lit_codes[lsym]), u32::from(lit_lens[lsym]));
            bw.write_bits(lval, u32::from(lextra));

            let (dsym, dextra, dval) = dist_code(dist);
            bw.write_bits(u32::from(dist_codes[dsym]), u32::from(dist_lens[dsym]));
            bw.write_bits(dval, u32::from(dextra));
        }
    }
    bw.write_bits(u32::from(lit_codes[256]), u32::from(lit_lens[256]));
}

fn flush_block(
    bw: &mut BitWriter<'_>,
    raw_block: &[u8],
    tokens: &[u32],
    lit_freqs: &mut [u32; 286],
    dist_freqs: &[u32; 30],
    is_final: bool,
) {
    lit_freqs[256] = 1;

    // 1. Stored block bit cost (including padding to next byte boundary).
    let stored_bits = if raw_block.len() <= MAX_STORED_BLOCK {
        let pad = (8 - ((bw.bit_cnt + 3) & 7)) & 7;
        3 + u64::from(pad) + 32 + (raw_block.len() as u64) * 8
    } else {
        u64::MAX
    };

    // Extra bits are identical across fixed and dynamic Huffman blocks.
    let mut extra_bits = 0u64;
    for i in 0..29 {
        extra_bits += u64::from(lit_freqs[257 + i]) * u64::from(LEN_EXTRA[i]);
    }
    for i in 0..30 {
        extra_bits += u64::from(dist_freqs[i]) * u64::from(DIST_EXTRA[i]);
    }

    // 2. Fixed Huffman bit cost.
    let fixed_lit_lens = fixed_lit_lengths();
    let mut fixed_bits = 3 + extra_bits;
    for i in 0..286 {
        fixed_bits += u64::from(lit_freqs[i]) * u64::from(fixed_lit_lens[i]);
    }
    for &f in dist_freqs {
        fixed_bits += u64::from(f) * 5;
    }

    // 3. Dynamic Huffman tables and exact bit cost.
    let dyn_lit_lens = build_code_lengths(lit_freqs, 15);
    let dyn_dist_lens = build_code_lengths(dist_freqs, 15);

    let mut hlit = 286usize;
    while hlit > 257 && dyn_lit_lens[hlit - 1] == 0 {
        hlit -= 1;
    }
    let mut hdist = 30usize;
    while hdist > 1 && dyn_dist_lens[hdist - 1] == 0 {
        hdist -= 1;
    }

    let mut combined = Vec::with_capacity(hlit + hdist);
    combined.extend_from_slice(&dyn_lit_lens[..hlit]);
    combined.extend_from_slice(&dyn_dist_lens[..hdist]);

    let (rle_ops, clen_freqs) = rle_code_lengths(&combined);
    let clen_lens = build_code_lengths(&clen_freqs, 7);

    let mut hclen = 19usize;
    while hclen > 4 && clen_lens[CLEN_ORDER[hclen - 1]] == 0 {
        hclen -= 1;
    }

    let mut dyn_bits: u64 = 3 + 5 + 5 + 4 + (hclen as u64) * 3 + extra_bits;
    for &(sym, _) in &rle_ops {
        dyn_bits += u64::from(clen_lens[usize::from(sym)]);
        match sym {
            16 => dyn_bits += 2,
            17 => dyn_bits += 3,
            18 => dyn_bits += 7,
            _ => {}
        }
    }
    for i in 0..hlit {
        dyn_bits += u64::from(lit_freqs[i]) * u64::from(dyn_lit_lens[i]);
    }
    for i in 0..hdist {
        dyn_bits += u64::from(dist_freqs[i]) * u64::from(dyn_dist_lens[i]);
    }

    if stored_bits <= fixed_bits && stored_bits <= dyn_bits {
        write_stored_blocks(bw, raw_block, is_final);
    } else if fixed_bits <= dyn_bits {
        bw.write_bits(u32::from(is_final), 1);
        bw.write_bits(1, 2);
        let lit_codes = build_canonical_codes(&fixed_lit_lens);
        let dist_codes = build_canonical_codes(&FIXED_DIST_LENGTHS);
        emit_tokens(bw, tokens, &lit_codes, &fixed_lit_lens, &dist_codes, &FIXED_DIST_LENGTHS);
    } else {
        bw.write_bits(u32::from(is_final), 1);
        bw.write_bits(2, 2);
        bw.write_bits((hlit - 257) as u32, 5);
        bw.write_bits((hdist - 1) as u32, 5);
        bw.write_bits((hclen - 4) as u32, 4);
        for &idx in &CLEN_ORDER[..hclen] {
            bw.write_bits(u32::from(clen_lens[idx]), 3);
        }
        let clen_codes = build_canonical_codes(&clen_lens);
        for &(sym, extra_val) in &rle_ops {
            let s = usize::from(sym);
            bw.write_bits(u32::from(clen_codes[s]), u32::from(clen_lens[s]));
            match sym {
                16 => bw.write_bits(u32::from(extra_val), 2),
                17 => bw.write_bits(u32::from(extra_val), 3),
                18 => bw.write_bits(u32::from(extra_val), 7),
                _ => {}
            }
        }
        let lit_codes = build_canonical_codes(&dyn_lit_lens);
        let dist_codes = build_canonical_codes(&dyn_dist_lens);
        emit_tokens(bw, tokens, &lit_codes, &dyn_lit_lens, &dist_codes, &dyn_dist_lens);
    }
}

#[inline]
fn pair(data: &[u8], at: usize) -> u16 {
    data.get(at..).and_then(|d| d.first_chunk()).map_or(0, |b| u16::from_le_bytes(*b))
}

/// How many bytes two slices have in common at their start.
#[inline]
fn common(a: &[u8], b: &[u8]) -> usize {
    let (x, y) = (a.as_chunks::<8>(), b.as_chunks::<8>());
    for (i, (p, q)) in x.0.iter().zip(y.0).enumerate() {
        let other = u64::from_le_bytes(*p) ^ u64::from_le_bytes(*q);
        if other != 0 {
            return i * 8 + (other.trailing_zeros() / 8) as usize;
        }
    }
    let done = x.0.len().min(y.0.len()) * 8;
    done + a[done..].iter().zip(&b[done..]).take_while(|(p, q)| p == q).count()
}

fn find_longest_match(
    input: &[u8],
    pos: usize,
    mut chain_head: u32,
    prev: &[u32; W_SIZE],
    max_chain: usize,
    nice_len: usize,
    prev_len: usize,
) -> (usize, usize) {
    let max_len = (input.len() - pos).min(MAX_MATCH);
    if max_len < MIN_MATCH || prev_len >= max_len {
        return (0, 0);
    }
    let nice = nice_len.min(max_len);
    let mut best_len = prev_len.max(MIN_MATCH - 1);
    let mut best_dist = 0usize;
    let limit = pos.saturating_sub(W_SIZE);
    let mut steps = max_chain;

    // A longer match has the same first two bytes and the same two bytes
    // where the best one ends.
    let here = &input[pos..pos + max_len];
    let start = pair(input, pos);
    let mut end = pair(input, pos + best_len - 1);

    while chain_head != 0 && steps > 0 {
        let cand = (chain_head - 1) as usize;
        if cand < limit || cand >= pos {
            break;
        }
        steps -= 1;

        if pair(input, cand + best_len - 1) == end && pair(input, cand) == start {
            let mlen = common(here, &input[cand..cand + max_len]);
            if mlen > best_len {
                best_len = mlen;
                best_dist = pos - cand;
                if best_len >= nice {
                    break;
                }
                end = pair(input, pos + best_len - 1);
            }
        }

        let next = prev[cand & W_MASK];
        if next >= chain_head {
            break;
        }
        chain_head = next;
    }

    if best_dist > 0 && best_len >= MIN_MATCH { (best_len, best_dist) } else { (0, 0) }
}

/// Compresses `input` into a raw RFC 1951 DEFLATE stream.
///
/// `level == 0` writes stored (uncompressed) blocks; `1..=9` compresses with
/// hash-chain LZ77 and optimal stored/fixed/dynamic Huffman block selection.
pub fn deflate_raw(input: &[u8], level: u8) -> Vec<u8> {
    deflate_with(input, level, &mut Workspace::default())
}

/// ZIP and zlib writers can share allocations across independent streams.
#[derive(Default)]
pub(crate) struct Workspace {
    /// The last place of each hash.
    head: Option<Box<[u32; HASH_SIZE]>>,
    /// The place before each one with the same hash.
    prev: Option<Box<[u32; W_SIZE]>>,
    tokens: Vec<u32>,
}

/// A table that never stands on the stack.
fn zeros<const N: usize>() -> Box<[u32; N]> {
    vec![0; N].into_boxed_slice().try_into().unwrap_or_else(|_| unreachable!("the length is N"))
}

pub(crate) fn deflate_with(input: &[u8], level: u8, buffers: &mut Workspace) -> Vec<u8> {
    let mut out = Vec::with_capacity(capacity(input.len(), level));
    append(input, level, buffers, &mut out);
    out
}

/// Size hint for the DEFLATE payload, excluding any container fields.
pub(crate) fn capacity(len: usize, level: u8) -> usize {
    if level == 0 {
        len + (len / MAX_STORED_BLOCK + 1) * 5
    } else if len == 0 {
        2
    } else {
        len / 2 + 64
    }
}

/// Append one complete byte-aligned member. Any prefix belongs to the caller.
pub(crate) fn append(input: &[u8], level: u8, buffers: &mut Workspace, out: &mut Vec<u8>) {
    if level == 0 {
        let mut bw = BitWriter::new(out);
        write_stored_blocks(&mut bw, input, true);
        return bw.finish();
    }

    if input.is_empty() {
        // Final empty fixed Huffman block: BFINAL=1, BTYPE=01, EOB(256)=7 zero bits.
        out.extend_from_slice(&[0x03, 0x00]);
        return;
    }

    let cfg = level_config(level.min(9));
    let mut bw = BitWriter::new(out);

    let Workspace { head, prev, tokens } = buffers;
    let fresh = head.is_none();
    let head = head.get_or_insert_with(zeros);
    let prev = prev.get_or_insert_with(zeros);
    if fresh {
        tokens.reserve_exact(MAX_BLOCK_TOKENS);
    } else {
        // Hash heads are the only entry points to match chains. Each
        // insertion overwrites its ring link before publishing the new
        // head, so previous streams can never contribute a match.
        head.fill(0);
        tokens.clear();
    }
    let mut lit_freqs = [0u32; 286];
    let mut dist_freqs = [0u32; 30];
    let mut block_start = 0usize;

    let mut pos = 0usize;
    let n = input.len();

    let insert = |p: usize, head: &mut [u32; HASH_SIZE], prev: &mut [u32; W_SIZE]| -> u32 {
        let h = hash3(input, p);
        let old = head[h];
        prev[p & W_MASK] = old;
        head[h] = (p + 1) as u32;
        old
    };

    while pos < n {
        let (mut match_len, mut match_dist) = if pos + MIN_MATCH <= n {
            let old = insert(pos, head, prev);
            if old != 0 { find_longest_match(input, pos, old, prev, cfg.max_chain, cfg.nice_len, 0) } else { (0, 0) }
        } else {
            (0, 0)
        };

        // Lazy matching (levels 4..=9): check if pos + 1 has a strictly better match.
        if cfg.lazy && match_len >= MIN_MATCH && match_len < cfg.nice_len && pos + 1 + MIN_MATCH <= n {
            let next_old = insert(pos + 1, head, prev);
            let lazy_chain = if match_len >= cfg.good_len { cfg.max_chain >> 2 } else { cfg.max_chain };
            let (next_len, next_dist) = if next_old != 0 && lazy_chain > 0 {
                find_longest_match(input, pos + 1, next_old, prev, lazy_chain, cfg.nice_len, match_len)
            } else {
                (0, 0)
            };
            if next_len > match_len {
                // Emit current byte as literal and defer to the better match at pos + 1.
                let b = input[pos];
                tokens.push(tok_lit(b));
                lit_freqs[usize::from(b)] += 1;
                pos += 1;
                match_len = next_len;
                match_dist = next_dist;
            }
        }

        if match_len >= MIN_MATCH {
            tokens.push(tok_match(match_len, match_dist));
            let (lsym, _, _) = length_code(match_len);
            let (dsym, _, _) = dist_code(match_dist);
            lit_freqs[lsym] += 1;
            dist_freqs[dsym] += 1;

            // Insert skipped positions inside the match into the hash chain.
            let end = pos + match_len;
            let mut p = pos + 1;
            while p < end && p + MIN_MATCH <= n {
                // Avoid double-inserting pos+1 if lazy matching already inserted it.
                if head[hash3(input, p)] != (p + 1) as u32 {
                    let _ = insert(p, head, prev);
                }
                p += 1;
            }
            pos = end;
        } else {
            let b = input[pos];
            tokens.push(tok_lit(b));
            lit_freqs[usize::from(b)] += 1;
            pos += 1;
        }

        if tokens.len() >= MAX_BLOCK_TOKENS || (pos - block_start) >= MAX_STORED_BLOCK {
            let is_final = pos >= n;
            flush_block(&mut bw, &input[block_start..pos], tokens, &mut lit_freqs, &dist_freqs, is_final);
            tokens.clear();
            lit_freqs.fill(0);
            dist_freqs.fill(0);
            block_start = pos;
        }
    }

    if !tokens.is_empty() || block_start == 0 {
        flush_block(&mut bw, &input[block_start..n], tokens, &mut lit_freqs, &dist_freqs, true);
    }

    bw.finish()
}
