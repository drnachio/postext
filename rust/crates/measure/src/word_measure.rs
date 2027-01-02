//! Fast Rust word measurement & ink-extent cache over `postext-shaping` (#2406).
//!
//! Matches `packages/postext/src/shaping/fontFileMeasure.ts` and `textRuns.ts`
//! bit-for-bit for standard Latin, Arabic, Greek, Cyrillic, Hebrew, digits,
//! and punctuation runs, returning `None` for exotic scripts or CJK-cut
//! symbols that need the caller's own shaping and break rules.

mod clusters;

use postext_shaping::{Direction, Script, ShaperRegistry, script_from_tag};

const TAG_LATN: u32 = u32::from_be_bytes(*b"Latn");
const TAG_GREK: u32 = u32::from_be_bytes(*b"Grek");
const TAG_CYRL: u32 = u32::from_be_bytes(*b"Cyrl");
const TAG_HEBR: u32 = u32::from_be_bytes(*b"Hebr");
const TAG_ARAB: u32 = u32::from_be_bytes(*b"Arab");
const TAG_HANI: u32 = u32::from_be_bytes(*b"Hani");
const TAG_HIRA: u32 = u32::from_be_bytes(*b"Hira");
const TAG_KANA: u32 = u32::from_be_bytes(*b"Kana");
const TAG_BOPO: u32 = u32::from_be_bytes(*b"Bopo");
const TAG_HANG: u32 = u32::from_be_bytes(*b"Hang");

/// Capacity of the stable JS staging record and the inline Rust prefix.
pub const MAX_FONT_STACK: usize = 4;

/// Resolved face entry matching `FaceUse` in `fontFileMeasure.ts`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FaceSlot {
    pub font_id: u32,
    pub upem: u32,
    pub feat_id: u32,
}

/// A resolved font stack. The original staging format uses four inline
/// slots. Longer native cascades borrow a stable slice for one measurement.
/// All accesses beyond the primary face use [Self::stack].
#[derive(Clone, Copy, Debug)]
pub struct FontSpec<'a> {
    /// Inline prefix, including the primary family.
    pub faces: [FaceSlot; MAX_FONT_STACK],
    /// Number of initialized inline entries.
    pub face_count: u8,
    pub px: f64,
    pub lang_id: u32,
    pub key_hash: u64,
    extended: &'a [FaceSlot],
    stack_hash: u64,
    clusters: bool,
}

impl<'a> FontSpec<'a> {
    /// Construct a compact font specification. For longer native
    /// sequences use [Self::borrowed] to retain the complete stack.
    pub fn new(faces: &[FaceSlot], px: f64, lang_id: u32) -> Self {
        Self::build(&faces[..faces.len().min(MAX_FONT_STACK)], &[], px, lang_id, true)
    }

    /// Decode the 1.x JS record. Its text run boundaries follow scalar
    /// coverage, including in stacks containing a combining mark.
    pub fn staged(faces: &[FaceSlot], px: f64, lang_id: u32) -> Self {
        Self::build(&faces[..faces.len().min(MAX_FONT_STACK)], &[], px, lang_id, false)
    }

    /// Find a face covering the complete grapheme. Keep its base on
    /// the first supporting face if none also contains all the marks.
    /// Join controls and variation selectors have no nominal ink.
    pub fn cluster_face(&self, reg: &ShaperRegistry, scalars: impl Iterator<Item = u32> + Clone) -> usize {
        let stack = self.stack();
        if stack.len() <= 1 {
            return 0;
        }
        let visible = |cp| !matches!(cp, 0x200c | 0x200d | 0xfe00..=0xfe0f | 0xe0100..=0xe01ef);
        let mut points = scalars.filter(|&cp| visible(cp));
        let Some(first) = points.next() else { return 0 };
        let mut base = None;
        for (i, face) in stack.iter().enumerate() {
            if self.covers(reg, face, first) {
                base.get_or_insert(i);
                if points.clone().all(|cp| self.covers(reg, face, cp)) {
                    return i;
                }
            }
        }
        base.unwrap_or(0)
    }

    /// Whether a face sets a character. The shaper derives a missing width
    /// of space from the word space, so such a space stays in the face of
    /// the text around it.
    #[inline]
    fn covers(&self, reg: &ShaperRegistry, face: &FaceSlot, cp: u32) -> bool {
        reg.has_glyph(face.font_id, cp)
            || self.clusters
                && matches!(cp, 0xa0 | 0x2000..=0x200a | 0x202f | 0x205f)
                && reg.has_glyph(face.font_id, 0x20)
    }

    /// Borrow the entire ordered set, including any late fallback faces.
    pub fn borrowed(faces: &'a [FaceSlot], px: f64, lang_id: u32) -> Self {
        if faces.len() <= MAX_FONT_STACK {
            Self::new(faces, px, lang_id)
        } else {
            Self::build(&faces[..MAX_FONT_STACK], faces, px, lang_id, true)
        }
    }

    fn mix(hash: u64, v: u64) -> u64 {
        (hash ^ v).wrapping_mul(0x0100_0000_01b3)
    }

    fn build(prefix: &[FaceSlot], extended: &'a [FaceSlot], px: f64, lang_id: u32, clusters: bool) -> Self {
        let mut faces = [FaceSlot::default(); MAX_FONT_STACK];
        faces[..prefix.len()].copy_from_slice(prefix);
        let full = if extended.is_empty() { prefix } else { extended };
        let mut h = Self::mix(0xcbf2_9ce4_8422_2325, full.len() as u64);
        for f in full {
            h = Self::mix(h, u64::from(f.font_id));
            h = Self::mix(h, u64::from(f.upem));
            h = Self::mix(h, u64::from(f.feat_id));
        }
        Self {
            faces,
            face_count: prefix.len() as u8,
            extended,
            px,
            lang_id,
            stack_hash: Self::mix(h, u64::from(clusters)),
            clusters,
            key_hash: 0,
        }
        .with_size(px)
    }

    /// Change the size without sharing the old word-cache identity.
    pub fn with_size(mut self, px: f64) -> Self {
        self.px = px;
        self.key_hash = Self::mix(Self::mix(self.stack_hash, px.to_bits()), u64::from(self.lang_id));
        self
    }

    /// All families in resolution order, with no allocation or host handle.
    #[inline]
    pub fn stack(&self) -> &[FaceSlot] {
        if self.extended.is_empty() { &self.faces[..usize::from(self.face_count)] } else { self.extended }
    }

    #[inline]
    pub fn is_valid(&self) -> bool {
        self.face_count > 0 && self.faces[0].font_id != 0 && self.faces[0].upem != 0 && self.px > 0.0
    }
}

/// Cached advance + optional ink box (in px, matching `FontFileMetrics`).
#[derive(Clone, Copy, Debug)]
pub struct WordMetrics {
    pub advance: f64,
    pub ascent: f64,
    pub descent: f64,
    pub has_ink: bool,
}

/// Whether `text` contains any Arabic-script code unit whose ink is kept eagerly
/// alongside advance (matching `hasArabicInk` in `measure/canvas/widths.ts`).
#[inline]
pub fn has_arabic_ink(text: &[u16]) -> bool {
    for &c in text {
        if c < 0x0600 {
            continue;
        }
        if c <= 0x06FF
            || (0x0750..=0x077F).contains(&c)
            || (0x0870..=0x08FF).contains(&c)
            || (0xFB50..=0xFDFF).contains(&c)
            || (0xFE70..=0xFEFF).contains(&c)
        {
            return true;
        }
    }
    false
}

#[inline]
fn is_ascii_alpha(c: u16) -> bool {
    (0x41..=0x5A).contains(&c) || (0x61..=0x7A).contains(&c)
}

#[inline]
fn is_pure_ascii_alpha(text: &[u16]) -> bool {
    !text.is_empty() && text.iter().all(|&c| is_ascii_alpha(c))
}

#[inline]
fn is_pure_arabic_word(text: &[u16]) -> bool {
    if text.is_empty() {
        return false;
    }
    let c0 = text[0];
    ((0x0621..=0x063A).contains(&c0) || (0x0641..=0x064A).contains(&c0))
        && text[1..].iter().all(|&c| (0x0621..=0x063A).contains(&c) || (0x0640..=0x065F).contains(&c) || c == 0x0670)
}

#[derive(Clone, Copy, Default)]
struct CacheEntry {
    hash: u64,
    font_hash: u64,
    text_off: u32,
    text_len: u16,
    flags: u8, // bit 0: occupied, bit 1: rtl, bit 2: has_ink
    advance: f64,
    ascent: f64,
    descent: f64,
}

const FLAG_OCCUPIED: u8 = 1;
const FLAG_RTL: u8 = 2;
const FLAG_HAS_INK: u8 = 4;
const MAX_CACHE_ENTRIES: usize = 262_144;
// A short paragraph needs only a handful of words. Reach the former
// first allocation in two growth steps, then retain the book policy.
const INITIAL_SLOTS: usize = 64;
const BOOK_SLOTS: usize = 4096;

/// Bounded open-addressed FNV-1a word-width & ink cache backed by a flat UTF-16 pool.
pub struct WordMeasureCache {
    table: Vec<CacheEntry>,
    pool: Vec<u16>,
    count: usize,
    // Reusable scratch for textRuns
    types: Vec<u8>,
    dirs: Vec<u8>,
    runs: Vec<TextRun>,
    sanitized: Vec<u16>,
}

impl Default for WordMeasureCache {
    fn default() -> Self {
        Self::new()
    }
}

impl WordMeasureCache {
    pub fn new() -> Self {
        Self {
            table: Vec::new(),
            pool: Vec::new(),
            count: 0,
            types: Vec::new(),
            dirs: Vec::new(),
            runs: Vec::new(),
            sanitized: Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.table.clear();
        self.pool.clear();
        self.count = 0;
    }

    #[inline]
    fn hash_key(font_hash: u64, rtl: bool, text: &[u16]) -> u64 {
        let mut h = font_hash ^ if rtl { 0x9E37_79B9_7F4A_7C15 } else { 0 };
        for &c in text {
            h ^= u64::from(c);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        // Final avalanche so short Arabic words spread cleanly.
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        h
    }

    fn ensure_capacity(&mut self) {
        if self.count >= MAX_CACHE_ENTRIES {
            self.clear();
        }
        if self.table.is_empty() {
            self.table.resize(INITIAL_SLOTS, CacheEntry::default());
            return;
        }
        if (self.count + 1) * 10 >= self.table.len() * 7 {
            let growth = if self.table.len() < BOOK_SLOTS { 8 } else { 2 };
            let new_cap = (self.table.len() * growth).min(524_288);
            if new_cap <= self.table.len() {
                self.clear();
                self.table.resize(INITIAL_SLOTS, CacheEntry::default());
                return;
            }
            let mask = new_cap - 1;
            let mut next = vec![CacheEntry::default(); new_cap];
            for entry in &self.table {
                if (entry.flags & FLAG_OCCUPIED) == 0 {
                    continue;
                }
                let mut slot = (entry.hash as usize) & mask;
                while (next[slot].flags & FLAG_OCCUPIED) != 0 {
                    slot = (slot + 1) & mask;
                }
                next[slot] = *entry;
            }
            self.table = next;
        }
    }

    /// Measures `text` under `font` with direction `rtl`.
    /// When `want_ink` is true (or `text` holds Arabic script), also computes
    /// tight ink ascent/descent in the same shaping pass.
    /// Returns `None` if `text` contains characters outside the verified Rust
    /// `textRuns` domain so the caller can fall back to JS.
    pub fn measure(
        &mut self,
        reg: &mut ShaperRegistry,
        font: &FontSpec,
        text: &[u16],
        rtl: bool,
        want_ink: bool,
    ) -> Option<WordMetrics> {
        if text.is_empty() {
            return Some(WordMetrics { advance: 0.0, ascent: 0.0, descent: 0.0, has_ink: true });
        }
        if !font.is_valid() {
            return None;
        }
        let eff_rtl = rtl && !is_pure_arabic_word(text) && !is_pure_ascii_alpha(text);
        let rtl_flag = if eff_rtl { FLAG_RTL } else { 0 };
        let hash = Self::hash_key(font.key_hash, eff_rtl, text);

        if !self.table.is_empty() {
            let mask = self.table.len() - 1;
            let mut slot = (hash as usize) & mask;
            loop {
                let e = self.table[slot];
                if (e.flags & FLAG_OCCUPIED) == 0 {
                    break;
                }
                if e.hash == hash
                    && e.font_hash == font.key_hash
                    && (e.flags & FLAG_RTL) == rtl_flag
                    && usize::from(e.text_len) == text.len()
                {
                    let off = e.text_off as usize;
                    if &self.pool[off..off + text.len()] == text {
                        if !want_ink || (e.flags & FLAG_HAS_INK) != 0 {
                            return Some(WordMetrics {
                                advance: e.advance,
                                ascent: e.ascent,
                                descent: e.descent,
                                has_ink: (e.flags & FLAG_HAS_INK) != 0,
                            });
                        }
                        // Upgrade cached advance-only entry with ink.
                        let res = self.measure_uncached(reg, font, text, eff_rtl, true)?;
                        self.table[slot].ascent = res.ascent;
                        self.table[slot].descent = res.descent;
                        self.table[slot].flags |= FLAG_HAS_INK;
                        return Some(res);
                    }
                }
                slot = (slot + 1) & mask;
            }
        }

        let compute_ink = want_ink || has_arabic_ink(text);
        let res = self.measure_uncached(reg, font, text, eff_rtl, compute_ink)?;
        if text.len() <= u16::MAX as usize {
            self.ensure_capacity();
            let mask = self.table.len() - 1;
            let mut slot = (hash as usize) & mask;
            while (self.table[slot].flags & FLAG_OCCUPIED) != 0 {
                slot = (slot + 1) & mask;
            }
            let text_off = self.pool.len() as u32;
            self.pool.extend_from_slice(text);
            self.table[slot] = CacheEntry {
                hash,
                font_hash: font.key_hash,
                text_off,
                text_len: text.len() as u16,
                flags: FLAG_OCCUPIED | rtl_flag | if res.has_ink { FLAG_HAS_INK } else { 0 },
                advance: res.advance,
                ascent: res.ascent,
                descent: res.descent,
            };
            self.count += 1;
        }
        Some(res)
    }

    /// Measure a rich word or a piece on either side of a discretionary.
    /// A native word can carry one or more full-em spaces on a fallback
    /// face. Keep each script run in the ordinary cache under its own key.
    pub(crate) fn piece_advance(
        &mut self,
        reg: &mut ShaperRegistry,
        font: &FontSpec,
        text: &[u16],
        rtl: bool,
    ) -> Option<f64> {
        if let Some(m) = self.measure(reg, font, text, rtl, false) {
            return Some(m.advance);
        }
        if !font.clusters || rtl || !text.contains(&0x3000) {
            return None;
        }
        let gap = self.measure_single_bmp(reg, font, 0x3000)?;
        let mut words = text.split(|&u| u == 0x3000);
        let mut advance = self.measure(reg, font, words.next()?, false, false)?.advance;
        for word in words {
            // Never project a boundary inside a marked grapheme.
            if word.first().is_some_and(|&c| is_mark_bmp(c) || matches!(c, 0x200d | 0xfe00..=0xfe0f)) {
                return None;
            }
            advance += gap + self.measure(reg, font, word, false, false)?.advance;
        }
        Some(advance)
    }

    fn measure_uncached(
        &mut self,
        reg: &mut ShaperRegistry,
        font: &FontSpec,
        raw_text: &[u16],
        ctx_rtl: bool,
        ink: bool,
    ) -> Option<WordMetrics> {
        // Replace U+2028 / U+2029 with space (matching `fontFileMeasure.ts`).
        let has_sep = raw_text.iter().any(|&c| c == 0x2028 || c == 0x2029);
        let text_len = raw_text.len();
        if has_sep {
            self.sanitized.clear();
            self.sanitized.reserve(text_len);
            for &c in raw_text {
                self.sanitized.push(if c == 0x2028 || c == 0x2029 { 0x20 } else { c });
            }
        }
        let text: &[u16] = if has_sep { &self.sanitized } else { raw_text };

        // Fast path 1: single space.
        if text.len() == 1 && text[0] == 0x20 {
            let fi = face_for(reg, font, 0x20);
            let face = font.stack()[fi];
            let m = reg.measure_utf16(
                face.font_id,
                text,
                0,
                1,
                if ctx_rtl { Direction::RightToLeft } else { Direction::LeftToRight },
                None,
                font.lang_id,
                face.feat_id,
                0.0,
                0.0,
                None,
                ink,
            );
            let advance = (m.advance * font.px) / f64::from(face.upem);
            let (ascent, descent) = if ink && !m.ink_left.is_nan() {
                let k = font.px / f64::from(face.upem);
                (m.ink_top * k, -m.ink_bottom * k)
            } else {
                (0.0, 0.0)
            };
            return Some(WordMetrics { advance, ascent, descent, has_ink: ink });
        }

        // Fast path 2: pure ASCII Latin letters.
        if is_pure_ascii_alpha(text) {
            return Some(shape_single_script(reg, font, text, script_from_tag(TAG_LATN), Direction::LeftToRight, ink));
        }

        // Fast path 3: pure Arabic letters & vowel marks (matching `textRuns.ts` lines 206-215).
        if is_pure_arabic_word(text) {
            return Some(shape_single_script(reg, font, text, script_from_tag(TAG_ARAB), Direction::RightToLeft, ink));
        }

        // General verified path: check that every code unit is in our verified BMP domain
        // and does not trigger `canvasWords` CJK/space cuts.
        if !build_verified_runs(reg, font, text, ctx_rtl, &mut self.types, &mut self.dirs, &mut self.runs) {
            if !font.clusters || ctx_rtl || ink {
                return None;
            }
            let advance = clusters::advance(reg, font, text)?;
            return Some(WordMetrics { advance, ascent: 0., descent: 0., has_ink: false });
        }

        let mut advance = 0.0_f64;
        let mut top = f64::NEG_INFINITY;
        let mut bottom = f64::INFINITY;
        let mut has_any_ink = false;
        for run in &self.runs {
            let face = font.stack()[run.face];
            let dir = if run.rtl { Direction::RightToLeft } else { Direction::LeftToRight };
            let m = reg.measure_utf16(
                face.font_id,
                text,
                run.from,
                run.to,
                dir,
                run.script,
                font.lang_id,
                face.feat_id,
                0.0,
                0.0,
                None,
                ink,
            );
            advance += (m.advance * font.px) / f64::from(face.upem);
            if ink && !m.ink_left.is_nan() {
                let k = font.px / f64::from(face.upem);
                let rt = m.ink_top * k;
                let rb = m.ink_bottom * k;
                if rt > top {
                    top = rt;
                }
                if rb < bottom {
                    bottom = rb;
                }
                has_any_ink = true;
            }
        }
        let (ascent, descent) = if ink && has_any_ink { (top, -bottom) } else { (0.0, 0.0) };
        Some(WordMetrics { advance, ascent, descent, has_ink: ink })
    }

    /// Measures a single BMP code unit in LTR context (matching `measureTextWidth`
    /// for single-character CJK cells, punctuation, and symbols in horizontal CJK
    /// composition). Shares storage with `measure` under a separate key.
    pub fn measure_single_bmp(&mut self, reg: &mut ShaperRegistry, font: &FontSpec, c: u16) -> Option<f64> {
        self.measure_cell(reg, font, c, false)
    }

    pub(crate) fn measure_cell(
        &mut self,
        reg: &mut ShaperRegistry,
        font: &FontSpec,
        c: u16,
        latin_cells: bool,
    ) -> Option<f64> {
        if !font.is_valid() || c < 0x20 || (0xD800..=0xDFFF).contains(&c) || is_invisible_bmp(c) {
            return None;
        }
        let latin = latin_cells && c <= 0xff;
        // Cells can measure ideographs for which a word query must return
        // None. Keep both cell scripts separate from the word key, so a
        // previous paragraph cannot change the next one's shaping path.
        let font_hash = FontSpec::mix(font.key_hash, if latin { u64::from(TAG_LATN) } else { 0 });
        let text = [c];
        let hash = Self::hash_key(font_hash, false, &text);
        if !self.table.is_empty() {
            let mask = self.table.len() - 1;
            let mut slot = (hash as usize) & mask;
            loop {
                let e = self.table[slot];
                if (e.flags & FLAG_OCCUPIED) == 0 {
                    break;
                }
                if e.hash == hash && e.font_hash == font_hash && (e.flags & FLAG_RTL) == 0 && e.text_len == 1 {
                    let off = e.text_off as usize;
                    if self.pool[off] == c {
                        return Some(e.advance);
                    }
                }
                slot = (slot + 1) & mask;
            }
        }

        let (script_tag, is_rtl) = if latin { (TAG_LATN, false) } else { classify_single_bmp(c)? };
        let face_idx = face_for(reg, font, u32::from(c));
        let face = font.stack()[face_idx];
        let dir = if is_rtl { Direction::RightToLeft } else { Direction::LeftToRight };
        let script = if script_tag == 0 { None } else { script_from_tag(script_tag) };
        let m = reg.measure_utf16(
            face.font_id,
            &text,
            0,
            1,
            dir,
            script,
            font.lang_id,
            face.feat_id,
            0.0,
            0.0,
            None,
            false,
        );
        let advance = (m.advance * font.px) / f64::from(face.upem);

        self.ensure_capacity();
        let mask = self.table.len() - 1;
        let mut slot = (hash as usize) & mask;
        while (self.table[slot].flags & FLAG_OCCUPIED) != 0 {
            slot = (slot + 1) & mask;
        }
        let text_off = self.pool.len() as u32;
        self.pool.push(c);
        self.table[slot] = CacheEntry {
            hash,
            font_hash,
            text_off,
            text_len: 1,
            flags: FLAG_OCCUPIED,
            advance,
            ascent: 0.0,
            descent: 0.0,
        };
        self.count += 1;
        Some(advance)
    }
}

#[derive(Clone, Copy)]
struct TextRun {
    from: usize,
    to: usize,
    script: Option<Script>,
    rtl: bool,
    level: u8,
    face: usize,
}

#[inline]
fn face_for(reg: &ShaperRegistry, font: &FontSpec, cp: u32) -> usize {
    let stack = font.stack();
    if stack.len() == 1 {
        return 0;
    }
    for (i, face) in stack.iter().enumerate() {
        if font.covers(reg, face, cp) {
            return i;
        }
    }
    0
}

// Word fast paths have already excluded surrogate pairs and complex
// scripts here. For verified BMP letters, carry the selected face over
// all following diacritics. Each mark is scanned at most once per face.
#[inline]
fn bmp_face(reg: &ShaperRegistry, font: &FontSpec, text: &[u16], i: usize, previous: Option<usize>) -> usize {
    if font.face_count == 1 {
        return 0;
    }
    if font.clusters {
        if let Some(face) = previous
            && text[i] >= 0x300
            && is_mark_bmp(text[i])
            && !is_run_break_bmp(text[i - 1])
        {
            return face;
        }
        if i + 1 < text.len() && text[i + 1] >= 0x300 && is_mark_bmp(text[i + 1]) {
            let mut end = i + 2;
            while end < text.len() && is_mark_bmp(text[end]) {
                end += 1;
            }
            return font.cluster_face(reg, text[i..end].iter().copied().map(u32::from));
        }
    }
    face_for(reg, font, u32::from(text[i]))
}

fn shape_single_script(
    reg: &mut ShaperRegistry,
    font: &FontSpec,
    text: &[u16],
    script: Option<Script>,
    dir: Direction,
    ink: bool,
) -> WordMetrics {
    let n = text.len();
    if font.face_count == 1 {
        let face = font.faces[0];
        let m =
            reg.measure_utf16(face.font_id, text, 0, n, dir, script, font.lang_id, face.feat_id, 0.0, 0.0, None, ink);
        let advance = (m.advance * font.px) / f64::from(face.upem);
        let (ascent, descent) = if ink && !m.ink_left.is_nan() {
            let k = font.px / f64::from(face.upem);
            (m.ink_top * k, -m.ink_bottom * k)
        } else {
            (0.0, 0.0)
        };
        return WordMetrics { advance, ascent, descent, has_ink: ink };
    }

    let mut cur_face = bmp_face(reg, font, text, 0, None);
    let mut from = 0;
    let mut advance = 0.0_f64;
    let mut top = f64::NEG_INFINITY;
    let mut bottom = f64::INFINITY;
    let mut has_any_ink = false;
    for i in 1..=n {
        let next_face = if i < n { bmp_face(reg, font, text, i, Some(cur_face)) } else { usize::MAX };
        if next_face != cur_face {
            let face = font.stack()[cur_face];
            let m = reg.measure_utf16(
                face.font_id,
                text,
                from,
                i,
                dir,
                script,
                font.lang_id,
                face.feat_id,
                0.0,
                0.0,
                None,
                ink,
            );
            advance += (m.advance * font.px) / f64::from(face.upem);
            if ink && !m.ink_left.is_nan() {
                let k = font.px / f64::from(face.upem);
                if m.ink_top * k > top {
                    top = m.ink_top * k;
                }
                if m.ink_bottom * k < bottom {
                    bottom = m.ink_bottom * k;
                }
                has_any_ink = true;
            }
            from = i;
            cur_face = next_face;
        }
    }
    let (ascent, descent) = if ink && has_any_ink { (top, -bottom) } else { (0.0, 0.0) };
    WordMetrics { advance, ascent, descent, has_ink: ink }
}

// ---------------------------------------------------------------------------
// Verified BMP script / property classification matching `textRuns.ts`
// ---------------------------------------------------------------------------

#[inline]
fn in_ranges16(ranges: &[(u16, u16)], c: u16) -> bool {
    let mut lo = 0;
    let mut hi = ranges.len();
    while lo < hi {
        let mid = lo + ((hi - lo) >> 1);
        let (a, b) = ranges[mid];
        if c < a {
            hi = mid;
        } else if c > b {
            lo = mid + 1;
        } else {
            return true;
        }
    }
    false
}

const LATN_BMP: &[(u16, u16)] = &[
    (0x0041, 0x005A),
    (0x0061, 0x007A),
    (0x00AA, 0x00AA),
    (0x00BA, 0x00BA),
    (0x00C0, 0x00D6),
    (0x00D8, 0x00F6),
    (0x00F8, 0x02B8),
    (0x02E0, 0x02E4),
    (0x1D00, 0x1D25),
    (0x1D2C, 0x1D5C),
    (0x1D62, 0x1D65),
    (0x1D6B, 0x1D77),
    (0x1D79, 0x1DBE),
    (0x1E00, 0x1EFF),
    (0x2071, 0x2071),
    (0x207F, 0x207F),
    (0x2090, 0x209C),
    (0x212A, 0x212B),
    (0x2132, 0x2132),
    (0x214E, 0x214E),
    (0x2160, 0x2188),
    (0x2C60, 0x2C7F),
    (0xA722, 0xA787),
    (0xA78B, 0xA7DC),
    (0xA7F1, 0xA7FF),
    (0xAB30, 0xAB5A),
    (0xAB5C, 0xAB64),
    (0xAB66, 0xAB69),
    (0xFB00, 0xFB06),
    (0xFF21, 0xFF3A),
    (0xFF41, 0xFF5A),
];

const GREK_BMP: &[(u16, u16)] = &[
    (0x0370, 0x0373),
    (0x0375, 0x0377),
    (0x037A, 0x037D),
    (0x037F, 0x037F),
    (0x0384, 0x0384),
    (0x0386, 0x0386),
    (0x0388, 0x038A),
    (0x038C, 0x038C),
    (0x038E, 0x03A1),
    (0x03A3, 0x03E1),
    (0x03F0, 0x03FF),
    (0x1D26, 0x1D2A),
    (0x1D5D, 0x1D61),
    (0x1D66, 0x1D6A),
    (0x1DBF, 0x1DBF),
    (0x1F00, 0x1F15),
    (0x1F18, 0x1F1D),
    (0x1F20, 0x1F45),
    (0x1F48, 0x1F4D),
    (0x1F50, 0x1F57),
    (0x1F59, 0x1F59),
    (0x1F5B, 0x1F5B),
    (0x1F5D, 0x1F5D),
    (0x1F5F, 0x1F7D),
    (0x1F80, 0x1FB4),
    (0x1FB6, 0x1FC4),
    (0x1FC6, 0x1FD3),
    (0x1FD6, 0x1FDB),
    (0x1FDD, 0x1FEF),
    (0x1FF2, 0x1FF4),
    (0x1FF6, 0x1FFE),
    (0x2126, 0x2126),
    (0xAB65, 0xAB65),
];

const CYRL_BMP: &[(u16, u16)] = &[
    (0x0400, 0x0484),
    (0x0487, 0x052F),
    (0x1C80, 0x1C8A),
    (0x1D2B, 0x1D2B),
    (0x1D78, 0x1D78),
    (0x2DE0, 0x2DFF),
    (0xA640, 0xA69F),
    (0xFE2E, 0xFE2F),
];

const HEBR_BMP: &[(u16, u16)] = &[
    (0x0591, 0x05C7),
    (0x05D0, 0x05EA),
    (0x05EF, 0x05F4),
    (0xFB1D, 0xFB36),
    (0xFB38, 0xFB3C),
    (0xFB3E, 0xFB3E),
    (0xFB40, 0xFB41),
    (0xFB43, 0xFB44),
    (0xFB46, 0xFB4F),
];

const ARAB_BMP: &[(u16, u16)] = &[
    (0x0600, 0x0604),
    (0x0606, 0x060B),
    (0x060D, 0x061A),
    (0x061C, 0x061E),
    (0x0620, 0x063F),
    (0x0641, 0x064A),
    (0x0656, 0x066F),
    (0x0671, 0x06DC),
    (0x06DE, 0x06FF),
    (0x0750, 0x077F),
    (0x0870, 0x0891),
    (0x0897, 0x08E1),
    (0x08E3, 0x08FF),
    (0xFB50, 0xFD3D),
    (0xFD40, 0xFDCF),
    (0xFDF0, 0xFDFF),
    (0xFE70, 0xFE74),
    (0xFE76, 0xFEFC),
];

const INVISIBLE_BMP: &[(u16, u16)] = &[
    (0x00AD, 0x00AD),
    (0x034F, 0x034F),
    (0x061C, 0x061C),
    (0x115F, 0x1160),
    (0x17B4, 0x17B5),
    (0x180B, 0x180F),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x206F),
    (0x3164, 0x3164),
    (0xFE00, 0xFE0F),
    (0xFEFF, 0xFEFF),
    (0xFFA0, 0xFFA0),
    (0xFFF0, 0xFFF8),
];

#[inline]
fn is_invisible_bmp(c: u16) -> bool {
    in_ranges16(INVISIBLE_BMP, c)
}

#[inline]
fn is_run_break_bmp(c: u16) -> bool {
    matches!(c, 0x00AD | 0x200B | 0x200E | 0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)
}

#[inline]
fn is_arabic_number_bmp(c: u16) -> bool {
    matches!(c, 0x0600..=0x0605 | 0x0660..=0x0669 | 0x066B | 0x066C | 0x06DD | 0x0890 | 0x0891 | 0x08E2)
}

#[inline]
fn is_rtl_neutral_bmp(c: u16) -> bool {
    matches!(
        c,
        0x0606
            | 0x0607
            | 0x0609
            | 0x060A
            | 0x060E
            | 0x060F
            | 0x066A
            | 0x06DE
            | 0x06E9
            | 0x07F6..=0x07F9
            | 0xFB29
            | 0xFD40..=0xFD4F
            | 0xFDCF
            | 0xFDFD..=0xFDFF
    )
}

#[inline]
fn is_digit_bmp(c: u16) -> bool {
    (0x0030..=0x0039).contains(&c) || (0x0660..=0x0669).contains(&c) || (0x06F0..=0x06F9).contains(&c)
}

#[inline]
fn is_mark_bmp(c: u16) -> bool {
    matches!(
        c,
        0x0300..=0x036F
            | 0x0483..=0x0489
            | 0x0591..=0x05BD
            | 0x05BF
            | 0x05C1..=0x05C2
            | 0x05C4..=0x05C5
            | 0x05C7
            | 0x0610..=0x061A
            | 0x064B..=0x065F
            | 0x0670
            | 0x06D6..=0x06DC
            | 0x06DF..=0x06E4
            | 0x06E7..=0x06E8
            | 0x06EA..=0x06ED
            | 0x08CA..=0x08E1
            | 0x08E3..=0x08FF
            | 0x20D0..=0x20F0
            | 0xFE00..=0xFE0F
            | 0xFE20..=0xFE2F
    )
}

#[inline]
fn is_rtl_punct_bmp(c: u16) -> bool {
    matches!(c, 0x061B | 0x061F | 0x0640)
}

#[inline]
fn is_number_sep(c: u16) -> bool {
    matches!(c, 0x002E | 0x002C | 0x003A | 0x002F | 0x002B | 0x002D | 0x060C)
}

const HANI_BMP: &[(u16, u16)] = &[
    (0x2E80, 0x2E99),
    (0x2E9B, 0x2EF3),
    (0x2F00, 0x2FD5),
    (0x3005, 0x3005),
    (0x3007, 0x3007),
    (0x3021, 0x3029),
    (0x3038, 0x303B),
    (0x3400, 0x4DBF),
    (0x4E00, 0x9FFF),
    (0xF900, 0xFA6D),
    (0xFA70, 0xFAD9),
];

const HIRA_BMP: &[(u16, u16)] = &[(0x3041, 0x3096), (0x309D, 0x309F)];

const KANA_BMP: &[(u16, u16)] = &[
    (0x30A1, 0x30FA),
    (0x30FD, 0x30FF),
    (0x31F0, 0x31FF),
    (0x32D0, 0x32FE),
    (0x3300, 0x3357),
    (0xFF66, 0xFF6F),
    (0xFF71, 0xFF9D),
];

const BOPO_BMP: &[(u16, u16)] = &[(0x02EA, 0x02EB), (0x3105, 0x312F), (0x31A0, 0x31BF)];

const HANG_BMP: &[(u16, u16)] = &[
    (0x1100, 0x11FF),
    (0x302E, 0x302F),
    (0x3131, 0x318E),
    (0x3200, 0x321E),
    (0x3260, 0x327E),
    (0xA960, 0xA97C),
    (0xAC00, 0xD7A3),
    (0xD7B0, 0xD7C6),
    (0xD7CB, 0xD7FB),
    (0xFFA0, 0xFFBE),
    (0xFFC2, 0xFFC7),
    (0xFFCA, 0xFFCF),
    (0xFFD2, 0xFFD7),
    (0xFFDA, 0xFFDC),
];

/// Classifies a single BMP code unit for `measure_single_bmp`, matching `textRuns.ts`
/// `scriptOf(c)` + `RTL` for CJK, Latin, Greek, Cyrillic, Hebrew, Arabic, and
/// common punctuation/symbols (Zyyy/Zinh -> `0`).
#[inline]
fn classify_single_bmp(c: u16) -> Option<(u32, bool)> {
    // Fast paths for the vast majority of CJK text.
    if (0x4E00..=0x9FFF).contains(&c) || (0x3400..=0x4DBF).contains(&c) {
        return Some((TAG_HANI, false));
    }
    if (0x3000..=0x30FF).contains(&c) {
        if in_ranges16(HIRA_BMP, c) {
            return Some((TAG_HIRA, false));
        }
        if in_ranges16(KANA_BMP, c) {
            return Some((TAG_KANA, false));
        }
        if in_ranges16(HANI_BMP, c) {
            return Some((TAG_HANI, false));
        }
        if (0x302E..=0x302F).contains(&c) {
            return Some((TAG_HANG, false));
        }
        return Some((0, false));
    }
    if (0xFF00..=0xFFEF).contains(&c) {
        if in_ranges16(LATN_BMP, c) {
            return Some((TAG_LATN, false));
        }
        if in_ranges16(KANA_BMP, c) {
            return Some((TAG_KANA, false));
        }
        if in_ranges16(HANG_BMP, c) {
            return Some((TAG_HANG, false));
        }
        return Some((0, false));
    }
    if in_ranges16(HANI_BMP, c) {
        return Some((TAG_HANI, false));
    }
    if in_ranges16(HANG_BMP, c) {
        return Some((TAG_HANG, false));
    }
    if in_ranges16(BOPO_BMP, c) {
        return Some((TAG_BOPO, false));
    }
    if in_ranges16(KANA_BMP, c) {
        return Some((TAG_KANA, false));
    }
    if let Some(v) = classify_verified_bmp(c) {
        return Some(v);
    }
    // Common CJK/symbol/punctuation blocks with Script=Common (Zyyy).
    let common_cjk = (0x2000..=0x27BF).contains(&c)
        || (0x2900..=0x2BFF).contains(&c)
        || (0x2E00..=0x2E7F).contains(&c)
        || (0x2FF0..=0x2FFF).contains(&c)
        || (0x3190..=0x319F).contains(&c)
        || (0x31C0..=0x31EF).contains(&c)
        || (0x3220..=0x325F).contains(&c)
        || (0x327F..=0x32CF).contains(&c)
        || (0x32FF..=0x33FF).contains(&c)
        || (0xFE10..=0xFE1F).contains(&c)
        || (0xFE30..=0xFE6F).contains(&c);
    if common_cjk { Some((0, false)) } else { None }
}

/// Classifies a BMP code unit into `(script_tag, is_rtl_script)` if it belongs
/// to our verified subset (`0` tag = Zyyy/Zinh no-script), or `None` if it is
/// an unsupported script/surrogate/canvasWords-cut char that should fall back to JS.
#[inline]
fn classify_verified_bmp(c: u16) -> Option<(u32, bool)> {
    // Reject surrogates and any character >= 0x2020 that might trigger `canvasWords` cuts
    // (we allow common non-cutting punctuation/math in 0x2020..=0x22FF and Arabic pres forms).
    if (0xD800..=0xDFFF).contains(&c) {
        return None;
    }
    if c >= 0x2020 {
        let safe = (0x2022..=0x202F).contains(&c)
            || (0x2031..=0x203A).contains(&c)
            || (0x203D..=0x2041).contains(&c)
            || (0x2043..=0x2046).contains(&c)
            || (0x2052..=0x206F).contains(&c)
            || (0x2070..=0x208E).contains(&c)
            || (0x20A0..=0x20C1).contains(&c)
            || (0x20D0..=0x20F0).contains(&c)
            || (0x2190..=0x2193).contains(&c)
            || (0x2196..=0x22FF).contains(&c)
            || (0xFB50..=0xFDCF).contains(&c)
            || (0xFDF0..=0xFDFF).contains(&c)
            || (0xFE70..=0xFE74).contains(&c)
            || (0xFE76..=0xFEFC).contains(&c)
            || c == 0xFEFF;
        if !safe {
            return None;
        }
    }
    if in_ranges16(LATN_BMP, c) {
        return Some((TAG_LATN, false));
    }
    if in_ranges16(ARAB_BMP, c) {
        return Some((TAG_ARAB, true));
    }
    if in_ranges16(GREK_BMP, c) {
        return Some((TAG_GREK, false));
    }
    if in_ranges16(CYRL_BMP, c) {
        return Some((TAG_CYRL, false));
    }
    if in_ranges16(HEBR_BMP, c) {
        return Some((TAG_HEBR, true));
    }
    // Check verified NO_SCRIPT (Zyyy / Zinh) ranges:
    let no_script = (c <= 0x036F && !(0x02EA..=0x02EB).contains(&c))
        || (0x0600..=0x06FF).contains(&c)
        || ((0x2000..=0x22FF).contains(&c)
            && !matches!(c, 0x2065 | 0x2072..=0x2073 | 0x208F | 0x209D..=0x209F | 0x20C2..=0x20CF | 0x20F1..=0x20FF | 0x218C..=0x218F))
        || matches!(c, 0xFD3E | 0xFD3F | 0xFEFF);
    if no_script { Some((0, false)) } else { None }
}

/// Runs `textRuns.ts` logic for a single word without spaces/tabs/CJK cuts.
/// Returns `false` if any character is outside our verified domain.
fn build_verified_runs(
    reg: &ShaperRegistry,
    font: &FontSpec,
    text: &[u16],
    ctx_rtl: bool,
    types: &mut Vec<u8>,
    dirs: &mut Vec<u8>,
    runs: &mut Vec<TextRun>,
) -> bool {
    let n = text.len();
    types.clear();
    types.resize(n, 0);
    dirs.clear();
    dirs.resize(n, 0);
    runs.clear();

    let base: u8 = u8::from(ctx_rtl);
    let mut strong = base;

    for i in 0..n {
        let c = text[i];
        // Space or tab inside a multi-char string triggers `canvasWords` splitting -> fall back.
        if n > 1 && (c == 0x20 || c == 0x09) {
            return false;
        }
        let Some((sc_tag, is_rtl_sc)) = classify_verified_bmp(c) else {
            return false;
        };
        let t: u8 = if is_arabic_number_bmp(c) {
            3
        } else if is_digit_bmp(c) {
            if strong == 0 { 0 } else { 3 }
        } else if is_rtl_neutral_bmp(c) {
            4
        } else if sc_tag != 0 {
            u8::from(is_rtl_sc)
        } else if is_mark_bmp(c) {
            if i > 0 { types[i - 1] } else { 4 }
        } else if is_rtl_punct_bmp(c) {
            1
        } else if is_number_sep(c)
            && i > 0
            && types[i - 1] == 3
            && i + 1 < n
            && (is_arabic_number_bmp(text[i + 1]) || is_digit_bmp(text[i + 1]))
        {
            3
        } else {
            4
        };
        types[i] = t;
        if t == 0 || t == 1 {
            strong = t;
        }
    }

    let mut i = 0;
    while i < n {
        let t = types[i];
        if t != 4 {
            dirs[i] = if t == 1 {
                1
            } else if t == 3 || base != 0 {
                2
            } else {
                0
            };
            i += 1;
            continue;
        }
        let mut j = i;
        while j < n && types[j] == 4 {
            j += 1;
        }
        let tb = if i > 0 { types[i - 1] } else { base };
        let ta = if j < n { types[j] } else { base };
        let before = if tb == 3 { 1 } else { tb };
        let after = if ta == 3 { 1 } else { ta };
        let d = if before == after { before } else { base };
        let fill = if d == 1 {
            1
        } else if base == 0 {
            0
        } else {
            2
        };
        for slot in &mut dirs[i..j] {
            *slot = fill;
        }
        i = j;
    }

    let mut script_tag: u32 = 0;
    let mut face: isize = -1;
    let mut dir: i8 = -1;
    let mut from: usize = 0;

    let close = |runs: &mut Vec<TextRun>, from: usize, to: usize, script_tag: u32, dir: i8, face: isize| {
        if to > from {
            runs.push(TextRun {
                from,
                to,
                script: script_from_tag(script_tag),
                rtl: dir == 1,
                level: if dir < 0 { 0 } else { dir as u8 },
                face: if face < 0 { 0 } else { face as usize },
            });
        }
    };

    for i in 0..n {
        let c = text[i];
        if c < 0x20 {
            continue;
        }
        if is_invisible_bmp(c) {
            if is_run_break_bmp(c) {
                close(runs, from, i, script_tag, dir, face);
                from = i + 1;
            }
            continue;
        }
        let f = bmp_face(reg, font, text, i, (face >= 0).then_some(face as usize)) as isize;
        let (s, _) = classify_verified_bmp(c).unwrap();
        let d = dirs[i] as i8;
        let new_script = s != 0 && s != script_tag;
        let new_face = f != face && face >= 0;
        let new_dir = d != dir && dir >= 0;
        if new_script && script_tag == 0 && !new_dir && (!new_face || font.clusters) {
            // In a native stack a word can span several files of one
            // family. Resolve its leading punctuation before the file cut.
            if new_face {
                close(runs, from, i, s, dir, face);
                from = i;
            }
            let s_opt = script_from_tag(s);
            for r in runs.iter_mut() {
                if r.script.is_none() && r.level == d as u8 {
                    r.script = s_opt;
                }
            }
            script_tag = s;
        } else if new_script || new_face || new_dir {
            close(runs, from, i, script_tag, dir, face);
            from = i;
            if new_script {
                script_tag = s;
            }
        }
        face = f;
        dir = d;
    }
    close(runs, from, n, script_tag, dir, face);
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_cache_growth_preserves_every_entry_and_clear_reuses_small_scratch() {
        let mut words = WordMeasureCache::new();
        assert_eq!(words.table.len(), 0);
        for i in 0..5000 {
            words.ensure_capacity();
            if i == 0 {
                assert_eq!(words.table.len(), 64);
            }
            let hash = WordMeasureCache::hash_key(1, false, &[i as u16]);
            let mask = words.table.len() - 1;
            let mut slot = hash as usize & mask;
            while words.table[slot].flags & FLAG_OCCUPIED != 0 {
                slot = (slot + 1) & mask;
            }
            words.table[slot] = CacheEntry { flags: FLAG_OCCUPIED, hash, advance: i as f64, ..Default::default() };
            words.count += 1;
        }
        assert_eq!(words.table.len(), 8192);
        let mask = words.table.len() - 1;
        for i in 0..5000 {
            let hash = WordMeasureCache::hash_key(1, false, &[i as u16]);
            let mut slot = hash as usize & mask;
            let found = (0..words.table.len()).find_map(|_| {
                let entry = words.table[slot];
                assert_ne!(entry.flags & FLAG_OCCUPIED, 0);
                slot = (slot + 1) & mask;
                (entry.hash == hash).then_some(entry.advance)
            });
            assert_eq!(found, Some(i as f64));
        }
        words.clear();
        words.ensure_capacity();
        assert!(words.table.iter().all(|e| e.flags == 0));
        assert_eq!(words.count, 0);
    }
}
