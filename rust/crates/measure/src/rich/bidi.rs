//! Per-line UAX #9 BiDi direction application (L1, level-change segment cuts,
//! and L2 visual ordering), matching `packages/postext/src/measure/rtl/bidiLines.ts`
//! bit-for-bit (#2406).

use postext_bidi::{line_levels, visual_order};
use postext_shaping::ShaperRegistry;

use super::tokenize::inside_joining_word;
use super::{LineWork, SegWork};
use crate::word_measure::{FontSpec, WordMeasureCache};

#[inline]
fn is_unprinted_code(c: u16) -> bool {
    if c == 0x20 {
        return true;
    }
    if c > 0x20 && c < 0x00A0 {
        return false;
    }
    if (0x0600..0x1680).contains(&c) {
        return false;
    }
    c == 0x00A0
        || c == 0x00AD
        || c == 0x00B7
        || (0x09..=0x0D).contains(&c)
        || c == 0x1680
        || (0x2000..=0x200B).contains(&c)
        || c == 0x2028
        || c == 0x2029
        || c == 0x202F
        || c == 0x205F
        || c == 0x3000
        || c == 0xFEFF
}

/// Reusable scratch for `apply_line_directions`.
#[derive(Default)]
pub struct BidiLineScratch {
    align_buf: Vec<i32>,
    align_starts: Vec<usize>,
    own_buf: Vec<i32>,
    lv_buf: Vec<u8>,
    seg_levels: Vec<u8>,
    cuts: Vec<usize>,
    new_segs: Vec<SegWork>,
    order_tmp: Vec<u32>,
}

/// Applies UAX #9 L1 & L2 directions to `lines` and `segs`.
/// Returns `false` if a segment split requires an unsupported font measure.
#[allow(clippy::too_many_arguments)]
pub fn apply_line_directions(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    fonts: &[FontSpec],
    plain_text: &[u16],
    par_level: u8,
    par_levels: &[u8],
    par_classes: &[u8],
    bidi_uniform: bool,
    out_text: &[u16],
    out_order: &mut Vec<u32>,
    lines: &mut [LineWork],
    segs: &mut Vec<SegWork>,
    sc: &mut BidiLineScratch,
) -> bool {
    if par_levels.is_empty() {
        return true;
    }

    // Fast path: uniform paragraph level (pure-Arabic RTL or pure-LTR).
    if bidi_uniform {
        if par_level == 0 {
            return true;
        }
        for line in lines.iter_mut() {
            if line.seg_count == 0 {
                continue;
            }
            let s0 = line.seg_start;
            let s1 = s0 + line.seg_count;
            let has_source = segs[s0..s1].iter().any(|s| s.text_len > 0);
            if !has_source {
                continue;
            }
            for seg in &mut segs[s0..s1] {
                seg.rtl = true;
            }
            if line.seg_count > 1 {
                line.reversed_order = true;
            }
        }
        return true;
    }

    let text_len = plain_text.len();
    let mut from = 0usize;
    sc.new_segs.clear();
    let mut rebuilt_any = false;

    for li in 0..lines.len() {
        let s0 = lines[li].seg_start;
        let seg_count = lines[li].seg_count;
        if seg_count == 0 {
            if rebuilt_any {
                lines[li].seg_start = sc.new_segs.len();
            }
            continue;
        }

        // Align segments of this line against `plain_text` starting at `from`.
        let mut total_chars = 0usize;
        for s in 0..seg_count {
            total_chars += segs[s0 + s].text_len as usize;
        }
        sc.align_buf.clear();
        sc.align_buf.resize(total_chars, -1);
        sc.align_starts.clear();
        sc.align_starts.reserve(seg_count);

        let mut p = from;
        let mut pos = 0usize;
        let mut start = usize::MAX;
        let mut end: isize = -1;

        for s in 0..seg_count {
            let seg = segs[s0 + s];
            sc.align_starts.push(pos);
            let slice = if seg.text_in_out {
                &out_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
            } else {
                &plain_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
            };
            for &cc in slice {
                let mut q = p;
                while q < text_len {
                    let tc = plain_text[q];
                    if tc == cc {
                        break;
                    }
                    if is_unprinted_code(tc) {
                        q += 1;
                        continue;
                    }
                    break;
                }
                if q < text_len && plain_text[q] == cc {
                    sc.align_buf[pos] = q as i32;
                    if q < start {
                        start = q;
                    }
                    if (q as isize) > end {
                        end = q as isize;
                    }
                    p = q + 1;
                }
                pos += 1;
            }
        }
        from = p;

        if end < 0 {
            if rebuilt_any {
                lines[li].seg_start = sc.new_segs.len();
                sc.new_segs.extend_from_slice(&segs[s0..s0 + seg_count]);
            }
            continue;
        }
        let end_u = end as usize;

        // Per-line uniform fast path.
        let mut line_uniform = par_level == 0 || par_level == 1;
        if line_uniform {
            for &lv in &par_levels[start..=end_u] {
                if lv != par_level {
                    line_uniform = false;
                    break;
                }
            }
        }
        if line_uniform {
            if par_level == 1 {
                for seg in &mut segs[s0..s0 + seg_count] {
                    seg.rtl = true;
                }
                if seg_count > 1 {
                    lines[li].reversed_order = true;
                }
            }
            if rebuilt_any {
                lines[li].seg_start = sc.new_segs.len();
                sc.new_segs.extend_from_slice(&segs[s0..s0 + seg_count]);
            }
            continue;
        }

        // Mixed-direction line: run UAX #9 L1.
        line_levels(par_level, par_levels, par_classes, start, end_u + 1, &mut sc.lv_buf);

        sc.seg_levels.clear();
        let mut line_out_start = if rebuilt_any { sc.new_segs.len() } else { 0 };
        let mut line_split = false;
        let mut previous = i32::from(par_level);
        let mut has_rtl_or_nested = false;

        for s in 0..seg_count {
            let seg = segs[s0 + s];
            let seg_len = seg.text_len as usize;
            let base = sc.align_starts[s];
            sc.own_buf.clear();
            sc.own_buf.resize(seg_len, -1);
            for k in 0..seg_len {
                let q = sc.align_buf[base + k];
                sc.own_buf[k] = if q >= 0 { i32::from(sc.lv_buf[(q as usize) - start]) } else { -1 };
            }
            for k in 1..seg_len {
                if sc.own_buf[k] < 0 {
                    sc.own_buf[k] = sc.own_buf[k - 1];
                }
            }
            for k in (0..seg_len.saturating_sub(1)).rev() {
                if sc.own_buf[k] < 0 {
                    sc.own_buf[k] = sc.own_buf[k + 1];
                }
            }
            if seg_len > 0 && sc.own_buf[0] < 0 {
                sc.own_buf.fill(previous);
            }
            if seg_len > 0 {
                previous = sc.own_buf[seg_len - 1];
            }

            sc.cuts.clear();
            if !seg.is_space && seg_len > 1 {
                let slice = if seg.text_in_out {
                    &out_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
                } else {
                    &plain_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
                };
                for k in 1..seg_len {
                    if sc.own_buf[k] == sc.own_buf[k - 1] || inside_joining_word(slice, k) {
                        continue;
                    }
                    if (0xDC00..=0xDFFF).contains(&slice[k]) {
                        continue;
                    }
                    sc.cuts.push(k);
                }
            }

            if sc.cuts.is_empty() {
                let mut seg_lv = previous;
                if seg_len > 0 {
                    seg_lv = sc.own_buf[0];
                    for &v in &sc.own_buf[1..seg_len] {
                        if v < seg_lv {
                            seg_lv = v;
                        }
                    }
                }
                let lv_u8 = seg_lv as u8;
                sc.seg_levels.push(lv_u8);
                if (lv_u8 & 1) == 1 || (par_level == 1 && lv_u8 > 1) {
                    has_rtl_or_nested = true;
                }
                if rebuilt_any || line_split {
                    sc.new_segs.push(seg);
                }
                continue;
            }

            // First split encountered in this paragraph: copy all preceding segments into `sc.new_segs`.
            if !rebuilt_any {
                rebuilt_any = true;
                sc.new_segs.clear();
                for prev_line in lines.iter_mut().take(li) {
                    let ps0 = prev_line.seg_start;
                    let pc = prev_line.seg_count;
                    prev_line.seg_start = sc.new_segs.len();
                    sc.new_segs.extend_from_slice(&segs[ps0..ps0 + pc]);
                }
                line_out_start = sc.new_segs.len();
                lines[li].seg_start = line_out_start;
                sc.new_segs.extend_from_slice(&segs[s0..s0 + s]);
                line_split = true;
            } else if !line_split {
                line_split = true;
            }

            // Compute proportional widths for each cut piece.
            let Some(font) = fonts.get(usize::from(seg.font_slot)) else {
                return false;
            };
            let mut piece_widths: Vec<f64> = Vec::with_capacity(sc.cuts.len() + 1);
            let mut piece_lvs: Vec<u8> = Vec::with_capacity(sc.cuts.len() + 1);
            let mut piece_bounds: Vec<(usize, usize)> = Vec::with_capacity(sc.cuts.len() + 1);
            let mut total_pw = 0.0_f64;
            let mut prev_b = 0usize;
            for b_idx in 0..=sc.cuts.len() {
                let next_b = if b_idx < sc.cuts.len() { sc.cuts[b_idx] } else { seg_len };
                let mut min_lv = sc.own_buf[prev_b];
                for &v in &sc.own_buf[prev_b + 1..next_b] {
                    if v < min_lv {
                        min_lv = v;
                    }
                }
                let slice = if seg.text_in_out {
                    &out_text[seg.text_start as usize + prev_b..seg.text_start as usize + next_b]
                } else {
                    &plain_text[seg.text_start as usize + prev_b..seg.text_start as usize + next_b]
                };
                let Some(m) = word_cache.measure(reg, font, slice, false, false) else {
                    return false;
                };
                total_pw += m.advance;
                piece_widths.push(m.advance);
                piece_lvs.push(min_lv as u8);
                piece_bounds.push((prev_b, next_b));
                prev_b = next_b;
            }

            for pi in 0..piece_bounds.len() {
                let (a, z) = piece_bounds[pi];
                let pw = if total_pw > 0.0 {
                    seg.width * (piece_widths[pi] / total_pw)
                } else {
                    seg.width * ((z - a) as f64 / (seg_len as f64))
                };
                let mut piece = seg;
                piece.text_start = seg.text_start + a as u32;
                piece.text_len = (z - a) as u32;
                piece.width = pw;
                sc.new_segs.push(piece);
                let plv = piece_lvs[pi];
                sc.seg_levels.push(plv);
                if (plv & 1) == 1 || (par_level == 1 && plv > 1) {
                    has_rtl_or_nested = true;
                }
            }
        }

        if rebuilt_any {
            lines[li].seg_start = line_out_start;
            lines[li].seg_count = sc.new_segs.len() - line_out_start;
        }

        if !has_rtl_or_nested {
            continue;
        }

        let target_slice: &mut [SegWork] = if rebuilt_any {
            let st = lines[li].seg_start;
            let cnt = lines[li].seg_count;
            &mut sc.new_segs[st..st + cnt]
        } else {
            &mut segs[s0..s0 + seg_count]
        };

        for (i, seg) in target_slice.iter_mut().enumerate() {
            let lv = sc.seg_levels[i];
            if (lv & 1) == 1 {
                seg.rtl = true;
            }
            if lv > 1 {
                seg.level = lv;
            }
        }

        visual_order(&sc.seg_levels, 0, sc.seg_levels.len(), &mut sc.order_tmp);
        let reordered = sc.order_tmp.iter().enumerate().any(|(i, &o)| o as usize != i);
        if reordered {
            lines[li].order_start = out_order.len();
            lines[li].order_count = sc.order_tmp.len();
            out_order.extend_from_slice(&sc.order_tmp);
        }
    }

    if rebuilt_any {
        core::mem::swap(segs, &mut sc.new_segs);
    }

    true
}
