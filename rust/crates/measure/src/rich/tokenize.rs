//! Tokenization, BiDi level cutting, script-context resolution, and TeX/Liang
//! hyphenation for the unified Rust rich/RTL paragraph measurer (#2406).

use postext_bidi::{AL, R, class_code};
use postext_hyphen::HyphenDict;
use postext_kashida::{JT_C, JT_D, JT_L, JT_R, JT_T, joining_type_of};
use postext_shaping::ShaperRegistry;

use crate::word_measure::{FontSpec, WordMeasureCache};

/// Script context tags matching `ScriptContext` in `measure/script.ts`.
pub const SC_NONE: u8 = 0;
pub const SC_LATN: u8 = 1;
pub const SC_GREK: u8 = 2;
pub const SC_CYRL: u8 = 3;
pub const SC_ARAB: u8 = 4;
pub const SC_HEBR: u8 = 5;
pub const SC_HANI: u8 = 6;

const GLUE: u16 = 0x00A0;

/// Four weight/slant variants, with independent raised and synthetic
/// small-cap bits. Only native callers can supply the extra slots.
pub const NATIVE_FONT_SLOTS: usize = 16;

/// What a further group of [NATIVE_FONT_SLOTS] slots adds to the text
/// around it. The slot of a span is its group times that count plus the
/// slot of its own weight, slant and size.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SlotGroup {
    /// Added after every character, in layout pixels.
    pub letter_spacing: f64,
    /// Added to every word space, in layout pixels.
    pub word_spacing: f64,
    /// As `RichParams::face_reads_script_mask`, for the faces of this group.
    pub reads_script: u8,
}

/// One value per font slot. The first group needs no allocation.
pub(super) struct PerSlot<T>([T; NATIVE_FONT_SLOTS], Vec<T>);
impl<T: Copy> PerSlot<T> {
    pub fn new(unset: T, slots: usize) -> Self {
        Self([unset; NATIVE_FONT_SLOTS], vec![unset; slots.saturating_sub(NATIVE_FONT_SLOTS)])
    }
    pub fn at(&mut self, slot: usize) -> Option<&mut T> {
        if slot < NATIVE_FONT_SLOTS { self.0.get_mut(slot) } else { self.1.get_mut(slot - NATIVE_FONT_SLOTS) }
    }
}

/// One input span: UTF-16 slice `[start..start+len]` in `plain_text`.
#[derive(Clone, Copy)]
pub struct SpanIn {
    pub start: u32,
    pub len: u32,
    pub bold: bool,
    pub italic: bool,
    pub font_slot: u8,
}

/// Break point inside a word token (matching `RichBreakPoint`).
#[derive(Clone, Copy)]
pub struct BreakPoint {
    pub char_index: u32,
    pub width_before: f64,
    pub bare: bool,
    pub rest_shift: f64,
    pub has_rest_shift: bool,
    /// Width of the raised dot whose place the hyphen takes.
    pub dot: f64,
}

/// Whether a syllable break after these units falls inside a Catalan `l·l`.
/// The line then ends in `l-`: its hyphen replaces the dot.
pub fn ends_in_geminate(units: &[u16]) -> bool {
    matches!(units, [.., 0x6c | 0x4c, 0xb7])
}

/// Token produced by `tokenize_spans` (zero heap string allocation: references
/// `plain_text[start..start+len]`).
#[derive(Clone, Copy)]
pub struct Token {
    pub start: u32,
    pub len: u32,
    pub bold: bool,
    pub italic: bool,
    pub font_slot: u8,
    pub is_space: bool,
    pub width: f64,
    pub hyphen_width: f64,
    pub bp_start: u32,
    pub bp_count: u16,
    pub kashida: f64,
    pub script_context: u8,
    pub script_rtl: bool,
    pub own_pieces: bool,
    pub own_spacing: f64,
}

/// Whether `c` is a breaking whitespace code unit (`isBreakingSpaceCode` in `spaces.ts`).
#[inline]
pub fn is_breaking_space_u16(c: u16) -> bool {
    if c == 0x20 {
        return true;
    }
    if c > 0x20 {
        if !(0x1680..0x3000).contains(&c) {
            return false;
        }
        return c == 0x1680
            || ((0x2000..=0x200A).contains(&c) && c != 0x2007)
            || c == 0x2028
            || c == 0x2029
            || c == 0x205F;
    }
    (0x09..=0x0D).contains(&c)
}

/// Whether `text` is a character space run (`isCharacterSpaceRun` in `spaces.ts`).
#[inline]
pub fn is_character_space_run(text: &[u16]) -> bool {
    !text.iter().any(|&c| c == 0x20 || (0x09..=0x0D).contains(&c))
}

/// Whether `text` holds any RTL letter or explicit bidi control (`needsBidi` in `bidi/chars.ts`).
#[inline]
pub fn needs_bidi_u16(text: &[u16]) -> bool {
    for (i, &c) in text.iter().enumerate() {
        if c < 0x0590 {
            continue;
        }
        if (0xd800..=0xdbff).contains(&c)
            && let Some(Ok(ch)) = char::decode_utf16(text[i..].iter().copied()).next()
            && matches!(class_code(u32::from(ch)), R | AL)
        {
            return true;
        }
        if (0x0590..=0x08FF).contains(&c)
            || (0xFB1D..=0xFDFF).contains(&c)
            || (0xFE70..=0xFEFF).contains(&c)
            || matches!(c, 0x200F | 0x202B | 0x202E | 0x2067 | 0x2068)
        {
            let cls = class_code(u32::from(c));
            if matches!(cls, R | AL | 16 | 17 | 20 | 21) {
                return true;
            }
        }
    }
    false
}

/// Whether separating the first scalar from the next nontransparent
/// scalar would break a cursive connection. Two join controls alone
/// do not constitute a pair of connected letters.
pub fn joins_next(text: &str) -> bool {
    let mut chars = text.chars();
    let Some(c) = chars.next() else {
        return false;
    };
    let a = joining_type_of(u32::from(c));
    if !matches!(a, JT_D | JT_L | JT_C) {
        return false;
    }
    let Some(b) = chars.map(|c| joining_type_of(u32::from(c))).find(|&j| j != JT_T) else {
        return false;
    };
    matches!(b, JT_D | JT_R | JT_C) && !(a == JT_C && b == JT_C)
}

/// Whether a scalar has dual, left or right joining behavior.
/// Count only letters when deciding if paragraph tracking is appropriate.
#[inline]
pub fn joins_letters(c: char) -> bool {
    matches!(joining_type_of(u32::from(c)), JT_D | JT_R | JT_L)
}

/// Fast BMP check matching `joiningScriptIn` in `measure/rtl/joining.ts`.
#[inline]
pub fn joining_script_in(text: &[u16]) -> bool {
    for &c in text {
        if c < 0x0620 {
            continue;
        }
        if c <= 0x064A {
            if c >= 0x0622 && c != 0x0640 {
                return true;
            }
            if matches!(joining_type_of(u32::from(c)), JT_D | JT_R | JT_L) {
                return true;
            }
            continue;
        }
        if (c <= 0x08C8 || (0x1807..=0x18AA).contains(&c) || (0xA840..=0xA872).contains(&c))
            && matches!(joining_type_of(u32::from(c)), JT_D | JT_R | JT_L)
        {
            return true;
        }
    }
    false
}

#[inline]
fn joins_in_word(cp: u32) -> bool {
    matches!(joining_type_of(cp), JT_D | JT_R | JT_L | JT_C | JT_T)
}

/// Exact match to `insideJoiningWord` in `measure/rtl/joining.ts`.
#[inline]
pub fn inside_joining_word(text: &[u16], idx: usize) -> bool {
    if idx == 0 || idx >= text.len() {
        return false;
    }
    let next = text[idx];
    if (0xDC00..=0xDFFF).contains(&next) {
        return true;
    }
    if next < 0x0600 && text[idx - 1] < 0x0600 {
        return false;
    }
    let next_type = joining_type_of(u32::from(next));
    if next_type == JT_T {
        return joining_script_in(&text[..idx]);
    }
    let mut k = idx - 1;
    while k > 0 && joining_type_of(u32::from(text[k])) == JT_T {
        k -= 1;
    }
    let prev = u32::from(text[k]);
    joins_in_word(prev) && joining_type_of(prev) != JT_T && joins_in_word(u32::from(next))
}

/// Fast grapheme count matching `graphemeCount` in `measure/graphemes.ts` for
/// simple BMP text (no combining marks, joiners, variation selectors, Hangul jamo,
/// surrogates, or CRLF). Returns `None` if complex segmentation is needed.
#[inline]
pub fn simple_grapheme_count(text: &[u16]) -> Option<usize> {
    let n = text.len();
    for i in 0..n {
        let c = text[i];
        if c < 0x0300 {
            if c == 0x0D && i + 1 < n && text[i + 1] == 0x0A {
                return None;
            }
            continue;
        }
        if (0x0300..=0x036F).contains(&c)
            || c == 0x200D
            || (0xFE00..=0xFE0F).contains(&c)
            || (0x1100..=0x11FF).contains(&c)
            || (0xD800..=0xDFFF).contains(&c)
            || (0x0610..=0x061A).contains(&c)
            || (0x064B..=0x065F).contains(&c)
            || c == 0x0670
            || (0x06D6..=0x06ED).contains(&c)
            || (0x08CA..=0x08FF).contains(&c)
            || (0x0483..=0x0489).contains(&c)
            || (0x0591..=0x05C7).contains(&c)
            || (0x20D0..=0x20F0).contains(&c)
        {
            return None;
        }
    }
    Some(n)
}

/// Whether `c` is a BMP letter (`\p{L}`) in our supported Latin/Greek/Cyrillic/Hebrew/Arabic ranges.
#[inline]
fn is_letter_bmp(c: u16) -> bool {
    (0x0041..=0x005A).contains(&c)
        || (0x0061..=0x007A).contains(&c)
        || matches!(c, 0x00AA | 0x00B5 | 0x00BA)
        || (0x00C0..=0x00D6).contains(&c)
        || (0x00D8..=0x00F6).contains(&c)
        || (0x00F8..=0x02C1).contains(&c)
        || (0x0370..=0x03FF).contains(&c)
        || (0x0400..=0x052F).contains(&c)
        || (0x05D0..=0x05EA).contains(&c)
        || (0x0620..=0x064A).contains(&c)
        || (0x066E..=0x066F).contains(&c)
        || (0x0671..=0x06D3).contains(&c)
        || (0x1E00..=0x1EFF).contains(&c)
}

mod context;
pub use context::{
    HAN_MARKS, ScriptResolver, doubled_cuts, is_letterless_u16, piece_script_u16, resolve_script_context,
    word_piece_script_u16,
};

/// Measures a letterless word in `script` (`scriptTextWidth` in `measure/script.ts`).
pub fn measure_script_text_width(
    reg: &mut ShaperRegistry,
    cache: &mut WordMeasureCache,
    font: &FontSpec,
    word: &[u16],
    script: u8,
    rtl: bool,
    scratch: &mut Vec<u16>,
) -> Option<f64> {
    if word.is_empty() {
        return Some(0.0);
    }
    if script == SC_HANI && !rtl {
        return cache.measure(reg, font, word, false, false).map(|m| m.advance);
    }
    let (lead, trail): (Option<u16>, Option<u16>) = if rtl {
        match script {
            SC_ARAB => (Some(0x0628), None),
            SC_HEBR => (Some(0x05D0), None),
            _ => (None, Some(after_mark(script))),
        }
    } else {
        (None, Some(after_mark(script)))
    };

    // Measure `lead + trail` (2 code units).
    scratch.clear();
    if let Some(ch) = lead {
        scratch.push(ch);
        scratch.push(GLUE);
    }
    if let Some(ch) = trail {
        scratch.push(GLUE);
        scratch.push(ch);
    }
    let mark_w = cache.measure(reg, font, scratch, rtl, false)?.advance;

    // Measure `lead + word + trail`.
    scratch.clear();
    if let Some(ch) = lead {
        scratch.push(ch);
        scratch.push(GLUE);
    }
    scratch.extend_from_slice(word);
    if let Some(ch) = trail {
        scratch.push(GLUE);
        scratch.push(ch);
    }
    let full_w = cache.measure(reg, font, scratch, rtl, false)?.advance;
    Some((full_w - mark_w).max(0.0))
}

#[inline]
fn after_mark(script: u8) -> u16 {
    match script {
        SC_LATN => b'n' as u16,
        SC_GREK => 0x03BD,
        SC_CYRL => 0x043D,
        SC_ARAB => 0x060E,
        SC_HEBR => 0xFB29,
        SC_HANI => 0x4E00,
        _ => b'n' as u16,
    }
}

/// Whether `c` is matched by `LEGACY_WORD_RE` in `hyphenation/liang.ts` (case-insensitive).
#[inline]
fn is_legacy_word_char(c: u16) -> bool {
    let lc = lowercase_bmp_1to1(c);
    (0x0061..=0x007A).contains(&lc)
        || (0x0030..=0x0039).contains(&lc)
        || matches!(lc, 0x0027 | 0x005F | 0x00AD | 0x200D | 0x2019)
        || (0x00DF..=0x00EF).contains(&lc)
        || (0x00F1..=0x00F6).contains(&lc)
        || (0x00F8..=0x00FD).contains(&lc)
}

#[inline]
fn lowercase_bmp_1to1(c: u16) -> u16 {
    if (0x0041..=0x005A).contains(&c) || (0x00C0..=0x00D6).contains(&c) || (0x00D8..=0x00DE).contains(&c) {
        c + 0x20
    } else {
        c
    }
}

/// Quick check matching `mayBeUrlLike` in `tokenize.ts` (`http(s)://`, `ftp://`, `www.`, `10.xxxx/`).
#[inline]
fn may_be_url_like(w: &[u16]) -> bool {
    if w.len() < 5 {
        return false;
    }
    let c0 = w[0];
    if !matches!(c0, 0x68 | 0x48 | 0x66 | 0x46 | 0x77 | 0x57 | 0x31 | 0xAD) {
        return false;
    }
    let lo = |c: u16| if (0x41..=0x5A).contains(&c) { c + 32 } else { c };
    if w.len() >= 7
        && lo(w[0]) == b'h' as u16
        && lo(w[1]) == b't' as u16
        && lo(w[2]) == b't' as u16
        && lo(w[3]) == b'p' as u16
        && ((w[4] == b':' as u16 && w[5] == b'/' as u16 && w[6] == b'/' as u16)
            || (w.len() >= 8
                && lo(w[4]) == b's' as u16
                && w[5] == b':' as u16
                && w[6] == b'/' as u16
                && w[7] == b'/' as u16))
    {
        return true;
    }
    if w.len() >= 6
        && lo(w[0]) == b'f' as u16
        && lo(w[1]) == b't' as u16
        && lo(w[2]) == b'p' as u16
        && w[3] == b':' as u16
        && w[4] == b'/' as u16
        && w[5] == b'/' as u16
    {
        return true;
    }
    if lo(w[0]) == b'w' as u16 && lo(w[1]) == b'w' as u16 && lo(w[2]) == b'w' as u16 && w[3] == b'.' as u16 {
        return true;
    }
    if w[0] == b'1' as u16 && w[1] == b'0' as u16 && w[2] == b'.' as u16 {
        let mut k = 3;
        while k < w.len() && (b'0' as u16..=b'9' as u16).contains(&w[k]) {
            k += 1;
        }
        if k >= 7 && k < w.len() && w[k] == b'/' as u16 {
            return true;
        }
    }
    false
}

/// Reusable tokenization & hyphenation scratch.
#[derive(Default)]
pub struct TokenizeScratch {
    pub tokens: Vec<Token>,
    pub bps: Vec<BreakPoint>,
    pub(super) keep_space_runs: bool,
    /// Synthetic capitals can split a word right on a dictionary cut.
    pub(super) small_caps: u8,
    padded: Vec<u16>,
    hy_points: Vec<u8>,
    hy_breaks: Vec<u16>,
    word_bps: Vec<(u32, bool)>,
    piece_scripts: Vec<u8>,
    mark_buf: Vec<u16>,
    parts: Vec<(usize, usize, bool)>,
}

impl TokenizeScratch {
    // Words without breaks and insensitive faces need no entries.
    // Key mixed words by their first break to keep public Token
    // and BreakPoint compatible with readers of the host API.
    pub(super) fn initial(&self, token: &Token) -> u8 {
        if token.bp_count == 0 {
            return SC_NONE;
        }
        self.piece_scripts.get(token.bp_start as usize).copied().unwrap_or(SC_NONE)
    }

    pub(super) fn part_script(&self, text: &[u16], token: &Token, from: u32, to: u32) -> u8 {
        let initial = self.initial(token);
        if initial == SC_NONE {
            return token.script_context;
        }
        let word = &text[token.start as usize..(token.start + token.len) as usize];
        piece_script_u16(word, from as usize..to as usize, initial)
    }
}

/// Configuration for `tokenize_spans`.
pub struct TokenizeConfig<'a> {
    pub fonts: &'a [FontSpec<'a>],
    pub face_reads_script_mask: u8,
    pub should_hyphenate: bool,
    pub hyphen_dict: Option<&'a HyphenDict>,
    pub hyphen_left_min: usize,
    pub hyphen_right_min: usize,
    pub hyphen_min_word_len: usize,
    pub letter_spacing_px: f64,
    pub word_spacing_px: f64,
    pub script_context_enabled: bool,
    pub has_measure_lang: bool,
    pub own_pieces: bool,
    pub fallback_script: u8,
    pub slash_breaks: bool,
    pub bidi_levels: Option<&'a [u8]>,
    pub bidi_uniform: bool,
}

/// Tokenizes and measures all spans of a standard rich/RTL paragraph.
/// Returns `false` if any construct requires the JS fallback path.
pub fn tokenize_spans(
    reg: &mut ShaperRegistry,
    cache: &mut WordMeasureCache,
    text: &[u16],
    spans: &[SpanIn],
    cfg: &TokenizeConfig<'_>,
    sc: &mut TokenizeScratch,
    supplied: Option<super::NativeBreaks<'_>>,
) -> bool {
    tokenize_prepared(
        reg,
        cache,
        text,
        spans,
        cfg,
        sc,
        supplied.map(|breaks| {
            (
                super::NativeLayout {
                    paragraph: super::NativeParagraph { breaks, words: &[], retain_spaces: false, groups: &[] },
                    boundaries: &[],
                    inline: &[],
                },
                super::BreakClasses::default(),
            )
        }),
    )
}

pub(super) fn tokenize_prepared(
    reg: &mut ShaperRegistry,
    cache: &mut WordMeasureCache,
    text: &[u16],
    spans: &[SpanIn],
    cfg: &TokenizeConfig<'_>,
    sc: &mut TokenizeScratch,
    prepared: Option<(super::NativeLayout<'_>, super::BreakClasses<'_>)>,
) -> bool {
    let (layout, classes) = match prepared {
        Some((layout, classes)) => (Some(layout), classes),
        None => (None, super::BreakClasses::default()),
    };
    let mut contexts = ScriptResolver::new(text, cfg.fallback_script);
    let native = layout.map(|l| l.paragraph);
    let mut boxes = super::Boxes(layout.map_or(&[][..], |l| l.inline));
    let supplied = native.map(|n| n.breaks);
    let mut consumed = 0;
    sc.tokens.clear();
    sc.bps.clear();
    sc.piece_scripts.clear();

    // The host entry has a smaller set of rules. Native callers have
    // already projected breaks, language overrides and discretionary marks.
    if supplied.is_none() {
        // Quick reject characters handled exclusively on the TS path:
        // soft hyphens (U+00AD), zero-width spaces (U+200B), Catalan middle dot (U+00B7),
        // or non-ASCII characters above U+00FF when hyphenation is active (e.g. Greek/extended
        // chars that might need Unicode lowercase outside Latin-1).
        for &c in text {
            if c == 0x00AD || c == 0x200B || c == 0x00B7 {
                return false;
            }
            if cfg.should_hyphenate
                && c > 0x00FF
                && !matches!(c, 0x2013 | 0x2014 | 0x2018 | 0x2019 | 0x201C | 0x201D | 0x2026)
            {
                return false;
            }
        }
    }
    let groups = native.map_or(&[][..], |n| n.groups);
    let slots = if native.is_some() { NATIVE_FONT_SLOTS * (groups.len() + 1) } else { 4 };
    let mut span_space_w = PerSlot::new(-1.0_f64, slots);
    let mut span_hyphen_w = PerSlot::new(-1.0_f64, slots);
    let space_u16 = [0x0020_u16];
    let hyphen_u16 = [0x002D_u16];

    for span in spans {
        let s_start = span.start as usize;
        let s_len = span.len as usize;
        if s_len == 0 {
            continue;
        }
        if s_start > text.len() || s_len > text.len() - s_start || usize::from(span.font_slot) >= slots {
            return false;
        }
        let s_end = s_start + s_len;
        let font_idx = usize::from(span.font_slot);
        let Some(font) = cfg.fonts.get(font_idx) else {
            return false;
        };
        if boxes.0.first().is_some_and(|w| w.start == span.start) {
            if !boxes.take(text, span, &mut sc.tokens) {
                return false;
            }
            continue;
        }
        let group = (font_idx / NATIVE_FONT_SLOTS).checked_sub(1).map(|i| groups[i]);
        let letter_spacing_px = cfg.letter_spacing_px + group.map_or(0., |g| g.letter_spacing);
        let word_spacing_px = cfg.word_spacing_px + group.map_or(0., |g| g.word_spacing);
        let reads_script = group.map_or(cfg.face_reads_script_mask, |g| g.reads_script);
        let span_reads_script = cfg.script_context_enabled && ((reads_script >> (font_idx & 7)) & 1) != 0;
        let Some(space_w) = span_space_w.at(font_idx) else { return false };
        let Some(hyphen_base) = span_hyphen_w.at(font_idx) else { return false };
        let span_needs_context =
            cfg.script_context_enabled && (span_reads_script || (cfg.bidi_levels.is_some() && cfg.has_measure_lang));

        // Split span into breaking-space runs and word runs, cutting non-spaces at BiDi level changes.
        sc.parts.clear();
        let mut i = s_start;
        while i < s_end {
            let run_start = i;
            let is_sp = is_breaking_space_u16(text[i]);
            i += 1;
            while i < s_end && is_breaking_space_u16(text[i]) == is_sp {
                i += 1;
            }
            // A plain line retains an em space with its preceding word.
            // Include the pair in shaping even when the face kerns spaces.
            if !is_sp
                && i < s_end
                && text[i] == 0x2003
                && native.is_some_and(|p| p.retain_spaces && p.breaks.fixed.binary_search(&(i as u32)).is_ok())
            {
                while i < s_end && text[i] == 0x2003 {
                    i += 1;
                }
            }
            if is_sp || cfg.bidi_uniform {
                sc.parts.push((run_start, i, is_sp));
            } else if let Some(levels) = cfg.bidi_levels {
                let mut piece_start = run_start;
                for k in (run_start + 1)..i {
                    if levels[k] == levels[k - 1] || inside_joining_word(&text[run_start..i], k - run_start) {
                        continue;
                    }
                    if (0xDC00..=0xDFFF).contains(&text[k]) {
                        continue;
                    }
                    sc.parts.push((piece_start, k, false));
                    piece_start = k;
                }
                sc.parts.push((piece_start, i, false));
            } else {
                sc.parts.push((run_start, i, false));
            }
        }

        if cfg.fallback_script & HAN_MARKS != 0 && span_reads_script {
            for i in (0..sc.parts.len()).rev() {
                let (from, to, space) = sc.parts[i];
                let cuts = if space { vec![] } else { doubled_cuts(&text[from..to]) };
                for cut in cuts.into_iter().rev() {
                    let end = std::mem::replace(&mut sc.parts[i].1, from + cut);
                    sc.parts.insert(i + 1, (from + cut, end, false));
                }
            }
        }

        for pi in 0..sc.parts.len() {
            let (p_start, p_end, is_sp) = sc.parts[pi];
            let part = &text[p_start..p_end];

            // A replacement token owns its width. Asking the selected
            // face for the private-use placeholder would report .notdef
            // and force even a simple Latin paragraph onto the fallback.
            if let Some(native) = supplied
                && let Ok(i) = native.objects.binary_search_by_key(&(p_start as u32), |(u, _)| *u)
            {
                let width = native.objects[i].1;
                if part.len() != 1 || !width.is_finite() || width < 0. {
                    return false;
                }
                sc.tokens.push(Token {
                    start: p_start as u32,
                    len: 1,
                    bold: span.bold,
                    italic: span.italic,
                    font_slot: span.font_slot,
                    is_space: false,
                    width,
                    hyphen_width: 0.,
                    bp_start: 0,
                    bp_count: 0,
                    kashida: 0.,
                    script_context: SC_NONE,
                    script_rtl: false,
                    own_pieces: false,
                    own_spacing: 0.,
                });
                continue;
            }

            if is_sp && !supplied.is_some_and(|n| n.fixed.binary_search(&(p_start as u32)).is_ok()) {
                let mut w = if part[0] == 0x20
                    && (part.len() == 1 && letter_spacing_px == 0.
                        || sc.keep_space_runs && part.iter().all(|&u| u == 0x20))
                {
                    if *space_w < 0.0 {
                        let Some(m) = cache.measure(reg, font, &space_u16, false, false) else {
                            return false;
                        };
                        *space_w = m.advance;
                    }
                    // A standalone formatted line keeps an authored run
                    // as one glue. Tracking applies per space and word
                    // spacing applies once to the complete run.
                    (*space_w + letter_spacing_px) * part.len() as f64
                } else {
                    let Some(m) = cache.measure(reg, font, part, false, false) else {
                        return false;
                    };
                    let tr = if letter_spacing_px == 0.0 {
                        0.0
                    } else {
                        let Some(gc) = simple_grapheme_count(part) else {
                            return false;
                        };
                        letter_spacing_px * (gc as f64)
                    };
                    m.advance + tr
                };
                if word_spacing_px != 0.0 {
                    w = (w + word_spacing_px).max(0.0);
                }
                sc.tokens.push(Token {
                    start: p_start as u32,
                    len: (p_end - p_start) as u32,
                    bold: span.bold,
                    italic: span.italic,
                    font_slot: span.font_slot,
                    is_space: true,
                    width: w,
                    hyphen_width: 0.0,
                    bp_start: 0,
                    bp_count: 0,
                    kashida: 0.0,
                    script_context: SC_NONE,
                    script_rtl: false,
                    own_pieces: false,
                    own_spacing: 0.0,
                });
                continue;
            }

            if supplied.is_none() && may_be_url_like(part) {
                return false;
            }
            if supplied.is_none() && cfg.slash_breaks && part.contains(&(b'/' as u16)) {
                return false;
            }

            // Resolve word script / RTL context.
            let mut word_sc = SC_NONE;
            let mut word_rtl = false;
            let mut has_piece_script = false;
            if span_needs_context {
                let rtl = cfg.bidi_levels.is_some_and(|lv| (lv[p_start] & 1) == 1);
                if !span_reads_script {
                    if rtl && cfg.has_measure_lang {
                        word_rtl = true;
                    }
                } else if !is_letterless_u16(part) {
                    if rtl {
                        word_rtl = true;
                    } else if context::contains_neutral(part) {
                        has_piece_script = true;
                    }
                } else {
                    word_sc = contexts.resolve(p_start, p_end, rtl);
                    word_rtl = rtl;
                }
            }

            let untracked = word_sc == SC_ARAB;
            let joining = joining_script_in(part);
            let word_spacing = if untracked || letter_spacing_px == 0.0 || joining { 0.0 } else { letter_spacing_px };

            // Collect break points (hard hyphens + TeX/Liang dictionary syllables).
            sc.word_bps.clear();
            let part_len = part.len();
            if supplied.is_none() && part_len >= 3 {
                for k in 1..(part_len - 1) {
                    if part[k] == b'-' as u16 && is_letter_bmp(part[k - 1]) && is_letter_bmp(part[k + 1]) {
                        sc.word_bps.push(((k + 1) as u32, true));
                    }
                }
            }
            if let Some(breaks) = supplied.map(|s| s.points) {
                let start = breaks.partition_point(|p| p.at as usize <= p_start);
                for point in &breaks[start..] {
                    let k = point.at as usize;
                    if k >= p_end {
                        break;
                    }
                    if (0xdc00..=0xdfff).contains(&text[k]) {
                        return false;
                    }
                    sc.word_bps.push(((k - p_start) as u32, point.bare));
                }
                if sc.word_bps.len() > u16::MAX as usize {
                    return false;
                }
            } else if cfg.should_hyphenate
                && !joining
                && let Some(dict) = cfg.hyphen_dict
            {
                let mut r_idx = 0;
                while r_idx < part_len {
                    while r_idx < part_len && !is_legacy_word_char(part[r_idx]) {
                        r_idx += 1;
                    }
                    let r_start = r_idx;
                    while r_idx < part_len && is_legacy_word_char(part[r_idx]) {
                        r_idx += 1;
                    }
                    let r_len = r_idx - r_start;
                    if r_len >= cfg.hyphen_min_word_len {
                        sc.padded.clear();
                        sc.padded.reserve(r_len + 2);
                        sc.padded.push(b'_' as u16);
                        for &c in &part[r_start..r_idx] {
                            sc.padded.push(lowercase_bmp_1to1(c));
                        }
                        sc.padded.push(b'_' as u16);
                        let count = dict.hyphenate_padded(
                            &sc.padded,
                            cfg.hyphen_left_min,
                            cfg.hyphen_right_min,
                            &mut sc.hy_points,
                            &mut sc.hy_breaks,
                        );
                        for bi in 0..count {
                            let pos = (r_start + usize::from(sc.hy_breaks[bi])) as u32;
                            if pos > 0 && (pos as usize) < part_len {
                                // Hard hyphen wins over soft hyphen at same position.
                                if !sc.word_bps.iter().any(|&(p, _)| p == pos) {
                                    sc.word_bps.push((pos, false));
                                }
                            }
                        }
                    }
                }
                if sc.word_bps.len() > 1 {
                    sc.word_bps.sort_unstable_by_key(|&(pos, _)| pos);
                }
            }

            // If a word has `wordPieceScript` AND break points, bail to TS to avoid subtle piece script diffs.
            if supplied.is_none() && has_piece_script && !sc.word_bps.is_empty() {
                return false;
            }

            // Measure whole word width.
            let prepared = native.and_then(|n| n.words.get(consumed)).filter(|w| w.start as usize == p_start);
            let base_w = if let Some(word) = prepared {
                if !sc.word_bps.is_empty()
                    || word.len as usize != part.len()
                    || (word.graphemes == 0 && word.width != 0.)
                    || word.graphemes > word.len
                    || !word.width.is_finite()
                    || word.width < 0.
                    || is_sp
                {
                    return false;
                }
                let mut scalars = 0;
                for cp in char::decode_utf16(part.iter().copied()) {
                    if cp.is_err() {
                        return false;
                    }
                    scalars += 1;
                }
                if word.graphemes > scalars {
                    return false;
                }
                consumed += 1;
                word.width
            } else if word_sc != SC_NONE {
                let Some(w) = measure_script_text_width(reg, cache, font, part, word_sc, word_rtl, &mut sc.mark_buf)
                else {
                    return false;
                };
                w
            } else {
                let Some(w) = cache.piece_advance(reg, font, part, word_rtl) else {
                    return false;
                };
                w
            };
            let track_w = if word_spacing == 0.0 || prepared.is_some() {
                0.0
            } else {
                let Some(gc) = classes.graphemes(part, p_start) else {
                    return false;
                };
                word_spacing * (gc as f64)
            };
            let mut whole_w = base_w + track_w;
            let separate = supplied.is_some_and(|s| s.separate_pieces) && !joining && word_sc == SC_NONE;

            let bp_start = sc.bps.len() as u32;
            let mut hyphen_w = 0.0;
            if !sc.word_bps.is_empty() || sc.small_caps != 0 && p_end == s_end && p_end < text.len() {
                if *hyphen_base < 0.0 {
                    // Synthetic small capitals only scale converted letters.
                    // Punctuation uses the corresponding full-size face.
                    let hyphen_font = &cfg.fonts[font_idx & !8];
                    let Some(m) = cache.measure(reg, hyphen_font, &hyphen_u16, false, false) else {
                        return false;
                    };
                    *hyphen_base = m.advance;
                }
                hyphen_w = *hyphen_base + letter_spacing_px;

                let initial = if has_piece_script { word_piece_script_u16(part) } else { SC_NONE };
                if initial != SC_NONE {
                    sc.piece_scripts.resize(bp_start as usize, SC_NONE);
                    sc.piece_scripts.push(initial);
                }
                let mut piece_start = 0;
                let mut piece_total = 0.0;
                for &(char_index, bare) in &sc.word_bps {
                    let head = &part[piece_start..char_index as usize];
                    let head_sc = if initial == SC_NONE {
                        word_sc
                    } else {
                        piece_script_u16(part, piece_start..char_index as usize, initial)
                    };
                    let head_base = if head_sc != SC_NONE {
                        let Some(w) =
                            measure_script_text_width(reg, cache, font, head, head_sc, word_rtl, &mut sc.mark_buf)
                        else {
                            return false;
                        };
                        w
                    } else {
                        let Some(w) = cache.piece_advance(reg, font, head, word_rtl) else {
                            return false;
                        };
                        w
                    };
                    let head_tr = if word_spacing == 0.0 {
                        0.0
                    } else {
                        let Some(gc) = classes.graphemes(head, p_start + piece_start) else {
                            return false;
                        };
                        word_spacing * (gc as f64)
                    };
                    let width_before = piece_total + head_base + head_tr;
                    if separate {
                        piece_start = char_index as usize;
                        piece_total = width_before;
                    }

                    // `ownPieces` rest shift (#770) when shaping in document's own language.
                    let mut rest_shift = 0.0;
                    let mut has_rest_shift = false;
                    if cfg.own_pieces {
                        let tail = &part[char_index as usize..];
                        if supplied.is_none() && tail.len() > 32 {
                            return false;
                        }
                        let tail_sc = if initial == SC_NONE {
                            word_sc
                        } else {
                            piece_script_u16(part, char_index as usize..part.len(), initial)
                        };
                        let tail_base = if tail_sc != SC_NONE {
                            let Some(w) =
                                measure_script_text_width(reg, cache, font, tail, tail_sc, word_rtl, &mut sc.mark_buf)
                            else {
                                return false;
                            };
                            w
                        } else {
                            let Some(w) = cache.piece_advance(reg, font, tail, word_rtl) else {
                                return false;
                            };
                            w
                        };
                        let tail_tr = if word_spacing == 0.0 {
                            0.0
                        } else {
                            let Some(gc) = classes.graphemes(tail, p_start + char_index as usize) else {
                                return false;
                            };
                            word_spacing * (gc as f64)
                        };
                        rest_shift = (tail_base + tail_tr) - (whole_w - width_before);
                        has_rest_shift = true;
                    }

                    let dot = if bare || supplied.is_none() || !ends_in_geminate(head) {
                        0.
                    } else if cfg.own_pieces {
                        let Some(w) = cache.piece_advance(reg, font, &head[..head.len() - 1], word_rtl) else {
                            return false;
                        };
                        (head_base + word_spacing - w).max(0.)
                    } else {
                        let Some(w) = cache.piece_advance(reg, font, &[0xb7], word_rtl) else {
                            return false;
                        };
                        w + word_spacing
                    };
                    sc.bps.push(BreakPoint { char_index, width_before, bare, rest_shift, has_rest_shift, dot });
                }
                if separate {
                    let tail = &part[piece_start..];
                    let Some(w) = cache.piece_advance(reg, font, tail, word_rtl) else {
                        return false;
                    };
                    whole_w = piece_total + w;
                    if word_spacing != 0.0 {
                        let Some(gc) = classes.graphemes(tail, p_start + piece_start) else {
                            return false;
                        };
                        whole_w += word_spacing * (gc as f64);
                    }
                }
            }
            let bp_count = (sc.bps.len() as u32 - bp_start) as u16;

            sc.tokens.push(Token {
                start: p_start as u32,
                len: (p_end - p_start) as u32,
                bold: span.bold,
                italic: span.italic,
                font_slot: span.font_slot,
                is_space: false,
                width: whole_w,
                hyphen_width: hyphen_w,
                bp_start,
                bp_count,
                kashida: 0.0,
                script_context: word_sc,
                script_rtl: word_rtl,
                own_pieces: cfg.own_pieces && bp_count > 0,
                own_spacing: word_spacing,
            });
        }
    }

    // If multi-span paragraph has adjacent joining-script runs, bail to TS for `joinStyledRuns`.
    if spans.len() > 1 && sc.tokens.len() > 1 {
        for i in 0..(sc.tokens.len() - 1) {
            let a = sc.tokens[i];
            let b = sc.tokens[i + 1];
            if !a.is_space && !b.is_space && a.len > 0 && b.len > 0 {
                let a_last = text[(a.start + a.len - 1) as usize];
                let b_first = text[b.start as usize];
                if a_last >= 0x0600 || b_first >= 0x0600 {
                    // Check if joining across the boundary.
                    sc.mark_buf.clear();
                    sc.mark_buf.extend_from_slice(&text[a.start as usize..(a.start + a.len) as usize]);
                    let split_at = sc.mark_buf.len();
                    sc.mark_buf.extend_from_slice(&text[b.start as usize..(b.start + b.len) as usize]);
                    if inside_joining_word(&sc.mark_buf, split_at) {
                        return false;
                    }
                }
            }
        }
    }

    if !boxes.0.is_empty() || native.is_some_and(|n| consumed != n.words.len()) {
        return false;
    }
    // Character-space runs at paragraph edges stay as text (#1805).
    if let Some(first) = sc.tokens.first_mut()
        && first.is_space
        && is_character_space_run(&text[first.start as usize..(first.start + first.len) as usize])
    {
        first.is_space = false;
    }
    if let Some(last) = sc.tokens.last_mut()
        && last.is_space
        && is_character_space_run(&text[last.start as usize..(last.start + last.len) as usize])
    {
        last.is_space = false;
    }

    true
}

#[cfg(test)]
mod context_tests {
    use super::*;
    fn context(left: &str, right: &str, odd: bool) -> u8 {
        let start = left.encode_utf16().count();
        let text = format!("{left}4.0{right}").encode_utf16().collect::<Vec<_>>();
        let got = resolve_script_context(&text, start, start + 3, odd, SC_LATN);
        assert!(is_letterless_u16(&text[start..start + 3]));
        got
    }

    #[test]
    fn an_unhandled_letter_intercepts_the_context_in_both_directions() {
        for word in ["नदी", "河", "𐐀", "Գիրք", "ก"] {
            assert_eq!(context(word, "Greek", false), SC_NONE, "{word}");
            assert_eq!(context("", word, false), SC_NONE, "{word}");
            assert!(!is_letterless_u16(&word.encode_utf16().collect::<Vec<_>>()));
        }
        assert_eq!(context("CC 🔖", " الآن", false), SC_LATN);
        assert_eq!(context("CC 🔖", " الآن", true), SC_ARAB);
        assert_eq!(context("كتاب ܟ", "", true), SC_NONE);
        assert_eq!(context("Γ", "", true), SC_NONE);
        assert_eq!(context("", "", false), SC_LATN);
        assert_eq!(context("ـ", "ν", false), SC_GREK);
        assert_eq!(context("\u{301}", "к", false), SC_CYRL);
        assert_eq!(context("ع", "ב", false), SC_ARAB);
        assert_eq!(context("A", "ב", true), SC_HEBR);
    }

    #[test]
    fn a_supplementary_rtl_letter_also_starts_bidi_resolution() {
        let text = "𞸀".encode_utf16().collect::<Vec<_>>();
        assert!(needs_bidi_u16(&text));
        assert_eq!(context("CC 𞸀 ", "", false), SC_ARAB);
        assert_eq!(context("", "𞸀", true), SC_ARAB);
        assert!(!needs_bidi_u16(&"🔖".encode_utf16().collect::<Vec<_>>()));
        assert!(!needs_bidi_u16(&[0xd800]));
        assert!(!needs_bidi_u16(&[0xdc00]));
    }
}
