//! CJK unit construction, Japanese vertical mark pairing, shared-mark context
//! routing (including 破折号 dash rules), punctuation preparation, Han–Latin
//! autospace, and JLReq question-mark spacing (#2406 Phase 3B).

use crate::word_measure::{FontSpec, WordMeasureCache};
use postext_shaping::ShaperRegistry;

use super::classes::{
    CjkClass, CjkRegion, cjk_class_of, is_breaking_space_code, is_cjk_here, is_kanji_digit, is_latin_spacing_han,
    is_pairable_code, is_question_mark, is_shared_mark_code, is_upright_mark_pair_u16, is_vertical_cell,
    measure_vertical_western_run, vertical_cell_ems,
};
use super::punct::{CjkCompositionCfg, CjkPunctWidth, PunctBox, carry_stop_blank, compress_pair};
use super::spacing::{Edge, LabelSpacing, western_edge, western_letter};

/// Shared-mark routing mode matching `MarkRouting` in `prepareUnits.ts`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum CjkRouteMode {
    None = 0,
    Chinese = 1,
    Dashes = 2,
}

impl CjkRouteMode {
    #[inline]
    pub fn from_u32(v: u32) -> Self {
        match v {
            1 => Self::Chinese,
            2 => Self::Dashes,
            _ => Self::None,
        }
    }
}

/// Staged input span for CJK composition.
#[derive(Clone, Copy, Debug)]
pub struct CjkSpanIn {
    pub start: u32,
    pub len: u32,
    pub font_slot: u8,
    pub bold: bool,
    pub italic: bool,
    pub caption_label: bool,
    pub inserted: bool,
    /// `0 = none`, `1 = tcy (combineUpright)`, `2 = upright`, `3 = sideways`.
    pub orient: u8,
    pub style_key: u32,
}

/// A stretch of text that is neither Han nor Latin for its neighbours: a
/// raised or lowered figure, a note call or the label of a reference.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Apart {
    /// First UTF-16 unit.
    pub start: u32,
    /// End, exclusive.
    pub end: u32,
    /// Its words cannot be divided.
    pub whole: bool,
    /// A call in the gap over the line, which has no advance of its own.
    pub over: bool,
}

/// Pre-computed dash ink metrics for one font slot (lazily populated by JS only
/// when the paragraph contains `—` or `―`, cached per font for the whole book).
#[derive(Clone, Copy, Debug, Default)]
pub struct CjkDashMetrics {
    pub em: f64,
    pub central_baseline: f64,
    // U+2014 (—)
    pub em_has_ink: bool,
    pub em_ink_start: f64,
    pub em_ink_end: f64,
    pub em_has_box: bool,
    pub em_box_ascent: f64,
    pub em_box_descent: f64,
    // U+2015 (―)
    pub bar_has_ink: bool,
    pub bar_ink_start: f64,
    pub bar_ink_end: f64,
    pub bar_has_box: bool,
    pub bar_box_ascent: f64,
    pub bar_box_descent: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum UnitKind {
    Text = 0,
    Space = 1,
}

pub const UFLAG_FIRST_CJK: u32 = 1 << 0;
pub const UFLAG_LAST_CJK: u32 = 1 << 1;
pub const UFLAG_GLUE_BEFORE: u32 = 1 << 2;
pub const UFLAG_ZWSP_BEFORE: u32 = 1 << 3;
pub const UFLAG_RUN: u32 = 1 << 4;
pub const UFLAG_AUTO: u32 = 1 << 5;
pub const UFLAG_AKI: u32 = 1 << 6;
pub const UFLAG_SOLID: u32 = 1 << 7;
pub const UFLAG_CELL_START: u32 = 1 << 8;
pub const UFLAG_CELL_END: u32 = 1 << 9;
pub const UFLAG_HAS_PLACE: u32 = 1 << 10;
pub const UFLAG_HAS_SCALE: u32 = 1 << 11;
pub const UFLAG_HAS_SHIFT: u32 = 1 << 12;
pub const UFLAG_URL: u32 = 1 << 13;
/// An inline box owns its full advance, even on a justified line.
pub(super) const UFLAG_ATOMIC: u32 = 1 << 14;
/// A base with separately shaped reading ink. The two spare placement
/// slots hold the additional advance required at the line edges.
pub(super) const UFLAG_RUBY: u32 = 1 << 15;

/// Text that takes no part in the Han–Latin space of its neighbours.
pub(super) const UFLAG_APART: u32 = 1 << 16;
/// A word of a note call or a reference label, set as one object.
pub(super) const UFLAG_OBJECT: u32 = 1 << 17;
/// A character of a note folded into two rows, and the first one of a note.
pub(super) const UFLAG_NOTE: u32 = 1 << 18;
pub(super) const UFLAG_NOTE_START: u32 = 1 << 19;
/// A word space inside a note. It opens neither a line nor a row.
pub(super) const UFLAG_NOTE_SPACE: u32 = 1 << 20;
/// It may not open the lower row, or close the upper row.
pub(super) const UFLAG_ROW_START: u32 = 1 << 21;
pub(super) const UFLAG_ROW_END: u32 = 1 << 22;
/// The part of a note on one line, both rows together.
pub(super) const UFLAG_FOLD: u32 = 1 << 23;
/// A character with kanbun marks. `full_width` holds the advance they add.
pub(super) const UFLAG_KUNTEN: u32 = 1 << 24;
/// A note call that stands over the character before it.
pub(super) const UFLAG_OVER: u32 = 1 << 25;
/// A fitted part cannot request word division again. Unlike an inline
/// object, it can still open a justified gap before a following cell.
pub(super) const UFLAG_DIVIDED: u32 = 1 << 26;

pub const ORIENT_NONE: u8 = 0;
pub const ORIENT_TCY: u8 = 1;
pub const ORIENT_UPRIGHT: u8 = 2;
pub const ORIENT_SIDEWAYS: u8 = 3;

/// Compact inline unit stored in a reused `Vec<CjkUnit>` arena.
/// Zero heap allocations per character!
#[derive(Clone, Copy, Debug)]
pub struct CjkUnit {
    pub kind: UnitKind,
    pub text_start: u32,
    pub text_len: u32,
    pub width: f64,
    pub full_width: f64,
    pub graphemes: u32,
    pub first: CjkClass,
    pub last: CjkClass,
    pub font_slot: u8,
    pub orient: u8,
    pub span_idx: u32,
    pub style_key: u32,
    pub flags: u32,
    pub place: [f64; 2],
    pub scale: f64,
    pub shift: f64,
    pub punct: PunctBox,
}

impl CjkUnit {
    #[inline]
    pub fn flag(&self, bit: u32) -> bool {
        (self.flags & bit) != 0
    }

    #[inline]
    pub fn slice<'a>(&self, text: &'a [u16]) -> &'a [u16] {
        let s = self.text_start as usize;
        &text[s..s + self.text_len as usize]
    }

    #[inline]
    pub fn first_cp(&self, text: &[u16]) -> Option<u16> {
        if self.text_len == 0 { None } else { Some(text[self.text_start as usize]) }
    }

    #[inline]
    pub fn last_cp(&self, text: &[u16]) -> Option<u16> {
        if self.text_len == 0 { None } else { Some(text[(self.text_start + self.text_len - 1) as usize]) }
    }
}

/// Exact match to `URL_LIKE_RE = /^(?:(?:https?|ftp):\/\/|www\.|10\.\d{4,}\/)\S+$/i`.
fn is_url_like(slice: &[u16]) -> bool {
    let n = slice.len();
    if n < 5 {
        return false;
    }
    // Check no whitespace inside (matching `\S+$`).
    for &c in slice {
        if is_breaking_space_code(c) || matches!(c, 0x00A0 | 0x2007 | 0x202F | 0x3000 | 0xFEFF) {
            return false;
        }
    }
    let eq_ci = |s: &[u16], pat: &[u8]| -> bool {
        if s.len() < pat.len() {
            return false;
        }
        for i in 0..pat.len() {
            let c = s[i];
            if c > 0x7F || (c as u8).to_ascii_lowercase() != pat[i] {
                return false;
            }
        }
        true
    };
    if eq_ci(slice, b"http://") && n > 7 {
        return true;
    }
    if eq_ci(slice, b"https://") && n > 8 {
        return true;
    }
    if eq_ci(slice, b"ftp://") && n > 6 {
        return true;
    }
    if eq_ci(slice, b"www.") && n > 4 {
        return true;
    }
    if eq_ci(slice, b"10.") && n > 8 {
        let mut i = 3;
        while i < n && (0x30..=0x39).contains(&slice[i]) {
            i += 1;
        }
        if i - 3 >= 4 && i + 1 < n && slice[i] == b'/' as u16 {
            return true;
        }
    }
    false
}

#[inline]
#[allow(clippy::too_many_arguments)]
fn measure_char_advance(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    fonts: &[FontSpec],
    font_slot: usize,
    vert_em: f64,
    vertical: bool,
    vert_region: CjkRegion,
    cp: u16,
    cls: CjkClass,
) -> Option<f64> {
    if vertical {
        if is_vertical_cell(u32::from(cp)) {
            return Some(vert_em * vertical_cell_ems(vert_region, cls));
        }
        return word_cache.measure_single_bmp(reg, fonts.get(font_slot)?, cp);
    }
    word_cache.measure_single_bmp(reg, fonts.get(font_slot)?, cp)
}

#[inline]
fn measure_space_advance(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    fonts: &[FontSpec],
    font_slot: usize,
    slice: &[u16],
) -> Option<f64> {
    let font = fonts.get(font_slot)?;
    if slice.len() == 1 {
        return word_cache.measure_single_bmp(reg, font, slice[0]);
    }
    // Check if all ASCII spaces: `canvasWords` splits on each U+0020 so width of k spaces = k * width(" ").
    if slice.iter().all(|&c| c == 0x20) {
        let one = word_cache.measure_single_bmp(reg, font, 0x20)?;
        return Some(one * (slice.len() as f64));
    }
    // Other multi-char breaking space runs (rare): fall back to JS.
    None
}

/// Builds `CjkUnit`s from `spans` and `text`, matching `buildUnits.ts` +
/// `combineMarkPairs` + `routeSharedMarks`. Returns `false` if any construct
/// requires JS fallback.
#[allow(clippy::too_many_arguments)]
pub fn build_units(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    text: &[u16],
    spans: &[CjkSpanIn],
    fonts: &[FontSpec],
    dash_metrics: &[CjkDashMetrics],
    letter_spacing_px: f64,
    vertical: bool,
    vert_region: CjkRegion,
    upright_digits: u8,
    enclosed_as_cjk: bool,
    route: CjkRouteMode,
    units: &mut Vec<CjkUnit>,
) -> bool {
    build_with_objects(
        reg,
        word_cache,
        text,
        spans,
        fonts,
        dash_metrics,
        letter_spacing_px,
        vertical,
        vert_region,
        upright_digits,
        enclosed_as_cjk,
        route,
        units,
        super::Prepared::default(),
        &[],
    )
}

#[allow(clippy::too_many_arguments)]
pub(super) fn build_with_objects(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    text: &[u16],
    spans: &[CjkSpanIn],
    fonts: &[FontSpec],
    dash_metrics: &[CjkDashMetrics],
    letter_spacing_px: f64,
    vertical: bool,
    vert_region: CjkRegion,
    upright_digits: u8,
    enclosed_as_cjk: bool,
    route: CjkRouteMode,
    units: &mut Vec<CjkUnit>,
    prepared: super::Prepared<'_>,
    zero_width_breaks: &[u32],
) -> bool {
    let objects = prepared.objects;
    units.clear();
    let track1 = letter_spacing_px;
    let mut zwsp = false;
    let mut wj = false;
    let mut has_shared_mark = false;

    for (si, span) in spans.iter().enumerate() {
        let s_start = span.start as usize;
        let s_len = span.len as usize;
        if s_len == 0 {
            continue;
        }
        let slot = usize::from(span.font_slot);
        let vert_em = dash_metrics.get(slot).map_or(16.0, |d| d.em);

        if !prepared.readings.is_empty()
            && let Ok(i) = prepared.readings.binary_search_by_key(&span.start, |b| b.start)
        {
            let mut flags = 0;
            if zwsp {
                flags |= UFLAG_ZWSP_BEFORE;
            }
            if wj {
                flags |= UFLAG_GLUE_BEFORE;
            }
            let Some(unit) = prepared.readings[i].unit(span, si, enclosed_as_cjk, flags) else {
                return false;
            };
            units.push(unit);
            zwsp = false;
            wj = false;
            continue;
        }

        // Match buildUnits.ts. A sample or label is one ideographic
        // unit even if the current font maps its replacement character.
        // Authored code also keeps the full span for source and selection.
        if !objects.is_empty()
            && let Ok(i) = objects.binary_search_by_key(&span.start, |v| v.0)
        {
            let width = objects[i].1;
            if s_start > text.len()
                || s_len > text.len() - s_start
                || (0xdc00..=0xdfff).contains(&text[s_start])
                || text.get(s_start + s_len).is_some_and(|u| (0xdc00..=0xdfff).contains(u))
                || !width.is_finite()
                || width < 0.
            {
                return false;
            }
            let mut flags = UFLAG_ATOMIC | UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
            if zwsp {
                flags |= UFLAG_ZWSP_BEFORE;
            }
            if wj {
                flags |= UFLAG_GLUE_BEFORE;
            }
            units.push(CjkUnit {
                kind: UnitKind::Text,
                text_start: span.start,
                text_len: span.len,
                width,
                full_width: 0.,
                graphemes: 1,
                first: CjkClass::Ideograph,
                last: CjkClass::Ideograph,
                font_slot: span.font_slot,
                orient: ORIENT_NONE,
                span_idx: si as u32,
                style_key: span.style_key,
                flags,
                place: [0.; 2],
                scale: 0.,
                shift: 0.,
                punct: PunctBox::default(),
            });
            zwsp = false;
            wj = false;
            continue;
        }

        // Oriented spans in vertical text (`:tcy`, `:upright`, `:sideways`).
        if vertical && span.orient != ORIENT_NONE {
            if span.orient == ORIENT_SIDEWAYS {
                let Some(font) = fonts.get(slot) else {
                    return false;
                };
                let (width, graphemes) = if let Ok(i) = prepared.words.binary_search_by_key(&span.start, |a| a.start) {
                    let word = prepared.words[i];
                    if word.len != span.len
                        || !word.width.is_finite()
                        || word.width < 0.
                        || word.graphemes == 0
                        || word.graphemes > word.len
                    {
                        return false;
                    }
                    (word.width, word.graphemes)
                } else {
                    let Some(m) = word_cache.measure(reg, font, &text[s_start..s_start + s_len], false, false) else {
                        return false;
                    };
                    (m.advance + track1 * s_len as f64, span.len)
                };
                let mut flags = UFLAG_RUN;
                if zwsp {
                    flags |= UFLAG_ZWSP_BEFORE;
                }
                if wj {
                    flags |= UFLAG_GLUE_BEFORE;
                }
                units.push(CjkUnit {
                    kind: UnitKind::Text,
                    text_start: span.start,
                    text_len: span.len,
                    width,
                    full_width: 0.0,
                    graphemes,
                    first: CjkClass::Western,
                    last: CjkClass::Western,
                    font_slot: span.font_slot,
                    orient: ORIENT_SIDEWAYS,
                    span_idx: si as u32,
                    style_key: span.style_key,
                    flags,
                    place: [0.0; 2],
                    scale: 0.0,
                    shift: 0.0,
                    punct: PunctBox::default(),
                });
            } else if span.orient == ORIENT_TCY {
                let mut flags = UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
                if zwsp {
                    flags |= UFLAG_ZWSP_BEFORE;
                }
                if wj {
                    flags |= UFLAG_GLUE_BEFORE;
                }
                units.push(CjkUnit {
                    kind: UnitKind::Text,
                    text_start: span.start,
                    text_len: span.len,
                    width: vert_em + track1,
                    full_width: 0.0,
                    graphemes: 1,
                    first: CjkClass::Ideograph,
                    last: CjkClass::Ideograph,
                    font_slot: span.font_slot,
                    orient: ORIENT_TCY,
                    span_idx: si as u32,
                    style_key: span.style_key,
                    flags,
                    place: [0.0; 2],
                    scale: 0.0,
                    shift: 0.0,
                    punct: PunctBox::default(),
                });
            } else {
                // ORIENT_UPRIGHT: one cell per grapheme, glued after the first.
                let mut idx = 0;
                let mut ends = prepared.clusters[prepared.clusters.partition_point(|&e| e <= span.start)..].iter();
                while idx < s_len {
                    let at = s_start + idx;
                    let end = ends.next().map_or(at + 1, |&e| e as usize);
                    if end <= at
                        || end > s_start + s_len
                        || (end < text.len() && (0xdc00..=0xdfff).contains(&text[end]))
                    {
                        return false;
                    }
                    let mut flags = UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
                    if idx == 0 {
                        if zwsp {
                            flags |= UFLAG_ZWSP_BEFORE;
                        }
                        if wj {
                            flags |= UFLAG_GLUE_BEFORE;
                        }
                    } else {
                        flags |= UFLAG_GLUE_BEFORE;
                    }
                    units.push(CjkUnit {
                        kind: UnitKind::Text,
                        text_start: at as u32,
                        text_len: (end - at) as u32,
                        width: vert_em + track1,
                        full_width: 0.0,
                        graphemes: 1,
                        first: CjkClass::Ideograph,
                        last: CjkClass::Ideograph,
                        font_slot: span.font_slot,
                        orient: ORIENT_UPRIGHT,
                        span_idx: si as u32,
                        style_key: span.style_key,
                        flags,
                        place: [0.0; 2],
                        scale: 0.0,
                        shift: 0.0,
                        punct: PunctBox::default(),
                    });
                    idx = end - s_start;
                }
            }
            zwsp = false;
            wj = false;
            has_shared_mark = true;
            continue;
        }

        let vert_han_width = vert_em + track1;
        let mut run_start: usize = 0;
        let mut run_len: usize = 0;
        let mut space_start: usize = 0;
        let mut space_len: usize = 0;
        let mut pair_open: isize = -1;

        let flush_run = |units: &mut Vec<CjkUnit>,
                         reg: &mut ShaperRegistry,
                         word_cache: &mut WordMeasureCache,
                         run_start: &mut usize,
                         run_len: &mut usize,
                         zwsp: &mut bool,
                         wj: &mut bool,
                         pair_open: &mut isize|
         -> bool {
            if *run_len == 0 {
                return true;
            }
            let slice = &text[*run_start..*run_start + *run_len];
            let Some(font) = fonts.get(slot) else {
                return false;
            };
            let (width, cell_start, cell_end) = if vertical {
                let Some(stats) = measure_vertical_western_run(
                    reg,
                    word_cache,
                    font,
                    vert_em,
                    slice,
                    vert_region,
                    upright_digits,
                    enclosed_as_cjk,
                ) else {
                    return false;
                };
                let tw = if track1 == 0.0 { 0.0 } else { track1 * f64::from(stats.track_count) };
                (stats.width + tw, stats.cell_start, stats.cell_end)
            } else {
                let adv = if slice.len() == 1 {
                    match word_cache.measure_cell(reg, font, slice[0], prepared.latin_cells) {
                        Some(a) => a,
                        None => return false,
                    }
                } else {
                    match word_cache.measure(reg, font, slice, false, false) {
                        Some(m) => m.advance,
                        None => return false,
                    }
                };
                let tw = if track1 == 0.0 { 0.0 } else { track1 * (*run_len as f64) };
                (adv + tw, false, false)
            };

            let first =
                if cell_start { CjkClass::Ideograph } else { cjk_class_of(u32::from(slice[0]), enclosed_as_cjk) };
            let last = if cell_end {
                CjkClass::Ideograph
            } else {
                cjk_class_of(u32::from(slice[slice.len() - 1]), enclosed_as_cjk)
            };
            let mut flags = UFLAG_RUN;
            if cell_start {
                flags |= UFLAG_FIRST_CJK | UFLAG_CELL_START;
            }
            if cell_end {
                flags |= UFLAG_LAST_CJK | UFLAG_CELL_END;
            }
            if is_url_like(slice) {
                flags |= UFLAG_URL;
            }
            if *zwsp {
                flags |= UFLAG_ZWSP_BEFORE;
                *zwsp = false;
            }
            if *wj {
                flags |= UFLAG_GLUE_BEFORE;
                *wj = false;
            }
            units.push(CjkUnit {
                kind: UnitKind::Text,
                text_start: *run_start as u32,
                text_len: *run_len as u32,
                width,
                full_width: 0.0,
                graphemes: *run_len as u32,
                first,
                last,
                font_slot: span.font_slot,
                orient: ORIENT_NONE,
                span_idx: si as u32,
                style_key: span.style_key,
                flags,
                place: [0.0; 2],
                scale: 0.0,
                shift: 0.0,
                punct: PunctBox::default(),
            });
            *run_len = 0;
            *pair_open = -1;
            true
        };

        let flush_space = |units: &mut Vec<CjkUnit>,
                           reg: &mut ShaperRegistry,
                           word_cache: &mut WordMeasureCache,
                           space_start: &mut usize,
                           space_len: &mut usize,
                           pair_open: &mut isize|
         -> bool {
            if *space_len == 0 {
                return true;
            }
            let slice = &text[*space_start..*space_start + *space_len];
            let Some(adv) = measure_space_advance(reg, word_cache, fonts, slot, slice) else {
                return false;
            };
            let tw = if track1 == 0.0 { 0.0 } else { track1 * (*space_len as f64) };
            units.push(CjkUnit {
                kind: UnitKind::Space,
                text_start: *space_start as u32,
                text_len: *space_len as u32,
                width: adv + tw,
                full_width: 0.0,
                graphemes: *space_len as u32,
                first: CjkClass::Western,
                last: CjkClass::Western,
                font_slot: span.font_slot,
                orient: ORIENT_NONE,
                span_idx: si as u32,
                style_key: span.style_key,
                flags: 0,
                place: [0.0; 2],
                scale: 0.0,
                shift: 0.0,
                punct: PunctBox::default(),
            });
            *space_len = 0;
            *pair_open = -1;
            true
        };

        let mut skip = 0;
        for local_i in 0..s_len {
            if local_i < skip {
                continue;
            }
            let abs_i = s_start + local_i;
            let c = text[abs_i];
            // Native grapheme shaping can describe a supplementary
            // ideograph or a base with a variation selector. Keep all
            // its UTF-16 units together at one cell and one break class.
            if !prepared.words.is_empty()
                && let Ok(i) = prepared.words.binary_search_by_key(&(abs_i as u32), |w| w.start)
            {
                let w = prepared.words[i];
                let end = local_i + w.len as usize;
                if w.len < 2 || end > s_len || !w.width.is_finite() || w.width < 0. || w.graphemes != 1 {
                    return false;
                }
                let Some(Ok(scalar)) = char::decode_utf16(text[abs_i..s_start + end].iter().copied()).next() else {
                    return false;
                };
                if !flush_space(units, reg, word_cache, &mut space_start, &mut space_len, &mut pair_open)
                    || !flush_run(
                        units,
                        reg,
                        word_cache,
                        &mut run_start,
                        &mut run_len,
                        &mut zwsp,
                        &mut wj,
                        &mut pair_open,
                    )
                {
                    return false;
                }
                let cls = cjk_class_of(scalar as u32, enclosed_as_cjk);
                let mut flags = UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
                if zwsp {
                    flags |= UFLAG_ZWSP_BEFORE;
                    zwsp = false;
                }
                if wj {
                    flags |= UFLAG_GLUE_BEFORE;
                    wj = false;
                }
                units.push(CjkUnit {
                    kind: UnitKind::Text,
                    text_start: w.start,
                    text_len: w.len,
                    width: w.width,
                    full_width: 0.,
                    graphemes: 1,
                    first: cls,
                    last: cls,
                    font_slot: span.font_slot,
                    orient: ORIENT_NONE,
                    span_idx: si as u32,
                    style_key: span.style_key,
                    flags,
                    place: [0.; 2],
                    scale: 0.,
                    shift: 0.,
                    punct: PunctBox::default(),
                });
                pair_open = -1;
                skip = end;
                continue;
            }
            // Hot path: CJK Unified Ideographs & Extension A.
            if (0x4E00..=0x9FFF).contains(&c) || (0x3400..=0x4DBF).contains(&c) {
                if space_len > 0
                    && !flush_space(units, reg, word_cache, &mut space_start, &mut space_len, &mut pair_open)
                {
                    return false;
                }
                if run_len > 0
                    && !flush_run(
                        units,
                        reg,
                        word_cache,
                        &mut run_start,
                        &mut run_len,
                        &mut zwsp,
                        &mut wj,
                        &mut pair_open,
                    )
                {
                    return false;
                }
                let width = if vertical {
                    vert_han_width
                } else {
                    let Some(adv) = measure_char_advance(
                        reg,
                        word_cache,
                        fonts,
                        slot,
                        vert_em,
                        false,
                        vert_region,
                        c,
                        CjkClass::Ideograph,
                    ) else {
                        return false;
                    };
                    adv + track1
                };
                let mut flags = UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
                if zwsp {
                    flags |= UFLAG_ZWSP_BEFORE;
                    zwsp = false;
                }
                if wj {
                    flags |= UFLAG_GLUE_BEFORE;
                    wj = false;
                }
                units.push(CjkUnit {
                    kind: UnitKind::Text,
                    text_start: abs_i as u32,
                    text_len: 1,
                    width,
                    full_width: 0.0,
                    graphemes: 1,
                    first: CjkClass::Ideograph,
                    last: CjkClass::Ideograph,
                    font_slot: span.font_slot,
                    orient: ORIENT_NONE,
                    span_idx: si as u32,
                    style_key: span.style_key,
                    flags,
                    place: [0.0; 2],
                    scale: 0.0,
                    shift: 0.0,
                    punct: PunctBox::default(),
                });
                pair_open = -1;
                continue;
            }

            if is_breaking_space_code(c) {
                if run_len > 0
                    && !flush_run(
                        units,
                        reg,
                        word_cache,
                        &mut run_start,
                        &mut run_len,
                        &mut zwsp,
                        &mut wj,
                        &mut pair_open,
                    )
                {
                    return false;
                }
                wj = false;
                if space_len == 0 {
                    space_start = abs_i;
                } else if space_start + space_len != abs_i {
                    // Non-contiguous space (e.g. soft hyphen inside spaces): fallback.
                    return false;
                }
                space_len += 1;
                continue;
            }
            if space_len > 0 && !flush_space(units, reg, word_cache, &mut space_start, &mut space_len, &mut pair_open) {
                return false;
            }
            if c == 0x200B || !zero_width_breaks.is_empty() && zero_width_breaks.binary_search(&(abs_i as u32)).is_ok()
            {
                if run_len > 0
                    && !flush_run(
                        units,
                        reg,
                        word_cache,
                        &mut run_start,
                        &mut run_len,
                        &mut zwsp,
                        &mut wj,
                        &mut pair_open,
                    )
                {
                    return false;
                }
                zwsp = true;
                pair_open = -1;
                // With a projected boundary this unit is the next visible
                // character. Only the literal control consumes a unit.
                if c == 0x200B {
                    continue;
                }
            }
            if c == 0x2060 {
                if run_len > 0
                    && !flush_run(
                        units,
                        reg,
                        word_cache,
                        &mut run_start,
                        &mut run_len,
                        &mut zwsp,
                        &mut wj,
                        &mut pair_open,
                    )
                {
                    return false;
                }
                wj = true;
                pair_open = -1;
                continue;
            }
            if c == 0x00AD {
                // Soft hyphen inside a run or pair breaks contiguity -> fallback cleanly.
                if run_len > 0 || pair_open >= 0 {
                    return false;
                }
                continue;
            }

            let prev_cp = if local_i > 0 { Some(u32::from(text[abs_i - 1])) } else { None };
            let next_cp = if local_i + 1 < s_len { Some(u32::from(text[abs_i + 1])) } else { None };
            if !is_cjk_here(u32::from(c), prev_cp, next_cp, enclosed_as_cjk) {
                if run_len == 0 {
                    run_start = abs_i;
                }
                run_len += 1;
                continue;
            }

            if run_len > 0
                && !flush_run(units, reg, word_cache, &mut run_start, &mut run_len, &mut zwsp, &mut wj, &mut pair_open)
            {
                return false;
            }
            if is_shared_mark_code(c) {
                has_shared_mark = true;
            }

            // Pairable marks (—— ―― …… ⋯⋯).
            if pair_open >= 0 && !zwsp {
                let po = pair_open as usize;
                let prev_u = units[po];
                if prev_u.text_len == 1 && text[prev_u.text_start as usize] == c {
                    if prev_u.text_start as usize + 1 != abs_i {
                        return false;
                    }
                    let Some(adv) = measure_char_advance(
                        reg,
                        word_cache,
                        fonts,
                        slot,
                        vert_em,
                        vertical,
                        vert_region,
                        c,
                        prev_u.first,
                    ) else {
                        return false;
                    };
                    let u = &mut units[po];
                    u.text_len = 2;
                    u.width += adv + track1;
                    u.graphemes = 2;
                    let paired_cls = if c == 0x2026 || c == 0x22EF { CjkClass::Ellipsis } else { CjkClass::Dash };
                    u.first = paired_cls;
                    u.last = paired_cls;
                    pair_open = -1;
                    continue;
                }
            }

            let mut cls = cjk_class_of(u32::from(c), enclosed_as_cjk);
            if c == 0x2014 || c == 0x2015 {
                cls = CjkClass::Connector;
            }
            let Some(adv) = measure_char_advance(reg, word_cache, fonts, slot, vert_em, vertical, vert_region, c, cls)
            else {
                return false;
            };
            let mut flags = UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
            if zwsp {
                flags |= UFLAG_ZWSP_BEFORE;
                zwsp = false;
            }
            if wj {
                flags |= UFLAG_GLUE_BEFORE;
                wj = false;
            }
            units.push(CjkUnit {
                kind: UnitKind::Text,
                text_start: abs_i as u32,
                text_len: 1,
                width: adv + track1,
                full_width: 0.0,
                graphemes: 1,
                first: cls,
                last: cls,
                font_slot: span.font_slot,
                orient: ORIENT_NONE,
                span_idx: si as u32,
                style_key: span.style_key,
                flags,
                place: [0.0; 2],
                scale: 0.0,
                shift: 0.0,
                punct: PunctBox::default(),
            });
            pair_open = if is_pairable_code(c) { (units.len() - 1) as isize } else { -1 };
        }

        if run_len > 0
            && !flush_run(units, reg, word_cache, &mut run_start, &mut run_len, &mut zwsp, &mut wj, &mut pair_open)
        {
            return false;
        }
        if space_len > 0 && !flush_space(units, reg, word_cache, &mut space_start, &mut space_len, &mut pair_open) {
            return false;
        }
    }

    super::kunten::attach(units, prepared.kunten);
    if vertical
        && vert_region == CjkRegion::Japan
        && !combine_mark_pairs(units, text, dash_metrics, letter_spacing_px, enclosed_as_cjk)
    {
        return false;
    }
    if route != CjkRouteMode::None && has_shared_mark {
        // The text on either side of a note is routed on its own.
        let mut rest = units.as_mut_slice();
        let ends = prepared.notes.iter().map(|n| (n.open, n.close)).chain([(u32::MAX, u32::MAX)]);
        for (open, close) in ends {
            let (part, tail) = rest.split_at_mut(rest.partition_point(|u| u.text_start < open));
            let ok = route_shared_marks(
                reg,
                word_cache,
                part,
                text,
                fonts,
                dash_metrics,
                letter_spacing_px,
                vertical,
                route == CjkRouteMode::Dashes,
                enclosed_as_cjk,
            );
            if !ok {
                return false;
            }
            let note = tail.partition_point(|u| u.text_start < close);
            rest = &mut tail[note..];
        }
    }
    super::notes::mark(units, prepared.notes, letter_spacing_px);
    true
}

#[inline]
fn is_plain_text_unit(u: &CjkUnit) -> bool {
    u.kind == UnitKind::Text && u.orient == ORIENT_NONE && !u.flag(UFLAG_HAS_PLACE | UFLAG_RUBY | UFLAG_KUNTEN)
}

/// Exact match to `combineMarkPairs` in `prepareUnits.ts`.
fn combine_mark_pairs(
    units: &mut Vec<CjkUnit>,
    text: &[u16],
    dash_metrics: &[CjkDashMetrics],
    letter_spacing_px: f64,
    enclosed_as_cjk: bool,
) -> bool {
    let same_segment = |a: &CjkUnit, b: &CjkUnit| -> bool {
        is_plain_text_unit(b) && !b.flag(UFLAG_RUN) && b.style_key == a.style_key
    };
    let mut k = 0;
    while k < units.len() {
        let u = units[k];
        if !is_plain_text_unit(&u) {
            k += 1;
            continue;
        }
        let em = dash_metrics.get(usize::from(u.font_slot)).map_or(16.0, |d| d.em);
        if u.flag(UFLAG_RUN) {
            if u.graphemes == 2 && u.text_len == 2 {
                let s = u.slice(text);
                if matches!(s[0], 0x21 | 0x3F)
                    && matches!(s[1], 0x21 | 0x3F)
                    && is_upright_mark_pair_u16(s, 0, CjkRegion::Japan)
                {
                    let cls = cjk_class_of(u32::from(s[0]) + 0xFEE0, enclosed_as_cjk);
                    let m = &mut units[k];
                    m.width = em + letter_spacing_px;
                    m.graphemes = 1;
                    m.first = cls;
                    m.last = cls;
                    m.orient = ORIENT_TCY;
                    m.flags = (m.flags & !(UFLAG_RUN | UFLAG_CELL_START | UFLAG_CELL_END | UFLAG_URL))
                        | UFLAG_FIRST_CJK
                        | UFLAG_LAST_CJK;
                }
            }
            k += 1;
            continue;
        }
        if u.graphemes != 1 || k + 1 >= units.len() {
            k += 1;
            continue;
        }
        let v = units[k + 1];
        if !same_segment(&u, &v) || v.graphemes != 1 {
            k += 1;
            continue;
        }
        let mut ctx = [0u16; 4];
        let mut ctx_len = 0;
        let has_prev = k > 0 && same_segment(&u, &units[k - 1]);
        if has_prev {
            ctx[ctx_len] = units[k - 1].last_cp(text).unwrap_or(0);
            ctx_len += 1;
        }
        let u_cp = u.first_cp(text).unwrap_or(0);
        let v_cp = v.first_cp(text).unwrap_or(0);
        ctx[ctx_len] = u_cp;
        ctx_len += 1;
        ctx[ctx_len] = v_cp;
        ctx_len += 1;
        if k + 2 < units.len() && same_segment(&u, &units[k + 2]) {
            ctx[ctx_len] = units[k + 2].first_cp(text).unwrap_or(0);
            ctx_len += 1;
        }
        if !is_upright_mark_pair_u16(&ctx[..ctx_len], usize::from(has_prev), CjkRegion::Japan) {
            k += 1;
            continue;
        }
        // Require contiguity in `text` (non-contiguous e.g. with ZWSP between -> fallback).
        if u.text_start + u.text_len != v.text_start {
            return false;
        }
        let cls = cjk_class_of(u32::from(u_cp), enclosed_as_cjk);
        let m = &mut units[k];
        m.text_len = 2;
        m.width = em + letter_spacing_px;
        m.graphemes = 1;
        m.first = cls;
        m.last = cls;
        m.orient = ORIENT_TCY;
        m.flags =
            (m.flags & !(UFLAG_RUN | UFLAG_CELL_START | UFLAG_CELL_END | UFLAG_URL)) | UFLAG_FIRST_CJK | UFLAG_LAST_CJK;
        units.remove(k + 1);
        k += 1;
    }
    true
}

#[inline]
fn is_shared_mark_unit(u: &CjkUnit, text: &[u16]) -> bool {
    if u.kind != UnitKind::Text || u.flag(UFLAG_RUN | UFLAG_RUBY) {
        return false;
    }
    let s = u.slice(text);
    if u.graphemes == 1 {
        s.len() == 1 && is_shared_mark_code(s[0])
    } else {
        u.graphemes == 2 && s.len() == 2 && is_shared_mark_code(s[0]) && s[0] == s[1]
    }
}

#[inline]
fn unit_script(u: &CjkUnit, text: &[u16]) -> u8 {
    // 0 = none (transparent), 1 = cjk, 2 = western
    if u.kind == UnitKind::Space {
        return 2;
    }
    if is_shared_mark_unit(u, text) {
        return 0;
    }
    if !u.flag(UFLAG_RUN) && u.flag(UFLAG_FIRST_CJK) { 1 } else { 2 }
}

#[inline]
fn dash_of_unit(u: &CjkUnit, text: &[u16]) -> Option<u16> {
    if u.orient != ORIENT_NONE || !is_shared_mark_unit(u, text) {
        return None;
    }
    let c = text[u.text_start as usize];
    if c == 0x2014 || c == 0x2015 { Some(c) } else { None }
}

#[inline]
fn continues_dash(a: Option<&CjkUnit>, b: Option<&CjkUnit>, text: &[u16]) -> bool {
    let (Some(a), Some(b)) = (a, b) else {
        return false;
    };
    let Some(ga) = dash_of_unit(a, text) else {
        return false;
    };
    Some(ga) == dash_of_unit(b, text) && a.font_slot == b.font_slot && !b.flag(UFLAG_ZWSP_BEFORE)
}

const DASH_JOIN_EM: f64 = 0.02;

/// Exact match to `dashRule` in `prepareUnits.ts`.
#[allow(clippy::too_many_arguments)]
fn compute_dash_rule(
    cp: u16,
    dm: &CjkDashMetrics,
    em: f64,
    cell: f64,
    vertical: bool,
    count: u32,
    joins_before: bool,
    joins_after: bool,
) -> Option<([f64; 2], Option<f64>, Option<f64>)> {
    let (has_ink, ink_start, ink_end, has_box, ascent, descent) = if cp == 0x2014 {
        (dm.em_has_ink, dm.em_ink_start, dm.em_ink_end, dm.em_has_box, dm.em_box_ascent, dm.em_box_descent)
    } else {
        (dm.bar_has_ink, dm.bar_ink_start, dm.bar_ink_end, dm.bar_has_box, dm.bar_box_ascent, dm.bar_box_descent)
    };
    if !has_ink || (ink_start <= 0.01 * em && ink_end >= cell - 0.01 * em) {
        return None;
    }
    let side = ink_start.max(0.0).min(0.1 * em);
    let join = DASH_JOIN_EM * em;
    let start = if joins_before { -join } else { side };
    let end = f64::from(count) * cell + if joins_after { join } else { -side };
    let stroke = (end - start + f64::from(count - 1) * 2.0 * join) / f64::from(count);
    let scale = stroke / (ink_end - ink_start);
    let place = if count == 1 {
        [start - ink_start * scale, 0.0]
    } else {
        [start - ink_start * scale, end - stroke - cell - ink_start * scale]
    };
    let shift = if has_box { (ascent - descent) / 2.0 - dm.central_baseline * em } else { 0.0 };
    let scale_opt = if vertical || (scale - 1.0).abs() > 1e-3 { Some(scale) } else { None };
    let shift_opt = if shift.abs() > 0.01 * em { Some(shift) } else { None };
    Some((place, scale_opt, shift_opt))
}

/// Exact match to `routeSharedMarks` in `prepareUnits.ts`.
#[allow(clippy::too_many_arguments)]
fn route_shared_marks(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    units: &mut [CjkUnit],
    text: &[u16],
    fonts: &[FontSpec],
    dash_metrics: &[CjkDashMetrics],
    letter_spacing_px: f64,
    vertical: bool,
    dashes_only: bool,
    enclosed_as_cjk: bool,
) -> bool {
    let n = units.len();
    if !units.iter().any(|u| is_shared_mark_unit(u, text)) {
        return true;
    }
    let mut before = vec![0u8; n];
    let mut after = vec![0u8; n];
    let mut seen = 0u8;
    for k in 0..n {
        before[k] = seen;
        let sc = unit_script(&units[k], text);
        if sc != 0 {
            seen = sc;
        }
    }
    seen = 0;
    for k in (0..n).rev() {
        after[k] = seen;
        let sc = unit_script(&units[k], text);
        if sc != 0 {
            seen = sc;
        }
    }

    for k in 0..n {
        if !is_shared_mark_unit(&units[k], text) {
            continue;
        }
        let joins_before = if k > 0 { continues_dash(Some(&units[k - 1]), Some(&units[k]), text) } else { false };
        let joins_after = if k + 1 < n { continues_dash(Some(&units[k]), Some(&units[k + 1]), text) } else { false };
        let u = units[k];
        let c0 = text[u.text_start as usize];
        let dash_char = !(vertical && u.orient != ORIENT_NONE) && (c0 == 0x2014 || c0 == 0x2015);
        let dash = dash_char && (u.graphemes == 2 || joins_before || joins_after);
        if (vertical || dashes_only) && !dash {
            continue;
        }
        let b = before[k];
        let a = after[k];
        if b != 1 && a != 1 && (b != 0 || a != 0) {
            continue;
        }
        let slot = usize::from(u.font_slot);
        let dm = dash_metrics.get(slot).copied().unwrap_or_default();
        let em = dm.em;
        let cell = if dashes_only { u.width / f64::from(u.graphemes) } else { em + letter_spacing_px };
        let rule = if dash {
            compute_dash_rule(c0, &dm, em, cell, vertical, u.graphemes, joins_before, joins_after)
        } else {
            None
        };
        if let Some((place, scale_opt, shift_opt)) = rule {
            let m = &mut units[k];
            m.place = place;
            m.flags |= UFLAG_HAS_PLACE;
            if let Some(sc) = scale_opt {
                m.scale = sc;
                m.flags |= UFLAG_HAS_SCALE;
            }
            if let Some(sh) = shift_opt {
                m.shift = sh;
                m.flags |= UFLAG_HAS_SHIFT;
            }
            if vertical || dashes_only {
                continue;
            }
            m.width = f64::from(m.graphemes) * (em + letter_spacing_px);
            continue;
        } else if vertical || dashes_only {
            continue;
        }

        let Some(font) = fonts.get(slot) else {
            return false;
        };
        if u.graphemes == 2 {
            let Some(adv) = word_cache.measure_single_bmp(reg, font, c0) else {
                return false;
            };
            let Some(pair_m) = word_cache.measure(reg, font, u.slice(text), false, false) else {
                return false;
            };
            let pair = pair_m.advance;
            if (adv - em).abs() < 1e-6 && (pair - 2.0 * em).abs() < 1e-6 {
                continue;
            }
            let start = em - pair / 2.0;
            let m = &mut units[k];
            m.place = [start, start + pair - adv - em];
            m.flags |= UFLAG_HAS_PLACE;
            m.width = 2.0 * (em + letter_spacing_px);
        } else {
            let Some(adv) = word_cache.measure_single_bmp(reg, font, c0) else {
                return false;
            };
            if (adv - em).abs() < 1e-6 {
                continue;
            }
            let slack = em - adv;
            let cls = cjk_class_of(u32::from(c0), enclosed_as_cjk);
            let p0 = match cls {
                CjkClass::Opening => slack,
                CjkClass::Closing => 0.0,
                _ => slack / 2.0,
            };
            let m = &mut units[k];
            m.place = [p0, 0.0];
            m.flags |= UFLAG_HAS_PLACE;
            m.width = em + letter_spacing_px;
        }
    }
    true
}

#[inline]
pub fn is_mark_unit(u: &CjkUnit) -> bool {
    if u.kind != UnitKind::Text || u.flag(UFLAG_RUN) || !u.flag(UFLAG_FIRST_CJK) {
        return false;
    }
    matches!(
        u.first,
        CjkClass::Opening
            | CjkClass::Closing
            | CjkClass::Pause
            | CjkClass::Stop
            | CjkClass::Interpunct
            | CjkClass::Dash
            | CjkClass::Ellipsis
    )
}

#[inline]
fn char_unit_test(u: &CjkUnit, text: &[u16], pred: impl FnOnce(u16) -> bool) -> bool {
    u.kind == UnitKind::Text
        && !u.flag(UFLAG_RUN | UFLAG_RUBY | UFLAG_NOTE | UFLAG_KUNTEN)
        && u.graphemes == 1
        && u.text_len == 1
        && u.orient == ORIENT_NONE
        && pred(text[u.text_start as usize])
}

/// Exact match to `prepareUnits` in `prepareUnits.ts` + `latinSpaces` + `questionSpaces`.
#[allow(clippy::too_many_arguments)]
pub fn prepare_units(
    units: &mut Vec<CjkUnit>,
    scratch: &mut Vec<CjkUnit>,
    text: &[u16],
    dash_metrics: &[CjkDashMetrics],
    c: &CjkCompositionCfg,
    letter_spacing_px: f64,
    label_length: usize,
) {
    prepare_with_labels(units, scratch, text, dash_metrics, c, letter_spacing_px, label_length, &[], &[]);
}

#[allow(clippy::too_many_arguments)]
pub(super) fn prepare_with_labels(
    units: &mut Vec<CjkUnit>,
    scratch: &mut Vec<CjkUnit>,
    text: &[u16],
    dash_metrics: &[CjkDashMetrics],
    c: &CjkCompositionCfg,
    letter_spacing_px: f64,
    label_length: usize,
    labels: &[LabelSpacing],
    number_seams: &[u32],
) {
    let plain = c.is_plain();
    if plain && (c.region != CjkRegion::Mainland || c.vertical) {
        return;
    }
    let mut punct_count = 0usize;
    let mut has_latin = !labels.is_empty();
    let mut has_question = false;
    let want_question = !plain && c.space_after_question;

    for u in units.iter_mut() {
        if !plain {
            if u.flag(UFLAG_RUN) {
                has_latin = true;
            }
            if want_question
                && !has_question
                && u.kind == UnitKind::Text
                && !u.flag(UFLAG_RUN)
                && u.graphemes == 1
                && u.text_len == 1
                && is_question_mark(text[u.text_start as usize])
            {
                has_question = true;
            }
        }
        let cls = u.first;
        if !matches!(
            cls,
            CjkClass::Opening | CjkClass::Closing | CjkClass::Pause | CjkClass::Stop | CjkClass::Interpunct
        ) {
            continue;
        }
        if plain && cls != CjkClass::Interpunct {
            continue;
        }
        if u.kind != UnitKind::Text
            || u.flag(UFLAG_RUN)
            || u.graphemes != 1
            || u.text_len != 1
            || !u.flag(UFLAG_FIRST_CJK)
            || u.orient != ORIENT_NONE
            || u.flag(UFLAG_RUBY | UFLAG_NOTE | UFLAG_KUNTEN | UFLAG_APART)
        {
            continue;
        }
        let em = dash_metrics.get(usize::from(u.font_slot)).map_or(16.0, |d| d.em);
        let cp = text[u.text_start as usize];
        let b = PunctBox::create(cp, cls, u.width - letter_spacing_px, em, c);
        if !b.valid {
            continue;
        }
        u.full_width = u.width;
        u.punct = b;
        u.width -= b.cut();
        punct_count += 1;
    }
    if plain {
        return;
    }

    if c.region == CjkRegion::Japan && punct_count > 0 && units.len() >= 3 {
        // Count before inserting synthetic gaps. A comma or middle dot
        // does not join two kanji digits if the title begins on either
        // side of that mark. Walk all design boundaries just once.
        let mut seams = number_seams.iter().copied().peekable();
        let mut before = 0;
        let mut seen = units[0].text_len as usize;
        for k in 1..units.len() - 1 {
            let from = before;
            before = seen;
            seen += units[k].text_len as usize;
            if !units[k].punct.valid || units[k].text_len != 1 {
                continue;
            }
            let cp = text[units[k].text_start as usize];
            if cp != 0x3001 && cp != 0x30FB {
                continue;
            }
            while seams.next_if(|&at| at as usize <= from).is_some() {}
            if (from < label_length && label_length <= seen) || seams.peek().is_some_and(|&at| at as usize <= seen) {
                continue;
            }
            if !char_unit_test(&units[k - 1], text, is_kanji_digit)
                || !char_unit_test(&units[k + 1], text, is_kanji_digit)
                || units[k + 1].flag(UFLAG_GLUE_BEFORE)
            {
                continue;
            }
            let blank = units[k].punct.blank;
            units[k].punct.shrink(blank, false);
            units[k].width = units[k].full_width - units[k].punct.cut();
            units[k].flags |= UFLAG_SOLID;
        }
    }

    let carry = c.punctuation_width == CjkPunctWidth::Kaiming;
    let jlreq = c.is_jlreq();
    if (c.compress_adjacent || carry) && punct_count > 1 {
        for k in 1..units.len() {
            let (left, right) = units.split_at_mut(k);
            let a = &mut left[k - 1];
            let b = &mut right[0];
            if !a.punct.valid
                || !b.punct.valid
                || b.flag(UFLAG_ZWSP_BEFORE)
                || a.flag(UFLAG_SOLID)
                || b.flag(UFLAG_SOLID)
            {
                continue;
            }
            if c.compress_adjacent {
                compress_pair(&mut a.punct, &mut b.punct, jlreq);
            }
            if carry {
                carry_stop_blank(&mut a.punct, &mut b.punct);
            }
            a.width = a.full_width - a.punct.cut();
            b.width = b.full_width - b.punct.cut();
        }
    }

    if has_latin && c.latin_spacing_val > 0.0 {
        latin_spaces(units, scratch, text, dash_metrics, c, labels);
        std::mem::swap(units, scratch);
    }
    if has_question {
        question_spaces(units, scratch, text, dash_metrics);
        std::mem::swap(units, scratch);
    }
}

/// Marks the units of raised figures, note calls and reference labels.
/// Each one stays with the character before it.
pub(super) fn set_apart(units: &mut [CjkUnit], apart: &[Apart]) {
    let mut rest = units;
    for a in apart {
        let from = rest.partition_point(|u| u.text_start < a.start);
        rest = &mut rest[from..];
        let count = rest.partition_point(|u| u.text_start < a.end);
        let mut glued = true;
        for u in &mut rest[..count] {
            u.flags |= if a.whole { UFLAG_APART | UFLAG_OBJECT } else { UFLAG_APART };
            if glued && u.kind == UnitKind::Text {
                u.flags |= UFLAG_GLUE_BEFORE;
            }
            glued = a.whole && u.kind == UnitKind::Text;
            if a.over {
                u.flags |= UFLAG_OVER;
                (u.width, u.full_width) = (0., 0.);
            }
        }
    }
}

/// Widens the space beside a label so that the text of the entry starts at
/// the given column.
pub(super) fn set_label(units: &mut [CjkUnit], (at, right, stop): (u32, bool, f64)) {
    let first = usize::from(right);
    let gap = units.partition_point(|u| u.text_start < at);
    if !stop.is_finite() || stop < 0. || gap <= first || !units.get(gap).is_some_and(|u| u.kind == UnitKind::Space) {
        return;
    }
    let label: f64 = units[first..gap].iter().map(|u| u.width).sum();
    let space = units[gap].width;
    if right {
        units[0].width = (stop - space - label).max(0.);
    } else {
        units[gap].width = space.max(stop - label);
    }
}

fn latin_spaces(
    units: &[CjkUnit],
    out: &mut Vec<CjkUnit>,
    text: &[u16],
    dash_metrics: &[CjkDashMetrics],
    c: &CjkCompositionCfg,
    labels: &[LabelSpacing],
) {
    out.clear();
    out.reserve(units.len() + 8);
    let label_edge = |u: &CjkUnit, last: bool| {
        if !u.flag(UFLAG_ATOMIC) || labels.is_empty() {
            return None;
        }
        labels.binary_search_by_key(&u.text_start, |s| s.start).ok().map(|i| labels[i].side(last))
    };
    let is_han = |u: Option<&CjkUnit>, is_last: bool| -> bool {
        let Some(u) = u else {
            return false;
        };
        if let Some(edge) = label_edge(u, is_last) {
            return edge == Edge::Han;
        }
        let edge_cls = if is_last { u.last } else { u.first };
        u.kind == UnitKind::Text
            && !u.flag(UFLAG_APART | UFLAG_NOTE)
            && !u.flag(UFLAG_RUN)
            && u.flag(UFLAG_FIRST_CJK)
            && edge_cls == CjkClass::Ideograph
            && u.first_cp(text).is_some_and(|ch| is_latin_spacing_han(u32::from(ch)))
    };
    let is_latin = |u: Option<&CjkUnit>, is_last: bool| -> bool {
        let Some(u) = u else {
            return false;
        };
        if let Some(edge) = label_edge(u, is_last) {
            return edge == Edge::Latin;
        }
        let cell_blocked = if is_last { u.flag(UFLAG_CELL_END) } else { u.flag(UFLAG_CELL_START) };
        if u.kind != UnitKind::Text
            || !u.flag(UFLAG_RUN)
            || u.flag(UFLAG_APART | UFLAG_NOTE)
            || cell_blocked
            || u.text_len == 0
        {
            return false;
        }
        let slice = u.slice(text);
        let edge_cp = if is_last { slice[slice.len() - 1] } else { slice[0] };
        western_edge(u32::from(edge_cp), is_last, c, || {
            slice.iter().any(|&ch| western_letter(u32::from(ch), c.enclosed_as_cjk))
        })
    };
    let space_of = |h: &CjkUnit| -> f64 {
        let em = dash_metrics.get(usize::from(h.font_slot)).map_or(16.0, |d| d.em);
        c.latin_spacing_px(em)
    };

    for k in 0..units.len() {
        let u = units[k];
        let prev = out.last();
        if u.kind == UnitKind::Space && u.text_len > 0 && u.slice(text).iter().all(|&ch| ch == 0x20) {
            let next = units.get(k + 1);
            let h = if is_han(prev, true) && is_latin(next, false) && !next.unwrap().flag(UFLAG_GLUE_BEFORE) {
                prev
            } else if is_latin(prev, true) && is_han(next, false) && !next.unwrap().flag(UFLAG_GLUE_BEFORE) {
                next
            } else {
                None
            };
            if let Some(h) = h {
                let mut replaced = u;
                replaced.width = space_of(h);
                replaced.flags |= UFLAG_AUTO;
                out.push(replaced);
                continue;
            }
        } else if let Some(prev_u) = prev
            && !u.flag(UFLAG_GLUE_BEFORE)
            && ((is_han(Some(prev_u), true) && is_latin(Some(&u), false))
                || (is_latin(Some(prev_u), true) && is_han(Some(&u), false)))
        {
            let h = if is_han(Some(prev_u), true) { *prev_u } else { u };
            out.push(CjkUnit {
                kind: UnitKind::Space,
                text_start: u.text_start,
                text_len: 0,
                width: space_of(&h),
                full_width: 0.0,
                graphemes: 0,
                first: CjkClass::Western,
                last: CjkClass::Western,
                font_slot: h.font_slot,
                orient: ORIENT_NONE,
                span_idx: h.span_idx,
                style_key: h.style_key,
                flags: UFLAG_AUTO,
                place: [0.0; 2],
                scale: 0.0,
                shift: 0.0,
                punct: PunctBox::default(),
            });
        }
        out.push(u);
    }
}

fn question_spaces(units: &[CjkUnit], out: &mut Vec<CjkUnit>, text: &[u16], dash_metrics: &[CjkDashMetrics]) {
    out.clear();
    out.reserve(units.len() + 8);
    let mut k = 0;
    while k < units.len() {
        let u = units[k];
        out.push(u);
        if !char_unit_test(&u, text, is_question_mark) {
            k += 1;
            continue;
        }
        while k + 1 < units.len() && units[k + 1].flag(UFLAG_GLUE_BEFORE) {
            k += 1;
            out.push(units[k]);
        }
        let Some(next) = units.get(k + 1) else {
            k += 1;
            continue;
        };
        if char_unit_test(next, text, is_question_mark)
            || (next.kind == UnitKind::Text && next.first == CjkClass::Closing)
        {
            k += 1;
            continue;
        }
        let em = dash_metrics.get(usize::from(u.font_slot)).map_or(16.0, |d| d.em);
        let mut aki = CjkUnit {
            kind: UnitKind::Space,
            text_start: u.text_start + u.text_len,
            text_len: 0,
            width: em,
            full_width: 0.0,
            graphemes: 0,
            first: CjkClass::Western,
            last: CjkClass::Western,
            font_slot: u.font_slot,
            orient: ORIENT_NONE,
            span_idx: u.span_idx,
            style_key: u.style_key,
            flags: UFLAG_AKI,
            place: [0.0; 2],
            scale: 0.0,
            shift: 0.0,
            punct: PunctBox::default(),
        };
        if (next.kind == UnitKind::Space && !next.flag(UFLAG_AUTO))
            || (next.kind == UnitKind::Text && next.first == CjkClass::IdeoSpace && next.graphemes == 1)
        {
            if k + 2 >= units.len() {
                k += 1;
                continue;
            }
            aki.text_start = next.text_start;
            aki.text_len = next.text_len;
            out.push(aki);
            k += 2;
        } else {
            out.push(aki);
            k += 1;
        }
    }
}

#[test]
fn a_label_reserves_its_column_and_a_raised_figure_stays_with_its_word() {
    let unit = |text_start, kind, width| CjkUnit {
        kind,
        text_start,
        text_len: 1,
        width,
        full_width: width,
        graphemes: 1,
        first: CjkClass::Ideograph,
        last: CjkClass::Ideograph,
        font_slot: 0,
        orient: ORIENT_NONE,
        span_idx: 0,
        style_key: 0,
        flags: 0,
        place: [0.; 2],
        scale: 1.,
        shift: 0.,
        punct: PunctBox::default(),
    };
    let row = || vec![unit(0, UnitKind::Text, 6.), unit(1, UnitKind::Space, 5.), unit(2, UnitKind::Text, 10.)];
    let widths = |label| {
        let mut units = row();
        set_label(&mut units, label);
        units.iter().map(|u| u.width).collect::<Vec<_>>()
    };
    assert_eq!(widths((1, false, 20.)), [6., 14., 10.]);
    assert_eq!(widths((1, false, 8.)), [6., 5., 10.]);
    assert_eq!(widths((2, false, 20.)), [6., 5., 10.]);
    assert_eq!(widths((1, false, f64::NAN)), [6., 5., 10.]);
    let mut units = row();
    set_apart(
        &mut units,
        &[Apart { start: 0, end: 1, whole: false, over: false }, Apart { start: 2, end: 9, whole: true, over: false }],
    );
    assert_eq!(units[0].flags, UFLAG_APART | UFLAG_GLUE_BEFORE);
    assert_eq!(units[1].flags, 0);
    assert_eq!(units[2].flags, UFLAG_APART | UFLAG_OBJECT | UFLAG_GLUE_BEFORE);
}
