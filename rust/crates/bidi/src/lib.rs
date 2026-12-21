//! Unicode 18.0.0 Bidirectional Algorithm (UAX #9) for postext (#2201):
//! `resolve_paragraph` (P2–P3, X1–X10, W1–W7, N0–N2, I1–I2), `resolve_classes`,
//! `line_levels` (L1), `visual_order` (L2), `class_code`, and `mirrored_code_point`.
//!
//! Designed for zero per-call heap allocations when reusing a [`WorkBuf`],
//! matching `packages/postext/src/writing/bidi/` bit for bit.

mod data;

use data::{ASTRAL_CLASS_RANGES, BMP_CLASS_RANGES, BRACKET_CLOSES, BRACKET_OPEN_PAIRS, MIRROR_PAIRS};

// Class codes matching `BIDI_CLASS_NAMES` in `packages/postext/src/writing/bidi/chars.ts`.
pub const L: u8 = 0;
pub const R: u8 = 1;
pub const AL: u8 = 2;
pub const EN: u8 = 3;
pub const ES: u8 = 4;
pub const ET: u8 = 5;
pub const AN: u8 = 6;
pub const CS: u8 = 7;
pub const NSM: u8 = 8;
pub const BN: u8 = 9;
pub const B: u8 = 10;
pub const S: u8 = 11;
pub const WS: u8 = 12;
pub const ON: u8 = 13;
pub const LRE: u8 = 14;
pub const LRO: u8 = 15;
pub const RLE: u8 = 16;
pub const RLO: u8 = 17;
pub const PDF: u8 = 18;
pub const LRI: u8 = 19;
pub const RLI: u8 = 20;
pub const FSI: u8 = 21;
pub const PDI: u8 = 22;
/// Internal: second UTF-16 code unit of a surrogate pair.
pub const TAIL: u8 = 23;

/// Maximum explicit embedding depth (UAX #9 BD2).
pub const MAX_DEPTH: u8 = 125;

const NO_STRONG: u8 = u8::MAX;

/// Explicit formatting and directional isolate classes (UAX #9 X1–X8).
const EXPLICIT_MASK: u32 =
    (1 << LRE) | (1 << LRO) | (1 << RLE) | (1 << RLO) | (1 << PDF) | (1 << LRI) | (1 << RLI) | (1 << FSI) | (1 << PDI);

/// Classes that can produce a level other than 1 (0 or 2+) in a level-1 paragraph.
/// Without any of these (and with `paragraph_level == 1`), W1–W7/N0–N2/I1–I2 leave
/// every kept and removed unit at level 1 regardless of `arabic_lead` or brackets.
const PURE_RTL_FORBIDDEN: u32 = EXPLICIT_MASK | (1 << L) | (1 << EN) | (1 << AN);

/// Classes that can produce a level other than 0 (1 or 2+) in a level-0 paragraph.
/// Without any of these (and with `base_level <= 0`), `sos == L` and no `R`/`AL`/`AN`
/// exists, so W2 never produces `AN`, W7 turns all `EN` to `L`, N0–N2 turns all
/// neutrals to `L`, and I1 leaves every unit at level 0.
const PURE_LTR_FORBIDDEN: u32 = EXPLICIT_MASK | (1 << R) | (1 << AL) | (1 << AN);

const RTL_STRONG_MASK: u32 = (1 << R) | (1 << AL);

#[inline]
fn try_uniform_fast_path(n: usize, seen_mask: u32, base_level: i8, levels: &mut Vec<u8>) -> Option<u8> {
    if (seen_mask & PURE_RTL_FORBIDDEN) == 0
        && (base_level == 1 || (base_level < 0 && (seen_mask & (1 << B)) == 0 && (seen_mask & RTL_STRONG_MASK) != 0))
    {
        levels.clear();
        levels.resize(n, 1);
        return Some(1);
    }
    if base_level <= 0 && (seen_mask & PURE_LTR_FORBIDDEN) == 0 {
        levels.clear();
        levels.resize(n, 0);
        return Some(0);
    }
    None
}

/// A directional isolate span `[start, end)` in UTF-16 code units.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Isolate {
    pub start: u32,
    pub end: u32,
    /// `true` for RTL (`RLI`), `false` for LTR (`LRI`).
    pub rtl: bool,
}

#[inline]
fn is_isolate_initiator(c: u8) -> bool {
    c == LRI || c == RLI || c == FSI
}

#[inline]
fn is_removed(c: u8) -> bool {
    c == BN || c == TAIL || (LRE..=PDF).contains(&c)
}

#[inline]
fn is_neutral_or_isolate(t: u8) -> bool {
    matches!(t, B | S | WS | ON | LRI | RLI | FSI | PDI)
}

#[inline]
fn strong_of(t: u8) -> u8 {
    if t == L {
        L
    } else if t == R || t == EN || t == AN {
        R
    } else {
        NO_STRONG
    }
}

#[inline]
fn canonical_bracket(cp: u16) -> u16 {
    match cp {
        0x2329 => 0x3008,
        0x232a => 0x3009,
        _ => cp,
    }
}

#[inline]
fn bracket_open(cp: u16) -> Option<u16> {
    let mut lo = 0usize;
    let mut hi = BRACKET_OPEN_PAIRS.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let (o, c) = BRACKET_OPEN_PAIRS[mid];
        if cp < o {
            hi = mid;
        } else if cp > o {
            lo = mid + 1;
        } else {
            return Some(c);
        }
    }
    None
}

#[inline]
fn is_bracket_close(cp: u16) -> bool {
    BRACKET_CLOSES.binary_search(&cp).is_ok()
}

/// Intern each distinct 16-code-point block at compile time. The
/// byte index covers the whole BMP and requires no initialization,
/// process-global allocator or extra table in a new worker.
struct Bmp {
    index: [u8; 4096],
    blocks: [[u8; 16]; 256],
}

impl Bmp {
    const fn new() -> Self {
        let mut table = [[L; 16]; 4096];
        let mut i = 0;
        while i < BMP_CLASS_RANGES.len() {
            let (start, end, class) = BMP_CLASS_RANGES[i];
            let mut u = start as usize;
            while u <= end as usize {
                table[u >> 4][u & 15] = class;
                u += 1;
            }
            i += 1;
        }
        let mut packed = Self { index: [0; 4096], blocks: [[L; 16]; 256] };
        let mut used = 1;
        i = 0;
        while i < table.len() {
            let key = u128::from_le_bytes(table[i]);
            let mut at = 0;
            while at < used && u128::from_le_bytes(packed.blocks[at]) != key {
                at += 1;
            }
            if at == used {
                assert!(used < packed.blocks.len(), "Unicode BMP needs a wider block index");
                packed.blocks[used] = table[i];
                used += 1;
            }
            packed.index[i] = at as u8;
            i += 1;
        }
        packed
    }
}

#[inline]
fn bmp_class(u: u16) -> u8 {
    static TABLE: Bmp = Bmp::new();
    let i = u as usize;
    TABLE.blocks[TABLE.index[i >> 4] as usize][i & 15]
}

#[inline]
fn class_code_astral(cp: u32) -> u8 {
    let mut lo = 0usize;
    let mut hi = ASTRAL_CLASS_RANGES.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let (first, last, cls) = ASTRAL_CLASS_RANGES[mid];
        if cp < first {
            hi = mid;
        } else if cp > last {
            lo = mid + 1;
        } else {
            return cls;
        }
    }
    L
}

/// Returns a code point's Unicode 18 `Bidi_Class` code (`0..=22`).
#[inline]
pub fn class_code(cp: u32) -> u8 {
    if cp < 0x10000 { bmp_class(cp as u16) } else { class_code_astral(cp) }
}

/// Returns a code point's `Bidi_Mirroring_Glyph` (UAX #9 L4), or `cp` unchanged.
#[inline]
pub fn mirrored_code_point(cp: u32) -> u32 {
    let mut lo = 0usize;
    let mut hi = MIRROR_PAIRS.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let (k, v) = MIRROR_PAIRS[mid];
        if cp < k {
            hi = mid;
        } else if cp > k {
            lo = mid + 1;
        } else {
            return v;
        }
    }
    cp
}

/// Reusable scratch buffers for zero-allocation paragraph resolution across calls.
#[derive(Default)]
pub struct WorkBuf {
    types: Vec<u8>,
    explicit: Vec<u8>,
    match_pdi: Vec<i32>,
    pdi_stack: Vec<usize>,
    kept: Vec<usize>,
    run_start: Vec<usize>,
    run_of_first: Vec<i32>,
    seq: Vec<usize>,
    chained: Vec<u8>,
    bracket_pairs: Vec<(usize, usize)>,
    // Scratch for isolate expansion in `resolve_paragraph`.
    opens: Vec<Isolate>,
    closes: Vec<Isolate>,
    ext_classes: Vec<u8>,
    ext_map: Vec<i32>,
    ext_levels: Vec<u8>,
}

impl WorkBuf {
    pub const fn new() -> Self {
        Self {
            types: Vec::new(),
            explicit: Vec::new(),
            match_pdi: Vec::new(),
            pdi_stack: Vec::new(),
            kept: Vec::new(),
            run_start: Vec::new(),
            run_of_first: Vec::new(),
            seq: Vec::new(),
            chained: Vec::new(),
            bracket_pairs: Vec::new(),
            opens: Vec::new(),
            closes: Vec::new(),
            ext_classes: Vec::new(),
            ext_map: Vec::new(),
            ext_levels: Vec::new(),
        }
    }

    /// Computes per-UTF-16-code-unit `Bidi_Class` codes (with `TAIL` for
    /// surrogate low units) into `out` and returns the bitmask of seen classes.
    fn classes_of_masked(&mut self, text: &[u16], out: &mut Vec<u8>) -> u32 {
        let n = text.len();
        out.clear();
        out.resize(n, L);
        let mut seen_mask = 0u32;
        // For a run entirely below the surrogate range, each unit
        // maps independently. Short runs keep the one-pass path to
        // avoid an extra scan for only a few characters.
        if n >= 32 && text.iter().copied().max().is_some_and(|u| u < 0xd800) {
            for (&u, dest) in text.iter().zip(out.iter_mut()) {
                let cls = bmp_class(u);
                *dest = cls;
                seen_mask |= 1u32 << cls;
            }
            return seen_mask;
        }
        let mut i = 0;
        while i < n {
            let u = text[i];
            if (0xd800..=0xdbff).contains(&u) && i + 1 < n {
                let lo = text[i + 1];
                if (0xdc00..=0xdfff).contains(&lo) {
                    let cp = (u32::from(u - 0xd800) << 10) + u32::from(lo - 0xdc00) + 0x10000;
                    let cls = class_code_astral(cp);
                    out[i] = cls;
                    out[i + 1] = TAIL;
                    seen_mask |= (1u32 << u32::from(cls)) | (1u32 << u32::from(TAIL));
                    i += 2;
                    continue;
                }
            }
            let cls = bmp_class(u);
            out[i] = cls;
            seen_mask |= 1u32 << u32::from(cls);
            i += 1;
        }
        seen_mask
    }

    /// Computes per-UTF-16-code-unit `Bidi_Class` codes (with `TAIL` for
    /// surrogate low units) into `out`.
    pub fn classes_of(&mut self, text: &[u16], out: &mut Vec<u8>) {
        let _ = self.classes_of_masked(text, out);
    }
}

#[inline]
fn first_strong(cls: &[u8], match_pdi: &[i32], from: usize, to: usize) -> i8 {
    let mut i = from;
    while i < to {
        let c = cls[i];
        if c == L {
            return 0;
        }
        if c == R || c == AL {
            return 1;
        }
        if is_isolate_initiator(c) {
            let pdi = match_pdi[i];
            if pdi < 0 {
                return -1;
            }
            i = (pdi as usize) + 1;
            continue;
        }
        if c == B {
            return -1;
        }
        i += 1;
    }
    -1
}

/// Resolves embedding levels on class codes `cls` (rules P2–P3, X1–X10, W1–W7,
/// N0–N2, I1–I2), writing resolved levels into `levels` and returning the
/// resolved `paragraph_level` (`0` or `1`).
///
/// `base_level`: `-1` for auto, `0` for LTR, `1` for RTL.
/// `text` and `map` are passed for rule N0 paired brackets (`None` skips N0,
/// matching `BidiTest.txt`).
pub fn resolve_classes(
    cls: &[u8],
    base_level: i8,
    text: Option<&[u16]>,
    map: Option<&[i32]>,
    arabic_lead: bool,
    ws: &mut WorkBuf,
    levels: &mut Vec<u8>,
) -> u8 {
    let mut seen_mask = 0u32;
    for &c in cls {
        seen_mask |= 1u32 << u32::from(c);
    }
    if let Some(par) = try_uniform_fast_path(cls.len(), seen_mask, base_level, levels) {
        return par;
    }
    resolve_classes_full(cls, base_level, text, map, arabic_lead, ws, levels)
}

fn resolve_classes_full(
    cls: &[u8],
    base_level: i8,
    text: Option<&[u16]>,
    map: Option<&[i32]>,
    arabic_lead: bool,
    ws: &mut WorkBuf,
    levels: &mut Vec<u8>,
) -> u8 {
    let n = cls.len();
    levels.clear();
    levels.resize(n, 0);

    ws.types.clear();
    ws.types.extend_from_slice(cls);

    // BD9: match each isolate initiator with its PDI.
    ws.match_pdi.clear();
    ws.match_pdi.resize(n, -1);
    ws.pdi_stack.clear();
    for (i, &c) in cls.iter().enumerate() {
        if is_isolate_initiator(c) {
            ws.pdi_stack.push(i);
        } else if c == PDI {
            if let Some(j) = ws.pdi_stack.pop() {
                ws.match_pdi[j] = i as i32;
            }
        } else if c == B {
            ws.pdi_stack.clear();
        }
    }

    // P2–P3: paragraph embedding level.
    let paragraph_level: u8 = if base_level >= 0 {
        base_level as u8
    } else if first_strong(cls, &ws.match_pdi, 0, n) == 1 {
        1
    } else {
        0
    };

    // X1–X8: explicit levels and directions.
    let mut st_level = [0u8; MAX_DEPTH as usize + 2];
    let mut st_override = [0u8; MAX_DEPTH as usize + 2]; // 0 none, else L+1 or R+1
    let mut st_isolate = [0u8; MAX_DEPTH as usize + 2];
    let mut sp = 1usize;
    st_level[0] = paragraph_level;
    let mut overflow_isolates = 0u32;
    let mut overflow_embeddings = 0u32;
    let mut valid_isolates = 0u32;

    for i in 0..n {
        let c = cls[i];
        match c {
            RLE | LRE | RLO | LRO => {
                let cur = st_level[sp - 1];
                let next = if c == RLE || c == RLO { (cur + 1) | 1 } else { (cur + 2) & !1 };
                if next <= MAX_DEPTH && overflow_isolates == 0 && overflow_embeddings == 0 {
                    st_level[sp] = next;
                    st_override[sp] = if c == LRO {
                        L + 1
                    } else if c == RLO {
                        R + 1
                    } else {
                        0
                    };
                    st_isolate[sp] = 0;
                    sp += 1;
                } else if overflow_isolates == 0 {
                    overflow_embeddings += 1;
                }
                levels[i] = st_level[sp - 1];
            }
            RLI | LRI | FSI => {
                levels[i] = st_level[sp - 1];
                if st_override[sp - 1] != 0 {
                    ws.types[i] = st_override[sp - 1] - 1;
                }
                let rtl = c == RLI
                    || (c == FSI && {
                        let pdi = ws.match_pdi[i];
                        let to = if pdi >= 0 { pdi as usize } else { n };
                        first_strong(cls, &ws.match_pdi, i + 1, to) == 1
                    });
                let cur = st_level[sp - 1];
                let next = if rtl { (cur + 1) | 1 } else { (cur + 2) & !1 };
                if next <= MAX_DEPTH && overflow_isolates == 0 && overflow_embeddings == 0 {
                    valid_isolates += 1;
                    st_level[sp] = next;
                    st_override[sp] = 0;
                    st_isolate[sp] = 1;
                    sp += 1;
                } else {
                    overflow_isolates += 1;
                }
            }
            PDI => {
                if overflow_isolates > 0 {
                    overflow_isolates -= 1;
                } else if valid_isolates > 0 {
                    overflow_embeddings = 0;
                    while st_isolate[sp - 1] == 0 {
                        sp -= 1;
                    }
                    sp -= 1;
                    valid_isolates -= 1;
                }
                levels[i] = st_level[sp - 1];
                if st_override[sp - 1] != 0 {
                    ws.types[i] = st_override[sp - 1] - 1;
                }
            }
            PDF => {
                if overflow_isolates == 0 {
                    if overflow_embeddings > 0 {
                        overflow_embeddings -= 1;
                    } else if st_isolate[sp - 1] == 0 && sp >= 2 {
                        sp -= 1;
                    }
                }
                levels[i] = st_level[sp - 1];
            }
            B => {
                levels[i] = paragraph_level;
                sp = 1;
                overflow_isolates = 0;
                overflow_embeddings = 0;
                valid_isolates = 0;
            }
            BN | TAIL => {
                levels[i] = st_level[sp - 1];
            }
            _ => {
                levels[i] = st_level[sp - 1];
                if st_override[sp - 1] != 0 {
                    ws.types[i] = st_override[sp - 1] - 1;
                }
            }
        }
    }

    // Keep explicit levels snapshot for X10 sos/eos computation.
    ws.explicit.clear();
    ws.explicit.extend_from_slice(levels);

    // X9: characters visible to the rest of the algorithm.
    ws.kept.clear();
    for (i, &c) in cls.iter().enumerate() {
        if !is_removed(c) {
            ws.kept.push(i);
        }
    }
    let m = ws.kept.len();

    // X10: level runs chained into isolating run sequences.
    ws.run_start.clear();
    for k in 0..m {
        if k == 0 || ws.explicit[ws.kept[k]] != ws.explicit[ws.kept[k - 1]] {
            ws.run_start.push(k);
        }
    }
    let run_count = ws.run_start.len();
    ws.run_of_first.clear();
    ws.run_of_first.resize(n, -1);
    for r in 0..run_count {
        ws.run_of_first[ws.kept[ws.run_start[r]]] = r as i32;
    }

    ws.chained.clear();
    ws.chained.resize(run_count, 0);
    ws.seq.clear();
    ws.seq.resize(m, 0);

    for r in 0..run_count {
        if ws.chained[r] != 0 {
            continue;
        }
        let mut len = 0usize;
        let mut run = r;
        let last_k;
        loop {
            let start = ws.run_start[run];
            let end = if run + 1 < run_count { ws.run_start[run + 1] } else { m };
            for k in start..end {
                ws.seq[len] = ws.kept[k];
                len += 1;
            }
            let last = ws.kept[end - 1];
            let pdi = ws.match_pdi[last];
            if !is_isolate_initiator(cls[last]) || pdi < 0 {
                last_k = end - 1;
                break;
            }
            let next = ws.run_of_first[pdi as usize];
            if next < 0 {
                last_k = end - 1;
                break;
            }
            let next_u = next as usize;
            ws.chained[next_u] = 1;
            run = next_u;
        }

        let level = ws.explicit[ws.seq[0]];
        let first_k = ws.run_start[r];
        let before = if first_k > 0 { ws.explicit[ws.kept[first_k - 1]] } else { paragraph_level };
        let last = ws.seq[len - 1];
        let mut after = paragraph_level;
        if !is_isolate_initiator(cls[last]) && last_k + 1 < m {
            after = ws.explicit[ws.kept[last_k + 1]];
        }
        let sos = if (before.max(level) & 1) != 0 { R } else { L };
        let eos = if (after.max(level) & 1) != 0 { R } else { L };

        resolve_sequence(
            &ws.seq[..len],
            level,
            sos,
            eos,
            cls,
            &mut ws.types,
            levels,
            text,
            map,
            &mut ws.bracket_pairs,
            arabic_lead,
        );
    }

    // Removed characters take the level of the character before them.
    for i in 0..n {
        if is_removed(cls[i]) {
            levels[i] = if i > 0 { levels[i - 1] } else { paragraph_level };
        }
    }

    paragraph_level
}

#[allow(clippy::too_many_arguments)]
fn resolve_sequence(
    seq: &[usize],
    level: u8,
    sos: u8,
    eos: u8,
    cls: &[u8],
    types: &mut [u8],
    levels: &mut [u8],
    text: Option<&[u16]>,
    map: Option<&[i32]>,
    pairs: &mut Vec<(usize, usize)>,
    arabic_lead: bool,
) {
    let len = seq.len();

    // W1: marks take the type of what they follow.
    for k in 0..len {
        let i = seq[k];
        if types[i] != NSM {
            continue;
        }
        if k == 0 {
            types[i] = sos;
        } else {
            let prev = types[seq[k - 1]];
            types[i] = if matches!(prev, LRI | RLI | FSI | PDI) { ON } else { prev };
        }
    }

    // W2–W3: European digits after Arabic letters are Arabic; AL becomes R.
    let mut strong = if arabic_lead && sos == R { AL } else { sos };
    for &i in seq {
        let t = types[i];
        if t == L || t == R || t == AL {
            strong = t;
        } else if t == EN && strong == AL {
            types[i] = AN;
        }
    }
    for &i in seq {
        if types[i] == AL {
            types[i] = R;
        }
    }

    // W4: single separator between two numbers of the same kind joins them.
    if len >= 3 {
        for k in 1..len - 1 {
            let i = seq[k];
            let t = types[i];
            if t != ES && t != CS {
                continue;
            }
            let prev = types[seq[k - 1]];
            let next = types[seq[k + 1]];
            if prev == EN && next == EN {
                types[i] = EN;
            } else if t == CS && prev == AN && next == AN {
                types[i] = AN;
            }
        }
    }

    // W5: terminators adjacent to European digits become EN.
    let mut k = 0;
    while k < len {
        if types[seq[k]] != ET {
            k += 1;
            continue;
        }
        let mut e = k;
        while e < len && types[seq[e]] == ET {
            e += 1;
        }
        if (k > 0 && types[seq[k - 1]] == EN) || (e < len && types[seq[e]] == EN) {
            for &idx in &seq[k..e] {
                types[idx] = EN;
            }
        }
        k = e;
    }

    // W6: remaining separators and terminators become ON.
    for &i in seq {
        let t = types[i];
        if t == ES || t == ET || t == CS {
            types[i] = ON;
        }
    }

    // W7: European digits in left-to-right context become L.
    strong = sos;
    for &i in seq {
        let t = types[i];
        if t == L || t == R {
            strong = t;
        } else if t == EN && strong == L {
            types[i] = L;
        }
    }

    let embedding = if (level & 1) != 0 { R } else { L };

    // N0: paired brackets take the direction of what they enclose.
    if let Some(txt) = text {
        pairs.clear();
        let mut open = [0usize; 63];
        let mut want = [0u16; 63];
        let mut sp = 0usize;
        for (k, &i) in seq.iter().enumerate() {
            if types[i] != ON {
                continue;
            }
            let at = if let Some(m) = map { m[i] } else { i as i32 };
            if at < 0 {
                continue;
            }
            let cp = txt[at as usize];
            if let Some(closing) = bracket_open(cp) {
                if sp == 63 {
                    break; // BD16: stack full, stop scanning.
                }
                open[sp] = k;
                want[sp] = canonical_bracket(closing);
                sp += 1;
                continue;
            }
            if !is_bracket_close(cp) {
                continue;
            }
            let c = canonical_bracket(cp);
            for j in (0..sp).rev() {
                if want[j] != c {
                    continue;
                }
                pairs.push((open[j], k));
                sp = j;
                break;
            }
        }
        if !pairs.is_empty() {
            // Sort pairs ascending by opening index (small slice; avoids pulling
            // in std's generic driftsort/ipnsort codegen in wasm32).
            for i in 1..pairs.len() {
                let item = pairs[i];
                let mut j = i;
                while j > 0 && pairs[j - 1].0 > item.0 {
                    pairs[j] = pairs[j - 1];
                    j -= 1;
                }
                pairs[j] = item;
            }
            for &(o, c) in pairs.iter() {
                let mut found = NO_STRONG;
                for &idx in &seq[o + 1..c] {
                    let s = strong_of(types[idx]);
                    if s == NO_STRONG {
                        continue;
                    }
                    if s == embedding {
                        found = embedding;
                        break;
                    }
                    found = s;
                }
                if found == NO_STRONG {
                    continue;
                }
                let dir = if found == embedding {
                    embedding
                } else {
                    let mut context = sos;
                    for &idx in seq[..o].iter().rev() {
                        let s = strong_of(types[idx]);
                        if s != NO_STRONG {
                            context = s;
                            break;
                        }
                    }
                    if context == found { found } else { embedding }
                };
                types[seq[o]] = dir;
                types[seq[c]] = dir;
                // Marks on a bracket follow it.
                let mut mk = o + 1;
                while mk < len && cls[seq[mk]] == NSM {
                    types[seq[mk]] = dir;
                    mk += 1;
                }
                let mut mk = c + 1;
                while mk < len && cls[seq[mk]] == NSM {
                    types[seq[mk]] = dir;
                    mk += 1;
                }
            }
        }
    }

    // N1–N2: neutrals between two of a direction take it, else embedding direction.
    let mut k = 0;
    while k < len {
        if !is_neutral_or_isolate(types[seq[k]]) {
            k += 1;
            continue;
        }
        let mut e = k;
        while e < len && is_neutral_or_isolate(types[seq[e]]) {
            e += 1;
        }
        let lead = if k == 0 { sos } else { strong_of(types[seq[k - 1]]) };
        let trail = if e == len { eos } else { strong_of(types[seq[e]]) };
        let dir = if lead == trail { lead } else { embedding };
        for &idx in &seq[k..e] {
            types[idx] = dir;
        }
        k = e;
    }

    // I1–I2: implicit levels.
    if (level & 1) != 0 {
        for &i in seq {
            let t = types[i];
            if t == L || t == EN || t == AN {
                levels[i] = level + 1;
            }
        }
    } else {
        for &i in seq {
            let t = types[i];
            if t == R {
                levels[i] = level + 1;
            } else if t == AN || t == EN {
                levels[i] = level + 2;
            }
        }
    }
}

/// Resolves a UTF-16 paragraph (UAX #9 up to I2), writing original `Bidi_Class`
/// codes into `classes` and resolved embedding levels into `levels`, and
/// returning `paragraph_level` (`0` or `1`).
pub fn resolve_paragraph(
    text: &[u16],
    base_level: i8,
    isolates: &[Isolate],
    arabic_lead: bool,
    ws: &mut WorkBuf,
    classes: &mut Vec<u8>,
    levels: &mut Vec<u8>,
) -> u8 {
    let seen_mask = ws.classes_of_masked(text, classes);
    if isolates.is_empty() {
        if let Some(par) = try_uniform_fast_path(classes.len(), seen_mask, base_level, levels) {
            return par;
        }
        return resolve_classes_full(classes, base_level, Some(text), None, arabic_lead, ws, levels);
    }

    // Insert isolate controls as virtual characters, resolve, and project back.
    ws.opens.clear();
    for &iso in isolates {
        if iso.end >= iso.start {
            ws.opens.push(iso);
        }
    }
    // Stable insertion sort by (start asc, end desc) for opens,
    // and (end asc, start desc) for closes.
    for i in 1..ws.opens.len() {
        let item = ws.opens[i];
        let mut j = i;
        while j > 0 {
            let prev = ws.opens[j - 1];
            if prev.start > item.start || (prev.start == item.start && prev.end < item.end) {
                ws.opens[j] = prev;
                j -= 1;
            } else {
                break;
            }
        }
        ws.opens[j] = item;
    }
    ws.closes.clear();
    ws.closes.extend_from_slice(&ws.opens);
    for i in 1..ws.closes.len() {
        let item = ws.closes[i];
        let mut j = i;
        while j > 0 {
            let prev = ws.closes[j - 1];
            if prev.end > item.end || (prev.end == item.end && prev.start < item.start) {
                ws.closes[j] = prev;
                j -= 1;
            } else {
                break;
            }
        }
        ws.closes[j] = item;
    }

    let n = text.len();
    let total = n + ws.opens.len() * 2;
    let mut ext = std::mem::take(&mut ws.ext_classes);
    let mut map = std::mem::take(&mut ws.ext_map);
    let mut ext_levels = std::mem::take(&mut ws.ext_levels);
    ext.clear();
    ext.resize(total, 0);
    map.clear();
    map.resize(total, 0);

    let mut o = 0usize;
    let mut c = 0usize;
    let mut k = 0usize;
    for i in 0..=n {
        let iu = i as u32;
        while c < ws.closes.len() && ws.closes[c].end == iu {
            ext[k] = PDI;
            map[k] = -1;
            k += 1;
            c += 1;
        }
        while o < ws.opens.len() && ws.opens[o].start == iu {
            ext[k] = if ws.opens[o].rtl { RLI } else { LRI };
            map[k] = -1;
            k += 1;
            o += 1;
        }
        if let Some(&cls_i) = classes.get(i) {
            ext[k] = cls_i;
            map[k] = i as i32;
            k += 1;
        }
    }

    let par_level = resolve_classes(&ext, base_level, Some(text), Some(&map), arabic_lead, ws, &mut ext_levels);

    levels.clear();
    levels.resize(n, 0);
    for j in 0..total {
        let idx = map[j];
        if idx >= 0 {
            levels[idx as usize] = ext_levels[j];
        }
    }

    ws.ext_classes = ext;
    ws.ext_map = map;
    ws.ext_levels = ext_levels;

    par_level
}

/// Rule L1 on one line slice `levels[start..end]` / `classes[start..end]`,
/// writing the adjusted line levels (length `end - start`) into `out`.
pub fn line_levels(par_level: u8, levels: &[u8], classes: &[u8], start: usize, end: usize, out: &mut Vec<u8>) {
    out.clear();
    if start >= end {
        return;
    }
    let end = end.min(levels.len()).min(classes.len());
    if start >= end {
        return;
    }
    out.extend_from_slice(&levels[start..end]);
    let mut trailing = true;
    for i in (start..end).rev() {
        let c = classes[i];
        if c == TAIL {
            continue;
        }
        if c == S || c == B {
            out[i - start] = par_level;
            trailing = true;
        } else if trailing && (c == WS || c == LRI || c == RLI || c == FSI || c == PDI || is_removed(c)) {
            out[i - start] = par_level;
        } else {
            trailing = false;
        }
    }
    for i in (start + 1)..end {
        if classes[i] == TAIL {
            out[i - start] = out[i - start - 1];
        }
    }
}

/// Rule L2 on `levels[start..end]`, writing visual-order indices into `order`.
pub fn visual_order(levels: &[u8], start: usize, end: usize, order: &mut Vec<u32>) {
    order.clear();
    let end = end.min(levels.len());
    if start >= end {
        return;
    }
    let mut max = 0u8;
    let mut min_odd = 255u8;
    order.reserve(end - start);
    for (i, &lv) in levels.iter().enumerate().take(end).skip(start) {
        order.push(i as u32);
        if lv > max {
            max = lv;
        }
        if (lv & 1) != 0 && lv < min_odd {
            min_odd = lv;
        }
    }
    if min_odd > max || max == 0 {
        return;
    }
    let len = order.len();
    for lv in (min_odd.max(1)..=max).rev() {
        let mut k = 0usize;
        while k < len {
            if levels[order[k] as usize] < lv {
                k += 1;
                continue;
            }
            let mut e = k;
            while e < len && levels[order[e] as usize] >= lv {
                e += 1;
            }
            order[k..e].reverse();
            k = e;
        }
    }
}

#[cfg(test)]
mod coverage;
#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    pub(super) const NAMES: [&str; 23] = [
        "L", "R", "AL", "EN", "ES", "ET", "AN", "CS", "NSM", "BN", "B", "S", "WS", "ON", "LRE", "LRO", "RLE", "RLO",
        "PDF", "LRI", "RLI", "FSI", "PDI",
    ];

    fn fixture(name: &str, subset: usize, full: usize) -> (String, usize) {
        // Use the same opt-in directory as the public TypeScript suite.
        // An explicitly requested full run must never silently use a subset.
        let (path, count) = if let Some(dir) = std::env::var_os("POSTEXT_UCD_DIR") {
            (PathBuf::from(dir).join(format!("{name}.txt")), full)
        } else {
            let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
            let root = if env!("CARGO_PKG_NAME") == "postext" { dir } else { dir.join("../../..") };
            (root.join("packages/postext/src/__tests__/fixtures/bidi").join(format!("{name}-subset.txt")), subset)
        };
        (std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display())), count)
    }

    fn order_without(levels: &[u8], removed: &[bool]) -> Vec<usize> {
        let mut keep = Vec::new();
        let mut kept_levels = Vec::new();
        for i in 0..levels.len() {
            if !removed[i] {
                keep.push(i);
                kept_levels.push(levels[i]);
            }
        }
        let mut ord = Vec::new();
        visual_order(&kept_levels, 0, kept_levels.len(), &mut ord);
        ord.into_iter().map(|k| keep[k as usize]).collect()
    }

    #[test]
    fn conforms_to_bidi_character_test() {
        let (raw, expected) = fixture("BidiCharacterTest", 4_966, 91_707);
        let mut ws = WorkBuf::default();
        let mut classes = Vec::new();
        let mut levels = Vec::new();
        let mut line_lv = Vec::new();
        let mut count = 0usize;
        let mut failures = Vec::new();

        for line in raw.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') {
                continue;
            }
            count += 1;
            let parts: Vec<&str> = line.split(';').collect();
            let cps: Vec<u32> = parts[0].split_whitespace().map(|h| u32::from_str_radix(h, 16).unwrap()).collect();
            let mut units = Vec::with_capacity(cps.len() * 2);
            let mut unit_of = Vec::with_capacity(cps.len());
            for &cp in &cps {
                unit_of.push(units.len());
                let ch = char::from_u32(cp).unwrap();
                let mut buf = [0u16; 2];
                units.extend_from_slice(ch.encode_utf16(&mut buf));
            }
            let base: i8 = match parts[1].trim() {
                "0" => 0,
                "1" => 1,
                _ => -1,
            };
            let want_par: u8 = parts[2].trim().parse().unwrap();
            let want_levels: Vec<&str> = parts[3].split_whitespace().collect();
            let want_order: Vec<usize> = parts[4].split_whitespace().map(|s| s.parse().unwrap()).collect();

            let par_level = resolve_paragraph(&units, base, &[], false, &mut ws, &mut classes, &mut levels);
            line_levels(par_level, &levels, &classes, 0, levels.len(), &mut line_lv);

            let got_levels: Vec<String> = want_levels
                .iter()
                .enumerate()
                .map(|(k, &w)| if w == "x" { "x".to_string() } else { line_lv[unit_of[k]].to_string() })
                .collect();
            let cp_levels: Vec<u8> = unit_of.iter().map(|&u| line_lv[u]).collect();
            let removed: Vec<bool> = want_levels.iter().map(|&w| w == "x").collect();
            let got_order = order_without(&cp_levels, &removed);

            let want_lv_strs: Vec<String> = want_levels.iter().map(|s| (*s).to_string()).collect();
            if par_level != want_par || got_levels != want_lv_strs || got_order != want_order {
                failures.push(format!("{line}\n  got {par_level}; {:?}; {:?}", got_levels, got_order));
                if failures.len() >= 10 {
                    break;
                }
            }
        }
        assert!(failures.is_empty(), "failures:\n{}", failures.join("\n"));
        assert_eq!(count, expected);
    }

    #[test]
    fn conforms_to_bidi_test() {
        let (raw, expected) = fixture("BidiTest", 19_260, 770_241);
        let mut ws = WorkBuf::default();
        let mut levels_out = Vec::new();
        let mut line_lv = Vec::new();
        let mut want_levels: Vec<String> = Vec::new();
        let mut want_order: Vec<usize> = Vec::new();
        let mut count = 0usize;
        let mut failures = Vec::new();

        for raw_line in raw.lines() {
            let line = raw_line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if let Some(rest) = line.strip_prefix("@Levels:") {
                want_levels = rest.split_whitespace().map(|s| s.to_string()).collect();
                continue;
            }
            if let Some(rest) = line.strip_prefix("@Reorder:") {
                want_order = rest.split_whitespace().map(|s| s.parse().unwrap()).collect();
                continue;
            }
            let (seq_field, bits_field) = line.split_once(';').unwrap();
            let cls: Vec<u8> =
                seq_field.split_whitespace().map(|name| NAMES.iter().position(|&n| n == name).unwrap() as u8).collect();
            let bits: u8 = bits_field.trim().parse().unwrap();
            let removed: Vec<bool> = want_levels.iter().map(|w| w == "x").collect();

            for &(bit, base) in &[(1u8, -1i8), (2, 0), (4, 1)] {
                if (bits & bit) == 0 {
                    continue;
                }
                count += 1;
                let par_level = resolve_classes(&cls, base, None, None, false, &mut ws, &mut levels_out);
                line_levels(par_level, &levels_out, &cls, 0, cls.len(), &mut line_lv);
                let got_levels: Vec<String> = want_levels
                    .iter()
                    .enumerate()
                    .map(|(k, w)| if w == "x" { "x".to_string() } else { line_lv[k].to_string() })
                    .collect();
                let got_order = order_without(&line_lv, &removed);
                if got_levels != want_levels || got_order != want_order {
                    failures.push(format!(
                        "{seq_field} ({base}): {:?} / {:?}; want {:?} / {:?}",
                        got_levels, got_order, want_levels, want_order
                    ));
                    if failures.len() >= 10 {
                        break;
                    }
                }
            }
            if failures.len() >= 10 {
                break;
            }
        }
        assert!(failures.is_empty(), "failures:\n{}", failures.join("\n"));
        assert_eq!(count, expected);
    }

    #[test]
    fn resolves_isolates_arabic_numbers_and_mirrors() {
        let mut ws = WorkBuf::default();
        let mut classes = Vec::new();
        let mut levels = Vec::new();

        // Isolate matching test from bidi.test.ts
        let text: Vec<u16> = "قرأت Moby Dick 2 مرتين".encode_utf16().collect();
        let par_level = resolve_paragraph(
            &text,
            1,
            &[Isolate { start: 5, end: 14, rtl: false }],
            false,
            &mut ws,
            &mut classes,
            &mut levels,
        );
        assert_eq!(par_level, 1);
        assert_eq!(&levels[5..14], &[2; 9]);
        assert_eq!(levels[15], 2);

        // arabicNumbers option (#665): "3-1" in RTL becomes AN-ON-AN -> level 2,1,2
        let num_text: Vec<u16> = "3-1".encode_utf16().collect();
        resolve_paragraph(&num_text, 1, &[], true, &mut ws, &mut classes, &mut levels);
        assert_eq!(&levels[..], &[2, 1, 2]);
        resolve_paragraph(&num_text, 1, &[], false, &mut ws, &mut classes, &mut levels);
        assert_eq!(&levels[..], &[2, 2, 2]);

        // Mirroring
        assert_eq!(mirrored_code_point(b'(' as u32), b')' as u32);
        assert_eq!(mirrored_code_point(0xFD3E), 0xFD3E);
        assert_eq!(mirrored_code_point(0x2264), 0x2265);
    }

    #[test]
    fn uniform_fast_path_matches_full_algorithm() {
        let mut ws = WorkBuf::default();
        let mut fast_levels = Vec::new();
        let mut slow_levels = Vec::new();
        let all_classes: Vec<u8> = (0..=TAIL).collect();
        // Every 1-class and 2-class sequence, across all base_level and arabic_lead settings.
        for &base in &[-1i8, 0, 1] {
            for &arabic_lead in &[false, true] {
                for &a in &all_classes {
                    let seq1 = [a];
                    let p_fast = resolve_classes(&seq1, base, None, None, arabic_lead, &mut ws, &mut fast_levels);
                    let p_slow = resolve_classes_full(&seq1, base, None, None, arabic_lead, &mut ws, &mut slow_levels);
                    assert_eq!(
                        (p_fast, &fast_levels),
                        (p_slow, &slow_levels),
                        "1-cls {a} base={base} al={arabic_lead}"
                    );
                    for &b in &all_classes {
                        let seq2 = [a, b];
                        let p_fast = resolve_classes(&seq2, base, None, None, arabic_lead, &mut ws, &mut fast_levels);
                        let p_slow =
                            resolve_classes_full(&seq2, base, None, None, arabic_lead, &mut ws, &mut slow_levels);
                        assert_eq!(
                            (p_fast, &fast_levels),
                            (p_slow, &slow_levels),
                            "2-cls [{a},{b}] base={base} al={arabic_lead}"
                        );
                    }
                }
            }
        }
        // Bracketed pure-RTL and pure-LTR paragraphs (including EN in LTR, NSM, B, punctuation).
        let samples = [
            "قَالَ الْمَلِكُ (شَهْرَيَارُ) لِشَهْرَزَادَ: مَا هَذَا؟",
            "Hello (world) 123-456 +78.90%!",
            "123 + 456 (789)",
            "\nقَالَ",
            "   \t\n   ",
            "(\u{064E}ب)",
        ];
        let mut classes = Vec::new();
        for s in samples {
            let utf16: Vec<u16> = s.encode_utf16().collect();
            ws.classes_of(&utf16, &mut classes);
            for &base in &[-1i8, 0, 1] {
                for &arabic_lead in &[false, true] {
                    let p_fast =
                        resolve_paragraph(&utf16, base, &[], arabic_lead, &mut ws, &mut classes, &mut fast_levels);
                    let p_slow = resolve_classes_full(
                        &classes,
                        base,
                        Some(&utf16),
                        None,
                        arabic_lead,
                        &mut ws,
                        &mut slow_levels,
                    );
                    assert_eq!(
                        (p_fast, &fast_levels),
                        (p_slow, &slow_levels),
                        "sample={s:?} base={base} al={arabic_lead}"
                    );
                }
            }
        }
    }
}
