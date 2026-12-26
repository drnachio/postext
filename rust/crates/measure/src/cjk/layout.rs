//! CJK line breaking, punctuation compression (`fitLine`), justification,
//! segment emission, 孤字 (runt) avoidance, and looseness (#2406 Phase 3B).

use crate::word_measure::{FontSpec, WordMeasureCache};
use postext_shaping::ShaperRegistry;

use super::classes::{
    CjkClass, CjkLineBreakLevel, cjk_break_allowed, cjk_class_of, is_cjk_grapheme, is_enclosed_alphanumeric,
    is_fullwidth_alnum, is_fullwidth_digit, is_label_end_prohibited, is_line_end_prohibited, is_line_start_prohibited,
};
use super::division::Cut;
use super::notes;
use super::punct::{CjkCompositionCfg, CjkHanging, CjkParaStartBracket, PunctSide, may_hang};
use super::units::{
    CjkDashMetrics, CjkSpanIn, CjkUnit, ORIENT_NONE, ORIENT_SIDEWAYS, ORIENT_TCY, ORIENT_UPRIGHT, UFLAG_AKI,
    UFLAG_ATOMIC, UFLAG_AUTO, UFLAG_FIRST_CJK, UFLAG_FOLD, UFLAG_GLUE_BEFORE, UFLAG_HAS_PLACE, UFLAG_HAS_SCALE,
    UFLAG_HAS_SHIFT, UFLAG_KUNTEN, UFLAG_LAST_CJK, UFLAG_NOTE, UFLAG_NOTE_SPACE, UFLAG_NOTE_START, UFLAG_OBJECT,
    UFLAG_OVER, UFLAG_RUBY, UFLAG_RUN, UFLAG_SOLID, UFLAG_URL, UFLAG_ZWSP_BEFORE, UnitKind, is_mark_unit,
};

pub const FIT_EPS: f64 = 1e-6;
const SAME_RATIO: f64 = 1e-9;

// Output flags matching `cjkComposeWasm.ts`.
pub const CJK_LINE_FLAG_IS_LAST: u32 = 1 << 0;
pub const CJK_LINE_FLAG_HAS_SPACE_RATIO: u32 = 1 << 1;
pub const CJK_LINE_FLAG_HAS_LIMIT_RATIO: u32 = 1 << 2;
pub const CJK_LINE_FLAG_RAGGED: u32 = 1 << 3;
pub const CJK_LINE_FLAG_LOOSE: u32 = 1 << 4;

pub const CJK_SEG_FLAG_IS_SPACE: u32 = 1 << 0;
pub const CJK_SEG_FLAG_AUTOSPACE: u32 = 1 << 1;
pub const CJK_SEG_FLAG_BOLD: u32 = 1 << 2;
pub const CJK_SEG_FLAG_ITALIC: u32 = 1 << 3;
pub const CJK_SEG_FLAG_CAPTION_LABEL: u32 = 1 << 4;
pub const CJK_SEG_FLAG_INSERTED: u32 = 1 << 5;
pub const CJK_SEG_FLAG_HAS_TRACKING: u32 = 1 << 6;
pub const CJK_SEG_FLAG_HAS_INK_OFFSET: u32 = 1 << 7;
pub const CJK_SEG_FLAG_HAS_INK_SCALE: u32 = 1 << 8;
pub const CJK_SEG_FLAG_HAS_BASELINE_SHIFT: u32 = 1 << 9;
pub const CJK_SEG_FLAG_TCY: u32 = 1 << 10;
pub const CJK_SEG_FLAG_ORIENT_UPRIGHT: u32 = 1 << 11;
pub const CJK_SEG_FLAG_ORIENT_SIDEWAYS: u32 = 1 << 12;
pub const CJK_SEG_FLAG_HANGS: u32 = 1 << 13;
pub const CJK_SEG_FLAG_TEXT_IN_OUT: u32 = 1 << 14;
/// Text of the upper or the lower row of a folded note.
pub const CJK_SEG_FLAG_UPPER_ROW: u32 = 1 << 15;
pub const CJK_SEG_FLAG_LOWER_ROW: u32 = 1 << 16;
/// A movement along the line without a space. It can go back.
pub const CJK_SEG_FLAG_MOVE: u32 = 1 << 17;

#[derive(Clone, Copy, Debug)]
pub struct LineRange {
    pub start: usize,
    pub end: usize,
    pub hang: bool,
}

#[inline]
fn is_digit_code(c: u16) -> bool {
    (0x30..=0x39).contains(&c) || is_fullwidth_digit(u32::from(c))
}

#[inline]
fn number_glue(a: &CjkUnit, b: &CjkUnit, text: &[u16]) -> bool {
    if a.kind != UnitKind::Text || b.kind != UnitKind::Text {
        return false;
    }
    if b.first == CjkClass::Postfix && a.last_cp(text).is_some_and(is_digit_code) {
        return true;
    }
    a.last == CjkClass::Prefix && b.first_cp(text).is_some_and(is_digit_code)
}

#[inline]
fn is_fullwidth_number_join(cp: u32) -> bool {
    matches!(cp, 0xFF0E | 0xFF0C | 0xFF1A | 0xFF0F)
}

#[inline]
fn fullwidth_unit(u: Option<&CjkUnit>, text: &[u16], test: impl FnOnce(u32) -> bool) -> bool {
    let Some(u) = u else {
        return false;
    };
    u.kind == UnitKind::Text
        && !u.flag(UFLAG_RUN)
        && u.graphemes == 1
        && u.first_cp(text).is_some_and(|c| test(u32::from(c)))
}

#[inline]
fn fullwidth_glue(units: &[CjkUnit], k: usize, text: &[u16]) -> bool {
    let a = &units[k - 1];
    if a.kind != UnitKind::Text || a.flag(UFLAG_RUN) || a.graphemes != 1 {
        return false;
    }
    let Some(ac16) = a.first_cp(text) else {
        return false;
    };
    let ac = u32::from(ac16);
    if !(0xFF0C..=0xFF5A).contains(&ac) {
        return false;
    }
    let b = units.get(k);
    if is_fullwidth_alnum(ac) && fullwidth_unit(b, text, is_fullwidth_alnum) {
        return true;
    }
    if is_fullwidth_digit(ac)
        && fullwidth_unit(b, text, is_fullwidth_number_join)
        && fullwidth_unit(units.get(k + 1), text, is_fullwidth_digit)
    {
        return true;
    }
    is_fullwidth_number_join(ac)
        && fullwidth_unit(b, text, is_fullwidth_digit)
        && k >= 2
        && fullwidth_unit(units.get(k - 2), text, is_fullwidth_digit)
}

#[inline]
fn edge_cp(u: &CjkUnit, is_last: bool, level: CjkLineBreakLevel, text: &[u16]) -> Option<u32> {
    if u.kind != UnitKind::Text || u.text_len == 0 || !level.is_japanese() {
        return None;
    }
    if is_last { u.last_cp(text).map(u32::from) } else { u.first_cp(text).map(u32::from) }
}

#[inline]
pub(super) fn start_prohibited(b: &CjkUnit, level: CjkLineBreakLevel, text: &[u16]) -> bool {
    is_line_start_prohibited(b.first, level, edge_cp(b, false, level, text))
}

#[inline]
fn label_end(a: &CjkUnit, level: CjkLineBreakLevel, text: &[u16], enclosed_as_cjk: bool) -> bool {
    if a.kind != UnitKind::Text
        || !a.flag(UFLAG_LAST_CJK)
        || matches!(level, CjkLineBreakLevel::None | CjkLineBreakLevel::JaLoose)
        || !enclosed_as_cjk
        || a.text_len == 0
    {
        return false;
    }
    let cp = u32::from(text[(a.text_start + a.text_len - 1) as usize]);
    if a.text_len == 1 {
        is_enclosed_alphanumeric(cp)
    } else {
        is_label_end_prohibited(Some(cp), level, enclosed_as_cjk)
    }
}

#[inline]
pub(super) fn end_prohibited(a: &CjkUnit, level: CjkLineBreakLevel, text: &[u16], enclosed_as_cjk: bool) -> bool {
    is_line_end_prohibited(a.last, level, edge_cp(a, true, level, text)) || label_end(a, level, text, enclosed_as_cjk)
}

/// Exact match to `breakOpportunities` in `breaks.ts`.
pub fn break_opportunities(
    units: &[CjkUnit],
    level: CjkLineBreakLevel,
    text: &[u16],
    enclosed_as_cjk: bool,
    out: &mut Vec<u8>,
) {
    out.clear();
    out.resize(units.len(), 0);
    let ja = level.is_japanese();
    let check_label = !matches!(level, CjkLineBreakLevel::None | CjkLineBreakLevel::JaLoose) && enclosed_as_cjk;
    let mut ink: isize = -1;
    for k in 1..units.len() {
        let a = &units[k - 1];
        let b = &units[k];
        if a.kind != UnitKind::Space {
            ink = (k - 1) as isize;
        }
        if b.kind == UnitKind::Space {
            continue;
        }
        // A line never opens with a word space of a note.
        if b.flag(UFLAG_NOTE_SPACE) {
            continue;
        }
        if b.flag(UFLAG_ZWSP_BEFORE) {
            out[k] = 1;
            continue;
        }
        if a.flag(UFLAG_NOTE_SPACE) {
            let word = units[..k].iter().rfind(|u| !u.flag(UFLAG_NOTE_SPACE));
            if word.is_some_and(|p| {
                !number_glue(p, b, text)
                    && !start_prohibited(b, level, text)
                    && !end_prohibited(p, level, text, enclosed_as_cjk)
            }) {
                out[k] = 1;
            }
            continue;
        }
        if a.kind == UnitKind::Space {
            let ok = if ink < 0 {
                true
            } else {
                let p = &units[ink as usize];
                !number_glue(p, b, text)
                    && !start_prohibited(b, level, text)
                    && !end_prohibited(p, level, text, enclosed_as_cjk)
            };
            if ok {
                out[k] = 1;
            }
            continue;
        }
        if b.flag(UFLAG_GLUE_BEFORE) || a.flag(UFLAG_SOLID) || b.flag(UFLAG_SOLID) {
            continue;
        }
        if number_glue(a, b, text) || fullwidth_glue(units, k, text) {
            continue;
        }
        let a_cp = if ja { edge_cp(a, true, level, text) } else { None };
        let b_cp = if ja { edge_cp(b, false, level, text) } else { None };
        if cjk_break_allowed(a.last, a.flag(UFLAG_LAST_CJK), b.first, b.flag(UFLAG_FIRST_CJK), level, a_cp, b_cp)
            && (!check_label || !label_end(a, level, text, enclosed_as_cjk))
        {
            out[k] = 1;
        }
    }
}

#[inline]
fn title_bracket(u: &CjkUnit, spans: &[CjkSpanIn], text: &[u16], open: bool) -> Option<i8> {
    if u.kind != UnitKind::Text || u.graphemes != 1 || u.flag(UFLAG_NOTE) {
        return None;
    }
    if u.text_len == 1 {
        let c = text[u.text_start as usize];
        if open {
            match c {
                0x300A => return Some(0),
                0x3008 => return Some(1),
                0xFE3D => return Some(2),
                0xFE3F => return Some(3),
                _ => {}
            }
        } else {
            match c {
                0x300B => return Some(0),
                0x3009 => return Some(1),
                0xFE3E => return Some(2),
                0xFE40 => return Some(3),
                _ => {}
            }
        }
    }
    let sp = &spans[u.span_idx as usize];
    if sp.inserted && u.first == (if open { CjkClass::Opening } else { CjkClass::Closing }) {
        return Some(-1);
    }
    None
}

/// Exact match to `titleBreaks` in `breaks.ts`. Returns `true` if `out` differs from `breaks`.
/// Titles stand between brackets, or are given when they have none.
pub fn title_breaks(
    units: &[CjkUnit],
    (spans, titles): (&[CjkSpanIn], &[(u32, u32)]),
    text: &[u16],
    breaks: &[u8],
    min: usize,
    out: &mut Vec<u8>,
) -> bool {
    if min <= 1 {
        return false;
    }
    let mut open_stack: Vec<(usize, i8)> = Vec::new();
    let mut modified = false;
    let mut keep = |from: usize, to: usize| {
        let total = units[from..to].iter().filter(|u| u.kind != UnitKind::Space).count();
        let mut before = 0usize;
        for idx in from..to {
            let brk = if modified { out[idx] } else { breaks[idx] };
            if idx > from && brk != 0 && (before < min || total - before < min) {
                if !modified {
                    out.clear();
                    out.extend_from_slice(breaks);
                    modified = true;
                }
                out[idx] = 0;
            }
            if units[idx].kind != UnitKind::Space {
                before += 1;
            }
        }
    };
    for (k, u) in units.iter().enumerate() {
        if let Some(o) = title_bracket(u, spans, text, true) {
            open_stack.push((k, o));
            continue;
        }
        let Some(c) = title_bracket(u, spans, text, false) else {
            continue;
        };
        let mut q = open_stack.len() as isize - 1;
        while q >= 0 && open_stack[q as usize].1 != c {
            q -= 1;
        }
        if q < 0 {
            continue;
        }
        let from = open_stack[q as usize].0 + 1;
        open_stack.truncate(q as usize);
        keep(from, k);
    }
    for &(start, end) in titles {
        let at = |to: u32| units.partition_point(|u| u.text_start < to);
        // The gap before a Western word is not part of the title.
        let gap = units[at(start)..].iter().take_while(|u| u.flag(UFLAG_AUTO)).count();
        keep(at(start) + gap, at(end).max(at(start) + gap));
    }
    modified
}

#[inline]
pub(super) fn is_letter_edge(u: &CjkUnit, is_last: bool) -> bool {
    if u.kind == UnitKind::Space {
        return false;
    }
    let cls = if is_last { u.last } else { u.first };
    matches!(cls, CjkClass::Ideograph | CjkClass::Iteration | CjkClass::Western | CjkClass::Prefix | CjkClass::Postfix)
}

/// Exact match to `keepAllBreaks` in `breaks.ts`.
pub fn keep_all_breaks(units: &[CjkUnit], breaks: &[u8], out: &mut Vec<u8>) {
    out.clear();
    out.extend_from_slice(breaks);
    for k in 1..units.len() {
        if out[k] == 0 {
            continue;
        }
        let mut a = &units[k - 1];
        let b = &units[k];
        if b.flag(UFLAG_ZWSP_BEFORE) || a.flag(UFLAG_NOTE_SPACE) {
            continue;
        }
        if a.kind == UnitKind::Space {
            if !(a.flag(UFLAG_AUTO) && a.text_len == 0) || k < 2 {
                continue;
            }
            a = &units[k - 2];
        }
        if is_letter_edge(a, true) && is_letter_edge(b, false) {
            out[k] = 0;
        }
    }
}

/// Exact match to `paragraphStartIndent` in `paragraph.ts`.
pub fn paragraph_start_indent(units: &mut [CjkUnit], indent_px: f64, c: &CjkCompositionCfg) -> f64 {
    if c.para_start_bracket == CjkParaStartBracket::None || indent_px <= 0.0 {
        return indent_px;
    }
    let Some(f) = units.iter().position(|u| u.kind != UnitKind::Space) else {
        return indent_px;
    };
    let u = &mut units[f];
    if !u.punct.valid || u.first != CjkClass::Opening {
        return indent_px;
    }
    let lead = u.punct.blank - u.punct.cut_start;
    if lead > 0.0 && u.punct.side == PunctSide::Start {
        u.punct.cut_start += lead;
        u.width -= lead;
    }
    match c.para_start_bracket {
        CjkParaStartBracket::Flush => 0.0,
        CjkParaStartBracket::Half => (indent_px - u.width).max(0.0),
        CjkParaStartBracket::Indent | CjkParaStartBracket::None => indent_px,
    }
}

#[inline]
fn line_measure_at(measures: &[f64], li: usize) -> f64 {
    if measures.is_empty() {
        0.0
    } else if li < measures.len() {
        measures[li]
    } else {
        measures[measures.len() - 1]
    }
}

#[inline]
fn line_indent_at(indents: &[f64], li: usize) -> f64 {
    if indents.is_empty() {
        0.0
    } else if li < indents.len() {
        indents[li]
    } else {
        indents[indents.len() - 1]
    }
}

#[inline]
fn fit_lead(u: &CjkUnit, c: &CjkCompositionCfg) -> f64 {
    if u.punct.valid { u.punct.line_edge_cut(c, true, false) } else { 0.0 }
}

#[inline]
fn fit_tail(u: &CjkUnit, c: &CjkCompositionCfg) -> f64 {
    if u.punct.valid { u.punct.line_edge_cut(c, false, true) } else { 0.0 }
}

#[inline]
fn fit_give(u: &CjkUnit, at_start: bool, at_end: bool, c: &CjkCompositionCfg, dash_metrics: &[CjkDashMetrics]) -> f64 {
    if u.kind == UnitKind::Space {
        if u.flag(UFLAG_AKI) {
            return 0.0;
        }
        let em = dash_metrics.get(usize::from(u.font_slot)).map_or(16.0, |d| d.em);
        let floor = if u.flag(UFLAG_AUTO) { em / 8.0 } else { em / 4.0 };
        return (u.width - floor).max(0.0);
    }
    if !u.punct.valid {
        return 0.0;
    }
    if !at_start && !at_end {
        return u.punct.shrink_cap(c, false);
    }
    let mut b = u.punct;
    b.apply_line_edges(c, at_start, at_end);
    b.shrink_cap(c, c.is_jlreq() && at_end)
}

#[inline]
fn fit_hangs(units: &[CjkUnit], k: usize, text: &[u16], c: &CjkCompositionCfg) -> bool {
    let u = &units[k];
    if u.kind != UnitKind::Text
        || u.flag(UFLAG_RUN | UFLAG_RUBY | UFLAG_NOTE | UFLAG_KUNTEN)
        || u.graphemes != 1
        || u.text_len != 1
    {
        return false;
    }
    let cp = text[u.text_start as usize];
    if !may_hang(cp, u.first, c) {
        return false;
    }
    if k > 0 && is_mark_unit(&units[k - 1]) {
        return false;
    }
    k + 1 >= units.len() || !is_mark_unit(&units[k + 1])
}

#[inline]
fn group_end(units: &[CjkUnit], breaks: &[u8], k: usize) -> isize {
    let n = units.len();
    for q in k..k + 6 {
        if q + 1 >= n {
            return q as isize;
        }
        if units[q + 1].kind == UnitKind::Space {
            let mut r = q + 1;
            while r < n && units[r].kind == UnitKind::Space {
                r += 1;
            }
            return if r >= n || breaks[r] != 0 { q as isize } else { -1 };
        }
        if breaks[q + 1] != 0 {
            return q as isize;
        }
    }
    -1
}

/// Exact match to `breakUnits` in `breakUnits.ts`.
/// Returns `false` if a URL or overflowing Western run needs JS `cutAtJoint`/`divideRun`.
#[allow(clippy::too_many_arguments)]
pub(super) fn break_units(
    units: &[CjkUnit],
    breaks: &[u8],
    emergency: Option<&[u8]>,
    measures: &[f64],
    reserve: f64,
    text: &[u16],
    dash_metrics: &[CjkDashMetrics],
    c: &CjkCompositionCfg,
    stop: Option<(usize, usize)>,
    pull: Option<usize>,
    out: &mut Vec<LineRange>,
    cut: &mut Cut<'_>,
) -> bool {
    out.clear();
    let n = units.len();
    let has_fit = !c.is_plain();
    let mut i = 0usize;
    let mut li = 0usize;
    loop {
        while i < n && units[i].kind == UnitKind::Space {
            i += 1;
        }
        if i >= n {
            break;
        }
        let max = line_measure_at(measures, li) - reserve;
        let mut w = if units[i].flag(UFLAG_RUBY) { units[i].place[0] } else { 0. };
        let end_growth = |k: usize| {
            if units[k].flag(UFLAG_RUBY) && (k + 1 >= n || breaks[k + 1] != 0 || units[k + 1].kind == UnitKind::Space) {
                units[k].place[1]
            } else {
                0.
            }
        };
        let mut last_break: isize = -1;
        let mut end: isize = -1;
        let mut hang = false;
        let mut give = 0.0_f64;
        // First character of the note on this line and the width before it.
        let mut note = (0, 0.);

        for k in i..n {
            if let Some((stop_li, stop_at)) = stop
                && stop_li == li
                && k >= stop_at
            {
                end = k as isize;
                break;
            }
            let u = &units[k];
            if k > i && breaks[k] == 2 {
                end = k as isize;
                break;
            }
            if k > i && breaks[k] != 0 {
                last_break = k as isize;
            }
            if u.flag(UFLAG_NOTE) {
                if k == i || u.flag(UFLAG_NOTE_START) {
                    note = (k, w);
                }
                let (_, upper, lower) = notes::split(&units[note.0..=k]);
                let folded = note.1 + upper.max(lower);
                if folded <= max + FIT_EPS {
                    w = folded;
                    continue;
                }
            }
            let lead = if has_fit && k == i { fit_lead(u, c) } else { 0.0 };
            let tail = if has_fit { fit_tail(u, c) } else { 0.0 };
            if !u.flag(UFLAG_NOTE) && w + u.width - lead - tail + end_growth(k) <= max + FIT_EPS {
                w += u.width - lead;
                if has_fit {
                    give += fit_give(u, k == i, false, c, dash_metrics);
                }
                continue;
            }
            if has_fit && k > i && u.kind != UnitKind::Space && !u.flag(UFLAG_NOTE) {
                let can_hang = c.hanging != CjkHanging::None
                    && group_end(units, breaks, k) == k as isize
                    && fit_hangs(units, k, text, c);
                if can_hang && c.hanging == CjkHanging::Force {
                    end = (k + 1) as isize;
                    hang = true;
                    break;
                }
                let m = if pull == Some(li) {
                    (n - 1) as isize
                } else if breaks[k] != 0 {
                    -1
                } else {
                    group_end(units, breaks, k)
                };
                if m >= k as isize {
                    let m_usize = m as usize;
                    let mut width = w;
                    let mut room = give;
                    for (q, uq) in units.iter().enumerate().take(m_usize + 1).skip(k) {
                        let t = if q == m_usize { fit_tail(uq, c) - end_growth(q) } else { 0.0 };
                        width += uq.width - t;
                        room += fit_give(uq, false, q == m_usize, c, dash_metrics);
                    }
                    if width - room <= max + FIT_EPS {
                        end = (m_usize + 1) as isize;
                        break;
                    }
                }
                if can_hang {
                    end = (k + 1) as isize;
                    hang = true;
                    break;
                }
            }
            if u.kind == UnitKind::Space {
                let mut m = k + 1;
                while m < n && units[m].kind == UnitKind::Space {
                    m += 1;
                }
                if m >= n || breaks[m] != 0 {
                    end = k as isize;
                    break;
                }
            }
            // The host cuts an address that passes the line at a joint.
            if u.flag(UFLAG_URL) && cut.ask(u, li, max - w) {
                return false;
            }
            if k > i && breaks[k] != 0 {
                end = k as isize;
                break;
            }
            if last_break > i as isize {
                end = last_break;
                break;
            }
            if k == i {
                if u.flag(UFLAG_RUN) && !u.flag(UFLAG_ATOMIC) {
                    // Single Western run wider than the line: fall back to JS `divideRun`.
                    return false;
                }
                end = (k + 1) as isize;
                break;
            }
            if let Some(em_breaks) = emergency {
                let mut q = k;
                while q > i && em_breaks[q] == 0 {
                    q -= 1;
                }
                if q > i {
                    end = q as isize;
                    break;
                }
            }
            end = k as isize;
            break;
        }
        let final_end = if end < 0 { n } else { end as usize };
        out.push(LineRange { start: i, end: final_end, hang });
        i = final_end;
        li += 1;
    }
    true
}

#[inline]
fn jlreq_fixed(cls: CjkClass) -> bool {
    matches!(cls, CjkClass::Pause | CjkClass::Stop | CjkClass::Interpunct | CjkClass::IdeoSpace)
}

#[inline]
fn gap_stretches(a: &CjkUnit, b: &CjkUnit, jlreq: bool) -> bool {
    if a.kind != UnitKind::Text || b.kind == UnitKind::Space {
        return false;
    }
    // Nothing opens after an object. The gap before one can.
    if b.flag(UFLAG_GLUE_BEFORE) || a.flag(UFLAG_ATOMIC | UFLAG_OBJECT) {
        return false;
    }
    if matches!(a.last, CjkClass::Connector | CjkClass::Solidus)
        || matches!(b.first, CjkClass::Connector | CjkClass::Solidus)
    {
        return false;
    }
    if !a.flag(UFLAG_LAST_CJK) && !b.flag(UFLAG_FIRST_CJK) {
        return false;
    }
    if a.last == b.first && matches!(a.last, CjkClass::Dash | CjkClass::Ellipsis) {
        return false;
    }
    if jlreq
        && (a.last == CjkClass::Opening || b.first == CjkClass::Closing || jlreq_fixed(a.last) || jlreq_fixed(b.first))
    {
        return false;
    }
    true
}

/// Share `amount` among `caps` equally, none past its cap (exact match to `spread` in `composeLine.ts`).
fn spread(amount: f64, caps: &[f64], takes: &mut Vec<f64>, order: &mut Vec<usize>) {
    let n = caps.len();
    takes.clear();
    takes.resize(n, 0.0);
    order.clear();
    order.extend(0..n);
    order.sort_by(|&a, &b| caps[a].total_cmp(&caps[b]));
    let mut rest = amount;
    for (o, &i) in order.iter().enumerate().take(n) {
        if rest <= 1e-12 {
            break;
        }
        let take = caps[i].min(rest / ((n - o) as f64));
        takes[i] = take;
        rest -= take;
    }
}

/// Exact match to `fitLine` in `composeLine.ts`.
#[allow(clippy::too_many_arguments)]
fn fit_line(
    us: &mut Vec<CjkUnit>,
    units: &[CjkUnit],
    range: LineRange,
    last_k: usize,
    is_last: bool,
    measure: f64,
    text: &[u16],
    dash_metrics: &[CjkDashMetrics],
    c: &CjkCompositionCfg,
) -> Option<CjkUnit> {
    let mut hang: Option<CjkUnit> = None;
    let jlreq = c.is_jlreq();
    if us.len() > 1 {
        let forced = c.hanging == CjkHanging::Force && !is_last && fit_hangs(units, last_k, text, c);
        if range.hang || forced {
            let mut h = us.pop().unwrap();
            if h.punct.valid {
                h.width -= h.punct.apply_line_edges(c, false, true);
                if jlreq {
                    let bl = h.punct.blank;
                    h.width -= h.punct.shrink(bl, true);
                }
            }
            hang = Some(h);
            while us.last().is_some_and(|u| u.kind == UnitKind::Space) {
                us.pop();
            }
        }
    }
    if us.is_empty() {
        return hang;
    }
    if fit_lead(&us[0], c) != 0.0 {
        let cut = us[0].punct.apply_line_edges(c, true, false);
        us[0].width -= cut;
    }
    let last_idx = us.len() - 1;
    if fit_tail(&us[last_idx], c) != 0.0 {
        let cut = us[last_idx].punct.apply_line_edges(c, false, true);
        us[last_idx].width -= cut;
    }
    let mut over = -measure;
    for u in us.iter() {
        over += u.width;
    }
    if over <= FIT_EPS {
        return hang;
    }

    let last = us.len() - 1;
    let mut members: Vec<usize> = Vec::new();
    let mut caps: Vec<f64> = Vec::new();
    let mut takes: Vec<f64> = Vec::new();
    let mut order: Vec<usize> = Vec::new();

    for step in 1u8..=6u8 {
        if over <= FIT_EPS {
            break;
        }
        members.clear();
        caps.clear();
        for (j, u) in us.iter().enumerate() {
            let at_end = jlreq && j == last;
            let st = if u.kind == UnitKind::Space {
                if u.flag(UFLAG_AKI) {
                    0
                } else if u.flag(UFLAG_AUTO) {
                    if jlreq { 6 } else { 5 }
                } else {
                    1
                }
            } else if !u.punct.valid {
                0
            } else if jlreq {
                u.punct.jlreq_shrink_step(at_end)
            } else {
                u.punct.shrink_step()
            };
            if st != step {
                continue;
            }
            let cap = fit_give(u, false, at_end, c, dash_metrics);
            if cap <= 0.0 {
                continue;
            }
            members.push(j);
            caps.push(cap);
        }
        if members.is_empty() {
            continue;
        }
        if jlreq && (step == 2 || step == 3) {
            takes.clear();
            takes.extend_from_slice(&caps);
        } else {
            spread(over, &caps, &mut takes, &mut order);
        }
        for m in 0..members.len() {
            let take = takes[m];
            if take <= 0.0 {
                continue;
            }
            let j = members[m];
            let at_end = jlreq && j == last;
            let u = &mut us[j];
            let given = if u.punct.valid { u.punct.shrink(take, at_end) } else { take };
            u.width -= given;
            over -= given;
        }
    }
    hang
}

#[inline]
fn ratios_of(room: f64, own_spaces: f64, space_count: usize, normal_space_width: f64) -> (Option<f64>, Option<f64>) {
    if normal_space_width <= 0.0 || normal_space_width.is_nan() || space_count == 0 {
        return (None, None);
    }
    let sc = space_count as f64;
    let ratio = room / sc / normal_space_width;
    let limit = 1.0 + (room - own_spaces) / (sc * normal_space_width);
    if (limit - ratio).abs() > SAME_RATIO { (Some(ratio), Some(limit)) } else { (Some(ratio), None) }
}

#[inline]
fn ink_offset_of(u: &CjkUnit, grapheme: usize) -> Option<f64> {
    let cut_start = if u.punct.valid { u.punct.cut_start } else { 0.0 };
    if u.flag(UFLAG_HAS_PLACE) {
        return Some(u.place[grapheme] - cut_start);
    }
    if u.punct.valid && u.punct.cut() > 0.0 {
        return Some(if cut_start > 0.0 { -cut_start } else { 0.0 });
    }
    None
}

/// Output buffers populated by `compose_all_lines`.
pub struct EmitBuffers {
    pub lines_u32: Vec<u32>,
    pub lines_f64: Vec<f64>,
    pub segs_u32: Vec<u32>,
    pub segs_f64: Vec<f64>,
    pub out_text: Vec<u16>,
    pub line_units: Vec<CjkUnit>,
    pub stretches: Vec<u8>,
    /// Final annotation placements in logical order for native consumers.
    /// The five legacy segment arrays retain their original format.
    pub readings: Vec<super::ruby::Placement>,
}

impl Default for EmitBuffers {
    fn default() -> Self {
        Self::new()
    }
}

impl EmitBuffers {
    pub fn new() -> Self {
        Self {
            lines_u32: Vec::new(),
            lines_f64: Vec::new(),
            segs_u32: Vec::new(),
            segs_f64: Vec::new(),
            out_text: Vec::new(),
            line_units: Vec::new(),
            stretches: Vec::new(),
            readings: Vec::new(),
        }
    }

    pub fn clear_outputs(&mut self) {
        self.lines_u32.clear();
        self.lines_f64.clear();
        self.segs_u32.clear();
        self.segs_f64.clear();
        self.out_text.clear();
        self.readings.clear();
    }
}

/// Summary returned by `compose_all_lines` for runt/looseness checks.
pub struct ComposeSummary {
    pub any_loose: bool,
    pub last_line_one_char: bool,
}

#[inline]
fn is_js_trim_ws(c: u16) -> bool {
    c == 0x20
        || (0x09..=0x0D).contains(&c)
        || matches!(c, 0x00A0 | 0x1680 | 0x2000..=0x200A | 0x2028 | 0x2029 | 0x202F | 0x205F | 0x3000 | 0xFEFF)
}

/// Exact match to `endsOnOneCharacter` in `paragraph.ts`.
fn check_last_line_one_char(
    line_count: usize,
    seg_start: usize,
    seg_count: usize,
    segs_u32: &[u32],
    text: &[u16],
    out_text: &[u16],
    enclosed_as_cjk: bool,
) -> bool {
    if line_count < 2 {
        return false;
    }
    let mut chars: Vec<u16> = Vec::new();
    for si in 0..seg_count {
        let su = (seg_start + si) * 3;
        let t_start = segs_u32[su] as usize;
        let t_len = segs_u32[su + 1] as usize;
        let s_flags = segs_u32[su + 2];
        if t_len == 0 {
            continue;
        }
        if (s_flags & CJK_SEG_FLAG_TEXT_IN_OUT) != 0 {
            chars.extend_from_slice(&out_text[t_start..t_start + t_len]);
        } else {
            chars.extend_from_slice(&text[t_start..t_start + t_len]);
        }
    }
    let mut lo = 0;
    let mut hi = chars.len();
    while lo < hi && is_js_trim_ws(chars[lo]) {
        lo += 1;
    }
    while hi > lo && is_js_trim_ws(chars[hi - 1]) {
        hi -= 1;
    }
    let trimmed = &chars[lo..hi];
    let mut n = trimmed.len();
    if n == 0 {
        return false;
    }
    while n > 1
        && is_line_start_prohibited(
            cjk_class_of(u32::from(trimmed[n - 1]), enclosed_as_cjk),
            CjkLineBreakLevel::Basic,
            None,
        )
    {
        n -= 1;
    }
    if n != 1 {
        return false;
    }
    let cp0 = u32::from(trimmed[0]);
    is_cjk_grapheme(cp0, enclosed_as_cjk) && cjk_class_of(cp0, enclosed_as_cjk) == CjkClass::Ideograph
}

/// Composes all `ranges` into `bufs` (`lines_u32`, `lines_f64`, `segs_u32`, `segs_f64`).
/// Returns `None` if a horizontal run split needs an unmeasurable slice (fallback to JS).
#[allow(clippy::too_many_arguments)]
pub fn compose_all_lines(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    units: &[CjkUnit],
    ranges: &[LineRange],
    spans: &[CjkSpanIn],
    text: &[u16],
    fonts: &[FontSpec],
    dash_metrics: &[CjkDashMetrics],
    measures: &[f64],
    indents: &[f64],
    c: &CjkCompositionCfg,
    justify_align: bool,
    letter_spacing_px: f64,
    em: f64,
    cap: f64,
    normal_space: f64,
    bufs: &mut EmitBuffers,
) -> Option<ComposeSummary> {
    compose_with_readings(
        reg,
        word_cache,
        units,
        ranges,
        spans,
        text,
        fonts,
        dash_metrics,
        measures,
        indents,
        c,
        justify_align,
        letter_spacing_px,
        em,
        cap,
        normal_space,
        &super::ruby::Plan::default(),
        bufs,
    )
}

/// Replaces the characters of each note on a line by one unit for both rows.
fn fold_notes(line: &mut Vec<CjkUnit>) {
    let mut at = 0;
    while let Some(from) = line[at..].iter().position(|u| u.flag(UFLAG_NOTE)).map(|i| at + i) {
        let to = notes::end(line, from);
        let (_, upper, lower) = notes::split(&line[from..to]);
        let last = line[to - 1];
        let mut fold = CjkUnit {
            text_len: last.text_start + last.text_len - line[from].text_start,
            width: upper.max(lower),
            graphemes: line[from..to].iter().map(|u| u.graphemes).sum(),
            last: last.last,
            orient: ORIENT_NONE,
            ..line[from]
        };
        fold.flags = UFLAG_FOLD | (fold.flags & UFLAG_FIRST_CJK) | (last.flags & UFLAG_LAST_CJK);
        line[from] = fold;
        line.drain(from + 1..to);
        at = from + 1;
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn compose_with_readings(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    units: &[CjkUnit],
    ranges: &[LineRange],
    spans: &[CjkSpanIn],
    text: &[u16],
    fonts: &[FontSpec],
    dash_metrics: &[CjkDashMetrics],
    measures: &[f64],
    indents: &[f64],
    c: &CjkCompositionCfg,
    justify_align: bool,
    letter_spacing_px: f64,
    em: f64,
    cap: f64,
    normal_space: f64,
    plan: &super::ruby::Plan<'_>,
    bufs: &mut EmitBuffers,
) -> Option<ComposeSummary> {
    bufs.clear_outputs();
    let num_lines = ranges.len();
    bufs.lines_u32.reserve(num_lines * 3);
    bufs.lines_f64.reserve(num_lines * 4);
    let has_fit = !c.is_plain();
    let jlreq = has_fit && c.is_jlreq();
    let mut any_loose = false;

    for (li, &range) in ranges.iter().enumerate() {
        let is_last = li + 1 == num_lines;
        let start = range.start;
        let mut end = range.end;
        while end > start && units[end - 1].kind == UnitKind::Space {
            end -= 1;
        }
        bufs.line_units.clear();
        bufs.line_units.extend_from_slice(&units[start..end]);
        plan.line(&mut bufs.line_units, &mut bufs.readings)?;
        fold_notes(&mut bufs.line_units);
        let last_k = end.saturating_sub(1);
        let measure = line_measure_at(measures, li);
        let hang = if has_fit {
            fit_line(&mut bufs.line_units, units, range, last_k, is_last, measure, text, dash_metrics, c)
        } else {
            None
        };

        let justify = justify_align && !is_last;
        let mut space_width: Option<f64> = None;
        let mut tracking = 0.0_f64;
        let mut loose = false;
        let mut space_ratio: Option<f64> = None;
        let mut space_limit_ratio: Option<f64> = None;
        let mut ragged = false;

        let u_len = bufs.line_units.len();
        bufs.stretches.clear();
        bufs.stretches.resize(u_len, 0);

        if justify {
            let mut content = 0.0_f64;
            let mut spaces = 0usize;
            let mut natural = 0.0_f64;
            let mut widest = 0.0_f64;
            let mut gaps = 0usize;
            let mut autos: Vec<usize> = Vec::new();
            for j in 0..u_len {
                let u = &bufs.line_units[j];
                content += u.width;
                if u.kind == UnitKind::Space && u.flag(UFLAG_AKI) {
                    bufs.stretches[j] = 0;
                    continue;
                }
                if u.kind == UnitKind::Space && u.flag(UFLAG_AUTO) {
                    autos.push(j);
                } else if u.kind == UnitKind::Space {
                    spaces += 1;
                    natural += u.width;
                    if u.width > widest {
                        widest = u.width;
                    }
                }
                // The gap round a call over the line belongs to the
                // characters on its sides, and opens after it.
                let before = if u.flag(UFLAG_OVER) { j.checked_sub(1).map(|i| &bufs.line_units[i]) } else { Some(u) };
                let s = j + 1 < u_len
                    && !bufs.line_units[j + 1].flag(UFLAG_OVER)
                    && before.is_some_and(|a| gap_stretches(a, &bufs.line_units[j + 1], jlreq))
                    && !plan.joined(u, &bufs.line_units[j + 1]);
                bufs.stretches[j] = u8::from(s);
                if s {
                    gaps += 1;
                }
            }
            let mut slack = measure - content;
            if slack > FIT_EPS {
                let auto_len = autos.len();
                if gaps > 0 || auto_len > 0 {
                    if spaces > 0 {
                        let sw = widest.max(((natural + slack) / (spaces as f64)).min((em / 2.0).max(widest)));
                        space_width = Some(sw);
                        slack -= sw * (spaces as f64) - natural;
                        let (sr, slr) = ratios_of(sw * (spaces as f64), natural, spaces, normal_space);
                        space_ratio = sr;
                        space_limit_ratio = slr;
                    }
                    if !autos.is_empty() && slack > FIT_EPS {
                        let caps: Vec<f64> = autos
                            .iter()
                            .map(|&j| {
                                let u = &bufs.line_units[j];
                                let uem = dash_metrics.get(usize::from(u.font_slot)).map_or(16.0, |d| d.em);
                                (uem / 2.0 - u.width).max(0.0)
                            })
                            .collect();
                        let mut takes = Vec::new();
                        let mut order = Vec::new();
                        spread(slack, &caps, &mut takes, &mut order);
                        for (m, &j) in autos.iter().enumerate() {
                            let take = takes[m];
                            if take > 0.0 {
                                bufs.line_units[j].width += take;
                                slack -= take;
                            }
                        }
                    }
                    if slack > FIT_EPS {
                        tracking = slack / ((gaps + auto_len) as f64);
                        if tracking > cap + 1e-9 {
                            tracking = cap;
                            loose = true;
                        }
                        for &j in &autos {
                            bufs.line_units[j].width += tracking;
                        }
                    }
                } else {
                    let has_cjk = bufs
                        .line_units
                        .iter()
                        .any(|u| u.kind == UnitKind::Text && (u.flag(UFLAG_FIRST_CJK) || u.flag(UFLAG_LAST_CJK)));
                    if spaces > 0 && has_cjk {
                        space_width = Some((natural + slack) / (spaces as f64));
                    } else if spaces > 0 {
                        let (sr, slr) = ratios_of(natural + slack, natural, spaces, normal_space);
                        space_ratio = sr;
                        space_limit_ratio = slr;
                    } else if has_cjk {
                        loose = true;
                    } else {
                        ragged = true;
                    }
                }
            }
        }
        if loose {
            any_loose = true;
        }

        // Emit segments for this line with exact `addText` merging.
        let seg_start = bufs.segs_u32.len() / 3;

        struct MergeState {
            last_seg_idx: Option<usize>,
            last_style_key: u32,
            last_track: Option<f64>,
            last_orient: u8,
            last_cell: f64,
        }
        let mut ms =
            MergeState { last_seg_idx: None, last_style_key: 0, last_track: None, last_orient: 0, last_cell: 0.0 };

        #[allow(clippy::too_many_arguments)]
        fn push_raw_seg(
            segs_u32: &mut Vec<u32>,
            segs_f64: &mut Vec<f64>,
            t_start: u32,
            t_len: u32,
            s_flags: u32,
            width: f64,
            t_val: f64,
            ink_val: f64,
            scale_val: f64,
            shift_val: f64,
        ) {
            segs_u32.push(t_start);
            segs_u32.push(t_len);
            segs_u32.push(s_flags);
            segs_f64.push(width);
            segs_f64.push(t_val);
            segs_f64.push(ink_val);
            segs_f64.push(scale_val);
            segs_f64.push(shift_val);
        }

        fn make_text_seg_flags_and_vals(
            spans: &[CjkSpanIn],
            u: &CjkUnit,
            t_opt: Option<f64>,
            grapheme: usize,
            hangs: bool,
        ) -> (u32, f64, f64, f64, f64) {
            let sp = &spans[u.span_idx as usize];
            let mut f: u32 = 0;
            if sp.bold {
                f |= CJK_SEG_FLAG_BOLD;
            }
            if sp.italic {
                f |= CJK_SEG_FLAG_ITALIC;
            }
            if sp.caption_label {
                f |= CJK_SEG_FLAG_CAPTION_LABEL;
            }
            if sp.inserted {
                f |= CJK_SEG_FLAG_INSERTED;
            }
            let t_val = if let Some(t) = t_opt {
                f |= CJK_SEG_FLAG_HAS_TRACKING;
                t
            } else {
                0.0
            };
            let ink_val = if let Some(ink) = ink_offset_of(u, grapheme) {
                f |= CJK_SEG_FLAG_HAS_INK_OFFSET;
                ink
            } else {
                0.0
            };
            let scale_val = if u.flag(UFLAG_HAS_SCALE) {
                f |= CJK_SEG_FLAG_HAS_INK_SCALE;
                u.scale
            } else {
                0.0
            };
            let shift_val = if u.flag(UFLAG_HAS_SHIFT) {
                f |= CJK_SEG_FLAG_HAS_BASELINE_SHIFT;
                u.shift
            } else {
                0.0
            };
            match u.orient {
                ORIENT_TCY => f |= CJK_SEG_FLAG_TCY,
                ORIENT_UPRIGHT => f |= CJK_SEG_FLAG_ORIENT_UPRIGHT,
                ORIENT_SIDEWAYS => f |= CJK_SEG_FLAG_ORIENT_SIDEWAYS,
                _ => {}
            }
            if hangs {
                f |= CJK_SEG_FLAG_HANGS;
            }
            (f, t_val, ink_val, scale_val, shift_val)
        }

        #[allow(clippy::too_many_arguments)]
        fn add_text(
            bufs: &mut EmitBuffers,
            spans: &[CjkSpanIn],
            text: &[u16],
            ms: &mut MergeState,
            u: &CjkUnit,
            t_start: u32,
            t_len: u32,
            width: f64,
            t_opt: Option<f64>,
        ) {
            let mergeable = !u.flag(UFLAG_RUN | UFLAG_ATOMIC | UFLAG_RUBY | UFLAG_NOTE_SPACE | UFLAG_KUNTEN)
                && u.graphemes == 1
                && !(u.punct.valid && u.punct.cut() > 0.0)
                && !u.flag(UFLAG_HAS_PLACE)
                && u.orient != ORIENT_TCY;
            if mergeable
                && let Some(prev_idx) = ms.last_seg_idx
                && ms.last_style_key == u.style_key
                && ms.last_track == t_opt
                && ms.last_orient == u.orient
                && (ms.last_cell - width).abs() < 1e-3
            {
                let su = prev_idx * 3;
                let sf = prev_idx * 5;
                let prev_flags = bufs.segs_u32[su + 2];
                let prev_start = bufs.segs_u32[su];
                let prev_len = bufs.segs_u32[su + 1];
                if (prev_flags & CJK_SEG_FLAG_TEXT_IN_OUT) == 0 && prev_start + prev_len == t_start {
                    bufs.segs_u32[su + 1] = prev_len + t_len;
                } else {
                    if (prev_flags & CJK_SEG_FLAG_TEXT_IN_OUT) == 0 {
                        let out_off = bufs.out_text.len() as u32;
                        let ps = prev_start as usize;
                        bufs.out_text.extend_from_slice(&text[ps..ps + prev_len as usize]);
                        bufs.segs_u32[su] = out_off;
                        bufs.segs_u32[su + 2] = prev_flags | CJK_SEG_FLAG_TEXT_IN_OUT;
                    }
                    let ts = t_start as usize;
                    bufs.out_text.extend_from_slice(&text[ts..ts + t_len as usize]);
                    bufs.segs_u32[su + 1] = prev_len + t_len;
                }
                bufs.segs_f64[sf] += width;
                return;
            }
            let (s_flags, t_val, ink_val, scale_val, shift_val) =
                make_text_seg_flags_and_vals(spans, u, t_opt, 0, false);
            let idx = bufs.segs_u32.len() / 3;
            push_raw_seg(
                &mut bufs.segs_u32,
                &mut bufs.segs_f64,
                t_start,
                t_len,
                s_flags,
                width,
                t_val,
                ink_val,
                scale_val,
                shift_val,
            );
            if mergeable {
                ms.last_seg_idx = Some(idx);
                ms.last_style_key = u.style_key;
                ms.last_track = t_opt;
                ms.last_orient = u.orient;
                ms.last_cell = width;
            } else {
                ms.last_seg_idx = None;
            }
        }

        for j in 0..u_len {
            let u = bufs.line_units[j];
            if u.kind == UnitKind::Space && (u.flag(UFLAG_AUTO) || u.flag(UFLAG_AKI)) {
                push_raw_seg(
                    &mut bufs.segs_u32,
                    &mut bufs.segs_f64,
                    u.text_start,
                    u.text_len,
                    CJK_SEG_FLAG_IS_SPACE | CJK_SEG_FLAG_AUTOSPACE,
                    u.width,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                );
                ms.last_seg_idx = None;
                continue;
            }
            if u.kind == UnitKind::Space {
                let sw = space_width.unwrap_or(u.width);
                push_raw_seg(
                    &mut bufs.segs_u32,
                    &mut bufs.segs_f64,
                    u.text_start,
                    u.text_len,
                    CJK_SEG_FLAG_IS_SPACE,
                    sw,
                    0.0,
                    0.0,
                    0.0,
                    0.0,
                );
                ms.last_seg_idx = None;
                continue;
            }

            let gap = if tracking > 0.0 && bufs.stretches[j] != 0 && !u.flag(UFLAG_ATOMIC) { tracking } else { 0.0 };
            if u.flag(UFLAG_FOLD) {
                // The pen returns to the start of the note for its lower
                // row and then leaves by the end of the wider one.
                let from = units.partition_point(|v| v.text_start < u.text_start);
                let part = &units[from..];
                let part = &part[..part.partition_point(|v| v.text_start < u.text_start + u.text_len)];
                let (at, upper, lower) = notes::split(part);
                let rows = [
                    (&part[..at], CJK_SEG_FLAG_UPPER_ROW, if at < part.len() { -upper } else { u.width - upper + gap }),
                    (&part[at..], CJK_SEG_FLAG_LOWER_ROW, u.width - lower + gap),
                ];
                for (row, flag, step) in rows {
                    let Some(end) = row.last().map(|v| v.text_start + v.text_len) else { continue };
                    ms.last_seg_idx = None;
                    let first = bufs.segs_u32.len() / 3;
                    for v in row {
                        add_text(bufs, spans, text, &mut ms, v, v.text_start, v.text_len, v.width, None);
                    }
                    for seg in first..bufs.segs_u32.len() / 3 {
                        bufs.segs_u32[seg * 3 + 2] |= flag;
                    }
                    if step != 0. {
                        push_raw_seg(
                            &mut bufs.segs_u32,
                            &mut bufs.segs_f64,
                            end,
                            0,
                            CJK_SEG_FLAG_AUTOSPACE | CJK_SEG_FLAG_MOVE,
                            step,
                            0.,
                            0.,
                            0.,
                            0.,
                        );
                    }
                }
                ms.last_seg_idx = None;
            } else if u.flag(UFLAG_KUNTEN) {
                let extra = u.full_width;
                add_text(bufs, spans, text, &mut ms, &u, u.text_start, u.text_len, u.width - extra, None);
                if extra + gap > 0. {
                    push_raw_seg(
                        &mut bufs.segs_u32,
                        &mut bufs.segs_f64,
                        u.text_start + u.text_len,
                        0,
                        CJK_SEG_FLAG_IS_SPACE | CJK_SEG_FLAG_AUTOSPACE,
                        extra + gap,
                        0.,
                        0.,
                        0.,
                        0.,
                    );
                }
                ms.last_seg_idx = None;
            } else if u.flag(UFLAG_RUBY) && gap > 0. {
                // A justified gap follows the whole multi-character
                // base. It must not stretch the last character's ink.
                let single = u.graphemes == 1;
                add_text(
                    bufs,
                    spans,
                    text,
                    &mut ms,
                    &u,
                    u.text_start,
                    u.text_len,
                    if single { u.width + gap } else { u.width },
                    single.then_some(gap),
                );
                if !single {
                    push_raw_seg(
                        &mut bufs.segs_u32,
                        &mut bufs.segs_f64,
                        u.text_start + u.text_len,
                        0,
                        CJK_SEG_FLAG_IS_SPACE | CJK_SEG_FLAG_AUTOSPACE,
                        gap,
                        0.,
                        0.,
                        0.,
                        0.,
                    );
                }
                ms.last_seg_idx = None;
            } else if u.flag(UFLAG_HAS_PLACE) && u.graphemes == 2 {
                let cell = u.width / 2.0;
                let (f0, t0, i0, sc0, sh0) = make_text_seg_flags_and_vals(spans, &u, None, 0, false);
                push_raw_seg(&mut bufs.segs_u32, &mut bufs.segs_f64, u.text_start, 1, f0, cell, t0, i0, sc0, sh0);
                let (f1, t1, i1, sc1, sh1) =
                    make_text_seg_flags_and_vals(spans, &u, if gap > 0.0 { Some(gap) } else { None }, 1, false);
                push_raw_seg(
                    &mut bufs.segs_u32,
                    &mut bufs.segs_f64,
                    u.text_start + 1,
                    1,
                    f1,
                    cell + gap,
                    t1,
                    i1,
                    sc1,
                    sh1,
                );
                ms.last_seg_idx = None;
            } else if gap == 0.0 {
                add_text(bufs, spans, text, &mut ms, &u, u.text_start, u.text_len, u.width, None);
            } else if c.vertical && u.flag(UFLAG_RUN) {
                add_text(bufs, spans, text, &mut ms, &u, u.text_start, u.text_len, u.width + gap, None);
            } else if u.graphemes <= 1 {
                add_text(bufs, spans, text, &mut ms, &u, u.text_start, u.text_len, u.width + gap, Some(gap));
            } else {
                // Horizontal multi-grapheme unit followed by a justified gap: split off last grapheme.
                let head_len = u.text_len - 1;
                let head_slice = &text[u.text_start as usize..(u.text_start + head_len) as usize];
                let font = fonts.get(usize::from(u.font_slot))?;
                let head_adv = if head_len == 1 {
                    word_cache.measure_single_bmp(reg, font, head_slice[0])?
                } else {
                    word_cache.measure(reg, font, head_slice, false, false)?.advance
                };
                let head_w = head_adv
                    + if letter_spacing_px == 0.0 {
                        0.0
                    } else {
                        letter_spacing_px * f64::from(u.graphemes.saturating_sub(1))
                    };
                add_text(bufs, spans, text, &mut ms, &u, u.text_start, head_len, head_w, None);
                add_text(bufs, spans, text, &mut ms, &u, u.text_start + head_len, 1, u.width - head_w + gap, Some(gap));
            }
        }

        // Sum merged segment widths in exact `composeLine.ts` order (before hanging mark).
        let seg_end_non_hang = bufs.segs_u32.len() / 3;
        let mut line_width = 0.0_f64;
        for idx in seg_start..seg_end_non_hang {
            line_width += bufs.segs_f64[idx * 5];
        }

        if let Some(h) = hang {
            let (hf, ht, hi, hsc, hsh) = make_text_seg_flags_and_vals(spans, &h, None, 0, true);
            push_raw_seg(
                &mut bufs.segs_u32,
                &mut bufs.segs_f64,
                h.text_start,
                h.text_len,
                hf,
                h.width,
                ht,
                hi,
                hsc,
                hsh,
            );
            // Hung segment sits outside line_width (exact match to composeLine.ts lines 562-567).
        }

        let seg_count = bufs.segs_u32.len() / 3 - seg_start;
        let mut l_flags: u32 = 0;
        if is_last {
            l_flags |= CJK_LINE_FLAG_IS_LAST;
        }
        let mut sr_val = 0.0_f64;
        let mut slr_val = 0.0_f64;
        if !loose && let Some(sr) = space_ratio {
            l_flags |= CJK_LINE_FLAG_HAS_SPACE_RATIO;
            sr_val = sr;
            if let Some(slr) = space_limit_ratio {
                l_flags |= CJK_LINE_FLAG_HAS_LIMIT_RATIO;
                slr_val = slr;
            }
        }
        if loose {
            l_flags |= CJK_LINE_FLAG_RAGGED | CJK_LINE_FLAG_LOOSE;
        } else if ragged {
            l_flags |= CJK_LINE_FLAG_RAGGED;
        }

        bufs.lines_u32.push(seg_start as u32);
        bufs.lines_u32.push(seg_count as u32);
        bufs.lines_u32.push(l_flags);
        bufs.lines_f64.push(line_indent_at(indents, li));
        bufs.lines_f64.push(line_width);
        bufs.lines_f64.push(sr_val);
        bufs.lines_f64.push(slr_val);
    }

    let last_line_one_char = if num_lines >= 2 {
        let last_lu = (num_lines - 1) * 3;
        check_last_line_one_char(
            num_lines,
            bufs.lines_u32[last_lu] as usize,
            bufs.lines_u32[last_lu + 1] as usize,
            &bufs.segs_u32,
            text,
            &bufs.out_text,
            c.enclosed_as_cjk,
        )
    } else {
        false
    };

    Some(ComposeSummary { any_loose, last_line_one_char })
}
