//! Batch Arabic vowel-mark ink-extent & line-pair collision pass (#2406).
//!
//! Matches `packages/postext/src/marks/arabicMarks.ts` bit-for-bit:
//! - Detects Arabic vowel & Qurʾānic combining marks (`has_arabic_marks_u16`)
//! - Computes per-line `markInk` (`above`, `below`) rounded to 0.001 px
//! - Sweeps adjacent column lines in visual x-order using the shared Rust
//!   [`WordMeasureCache`] + `ShaperRegistry`, emitting only colliding word
//!   pairs (`boxes > pitch + 0.5`) back to JS for optional canvas pixel-column
//!   tie-breaking (`profileNeedCoords`).

use postext_shaping::ShaperRegistry;

use crate::word_measure::{FontSpec, WordMeasureCache};

/// Two lines' ink may touch by this much (px) before they are reported.
const TOUCH_PX: f64 = 0.5;

/// Whether `text` holds an Arabic vowel or Qurʾānic mark.
/// Matches `hasArabicMarks` in `packages/postext/src/marks/arabicMarksInk.ts` bit-for-bit.
#[inline]
pub fn has_arabic_marks_u16(text: &[u16]) -> bool {
    for &c in text {
        if c >= 0x064B {
            if c <= 0x065F || c == 0x0670 {
                return true;
            }
            if (0x06D6..=0x08FF).contains(&c)
                && ((c <= 0x06ED && c != 0x06DD && c != 0x06DE && c != 0x06E5 && c != 0x06E6 && c != 0x06E9)
                    || (c >= 0x08CA && c != 0x08E2))
            {
                return true;
            }
        } else if c.wrapping_sub(0x0610) <= 0x0A {
            return true;
        }
    }
    false
}

/// Fast check matching `hasNonSpace` in `packages/postext/src/marks/arabicMarks.ts`.
#[inline]
fn has_non_space_u16(text: &[u16]) -> bool {
    if text.is_empty() {
        return false;
    }
    let c0 = text[0];
    if c0 > 0x20 && c0 != 0xA0 && c0 < 0x1680 {
        return true;
    }
    for &c in text {
        let is_ws = c == 0x20
            || (0x09..=0x0D).contains(&c)
            || c == 0xA0
            || c == 0x1680
            || (0x2000..=0x200A).contains(&c)
            || c == 0x2028
            || c == 0x2029
            || c == 0x202F
            || c == 0x205F
            || c == 0x3000
            || c == 0xFEFF;
        if !is_ws {
            return true;
        }
    }
    false
}

#[inline]
fn round3(v: f64) -> f64 {
    (v * 1000.0 + 0.5).floor() / 1000.0
}

/// Input descriptor for one line staged by JS.
#[derive(Clone, Copy)]
pub struct AmLineIn {
    /// Column group id (`0..num_cols`), or `u32::MAX` for unplaced (`pageIndex < 0`).
    pub col_id: u32,
    pub baseline: f64,
    pub line_x: f64,
    pub block_x: f64,
    pub block_w: f64,
    /// Pre-computed alignment start x for `center`/`right` (equals `line_x` for `left`/`justify`).
    pub start_x: f64,
    /// `0` = left, `1` = justify, `2` = center/right (start_x already shifted).
    pub align: u8,
    /// bit 0: isLastLine, bit 1: ragged, bit 2: tabbed, bit 3: lineHasMarks, bit 4: inKeptColumn
    pub flags: u8,
    pub seg_start: u32,
    pub seg_count: u32,
}

/// Input descriptor for one segment staged in visual flow order by JS.
#[derive(Clone, Copy)]
pub struct AmSegIn {
    pub text_start: u32,
    pub text_len: u32,
    pub width: f64,
    pub shift: f64,
    pub font_slot: u32,
    /// bit 0: isText, bit 1: isSpace, bit 2: hangs, bit 3: autospace
    pub flags: u8,
    /// Original index inside `line.segments` (for candidate reporting).
    pub orig_seg_idx: u32,
}

/// Output candidate collision pair where `boxes > threshold` (for optional JS `profileNeedCoords`).
#[derive(Clone, Copy, Debug)]
pub struct AmCandidateOut {
    pub upper_line: u32,
    pub lower_line: u32,
    pub upper_seg_orig: u32,
    pub lower_seg_orig: u32,
    pub ux0: f64,
    pub ux1: f64,
    pub lx0: f64,
    pub lx1: f64,
    pub boxes: f64,
}

#[derive(Clone, Copy)]
struct PlacedWord {
    x0: f64,
    x1: f64,
    max_x1: f64,
    text_start: u32,
    text_len: u32,
    shift: f64,
    font_slot: u32,
    orig_seg_idx: u32,
    marked: bool,
    ascent: f64,
    descent: f64,
    ink_ready: bool,
}

struct LineState {
    word_start: usize,
    word_count: usize,
    has_marked: bool,
    all_marked: bool,
    max_above: f64,
    max_below: f64,
    non_dec_x1: bool,
}

/// Reusable scratch for batch Arabic-mark analysis.
#[derive(Default)]
pub struct ArabicMarksBatch {
    words: Vec<PlacedWord>,
    line_states: Vec<LineState>,
    col_buckets: Vec<Vec<u32>>,
    /// Per input line: `[above, below]` rounded to 0.001 px (`0.0, 0.0` if unmarked).
    pub mark_ink_out: Vec<f64>,
    /// Candidate word pairs where `boxes > pitch + 0.5`.
    pub candidates_out: Vec<AmCandidateOut>,
}

impl ArabicMarksBatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// Processes a whole chapter's staged lines & segments in one pass.
    /// Returns `true` on success, or `false` if any word fell outside the
    /// verified Rust shaping domain (caller falls back to TS).
    #[allow(clippy::too_many_arguments)]
    pub fn process(
        &mut self,
        reg: &mut ShaperRegistry,
        cache: &mut WordMeasureCache,
        fonts: &[FontSpec],
        text_buf: &[u16],
        lines: &[AmLineIn],
        segs: &[AmSegIn],
        num_cols: usize,
    ) -> bool {
        self.words.clear();
        self.line_states.clear();
        self.mark_ink_out.clear();
        self.mark_ink_out.resize(lines.len() * 2, 0.0);
        self.candidates_out.clear();

        if self.col_buckets.len() < num_cols {
            self.col_buckets.resize_with(num_cols, Vec::new);
        }
        for bucket in &mut self.col_buckets[..num_cols] {
            bucket.clear();
        }

        // Pass 1: place words in visual x-order & compute per-line `markInk` for marked lines.
        self.line_states.reserve(lines.len());
        for (li, line) in lines.iter().enumerate() {
            let line_has_marks = (line.flags & 8) != 0;
            let in_kept = (line.flags & 16) != 0;
            let word_start = self.words.len();

            if !in_kept {
                let s0 = line.seg_start as usize;
                let s1 = (s0 + line.seg_count as usize).min(segs.len());
                let line_segs = &segs[s0..s1];
                let line_indent = line.line_x - line.block_x;
                let effective_w = line.block_w - line_indent;
                let mut justified: Option<f64> = None;
                if line.align == 1 {
                    let mut word_w = 0.0_f64;
                    let mut natural = 0.0_f64;
                    let mut spaces = 0_u32;
                    for seg in line_segs {
                        if (seg.flags & 4) != 0 {
                            continue;
                        }
                        if (seg.flags & 2) != 0 && (seg.flags & 8) == 0 {
                            spaces += 1;
                        } else {
                            word_w += seg.width;
                        }
                        natural += seg.width;
                    }
                    let is_last = (line.flags & 1) != 0;
                    let ragged = (line.flags & 2) != 0;
                    let tabbed = (line.flags & 4) != 0;
                    if spaces > 0 && !tabbed && ((!is_last && !ragged) || natural > effective_w) {
                        justified = Some((effective_w - word_w) / f64::from(spaces));
                    }
                }

                let mut x = line.start_x;
                let mut prev_x0 = f64::NEG_INFINITY;
                let mut prev_x1 = f64::NEG_INFINITY;
                let mut asc = true;
                let mut non_dec_x1 = true;
                let mut marked_count = 0usize;
                let mut max_above = 0.0_f64;
                let mut max_below = 0.0_f64;

                for seg in line_segs {
                    let is_space = (seg.flags & 2) != 0;
                    let is_autospace = (seg.flags & 8) != 0;
                    let w = if is_space && !is_autospace { justified.unwrap_or(seg.width) } else { seg.width };
                    if (seg.flags & 1) != 0 {
                        let t0 = seg.text_start as usize;
                        let t1 = (t0 + seg.text_len as usize).min(text_buf.len());
                        let slice = &text_buf[t0..t1];
                        if has_non_space_u16(slice) {
                            let x0 = x;
                            let x1 = x + w;
                            if x0 < prev_x0 {
                                asc = false;
                            }
                            if x1 < prev_x1 {
                                non_dec_x1 = false;
                            }
                            prev_x0 = x0;
                            prev_x1 = x1;
                            let mk = line_has_marks && has_arabic_marks_u16(slice);
                            let mut ascent = 0.0;
                            let mut descent = 0.0;
                            let mut ink_ready = false;
                            if mk {
                                marked_count += 1;
                                let Some(font) = fonts.get(seg.font_slot as usize) else {
                                    return false;
                                };
                                let Some(m) = cache.measure(reg, font, slice, false, true) else {
                                    return false;
                                };
                                ascent = m.ascent;
                                descent = m.descent;
                                ink_ready = true;
                                let a = ascent - seg.shift;
                                let d = descent + seg.shift;
                                if a > max_above {
                                    max_above = a;
                                }
                                if d > max_below {
                                    max_below = d;
                                }
                            }
                            self.words.push(PlacedWord {
                                x0,
                                x1,
                                max_x1: x1,
                                text_start: seg.text_start,
                                text_len: seg.text_len,
                                shift: seg.shift,
                                font_slot: seg.font_slot,
                                orig_seg_idx: seg.orig_seg_idx,
                                marked: mk,
                                ascent,
                                descent,
                                ink_ready,
                            });
                        }
                    }
                    x += w;
                }

                let word_count = self.words.len() - word_start;
                if !asc && word_count > 1 {
                    self.words[word_start..word_start + word_count]
                        .sort_by(|a, b| a.x0.partial_cmp(&b.x0).unwrap_or(core::cmp::Ordering::Equal));
                    non_dec_x1 = false;
                }
                if !non_dec_x1 {
                    let mut hi = f64::NEG_INFINITY;
                    for w in &mut self.words[word_start..word_start + word_count] {
                        if w.x1 > hi {
                            hi = w.x1;
                        }
                        w.max_x1 = hi;
                    }
                }
                if line_has_marks && (max_above > 0.0 || max_below > 0.0) {
                    self.mark_ink_out[li * 2] = round3(max_above);
                    self.mark_ink_out[li * 2 + 1] = round3(max_below);
                }
                let has_marked = marked_count > 0;
                let all_marked = has_marked && marked_count == word_count;
                self.line_states.push(LineState {
                    word_start,
                    word_count,
                    has_marked,
                    all_marked,
                    max_above,
                    max_below,
                    non_dec_x1,
                });
            } else {
                self.line_states.push(LineState {
                    word_start,
                    word_count: 0,
                    has_marked: false,
                    all_marked: false,
                    max_above: 0.0,
                    max_below: 0.0,
                    non_dec_x1: true,
                });
            }

            if (line.col_id as usize) < num_cols && !in_kept {
                self.col_buckets[line.col_id as usize].push(li as u32);
            }
        }

        // Pass 2: sweep adjacent lines in each column and emit colliding word pairs.
        for col_idx in 0..num_cols {
            let col_len = self.col_buckets[col_idx].len();
            if col_len < 2 {
                continue;
            }
            // Check if already sorted by baseline.
            let mut sorted = true;
            for i in 1..col_len {
                let a = self.col_buckets[col_idx][i - 1] as usize;
                let b = self.col_buckets[col_idx][i] as usize;
                if lines[b].baseline < lines[a].baseline {
                    sorted = false;
                    break;
                }
            }
            if !sorted {
                self.col_buckets[col_idx].sort_by(|&a, &b| {
                    lines[a as usize]
                        .baseline
                        .partial_cmp(&lines[b as usize].baseline)
                        .unwrap_or(core::cmp::Ordering::Equal)
                });
            }

            for i in 1..col_len {
                let ai = self.col_buckets[col_idx][i - 1] as usize;
                let bi = self.col_buckets[col_idx][i] as usize;
                let a_has = self.line_states[ai].has_marked;
                let b_has = self.line_states[bi].has_marked;
                if !a_has && !b_has {
                    continue;
                }
                let pitch = lines[bi].baseline - lines[ai].baseline;
                if pitch <= 0.0 {
                    continue;
                }
                let threshold = pitch + TOUCH_PX;
                if self.line_states[ai].all_marked
                    && self.line_states[bi].all_marked
                    && self.line_states[bi].max_above + self.line_states[ai].max_below <= threshold
                {
                    continue;
                }

                let u_start_idx = self.line_states[ai].word_start;
                let u_len = self.line_states[ai].word_count;
                let u_non_dec = self.line_states[ai].non_dec_x1;
                let l_start_idx = self.line_states[bi].word_start;
                let l_len = self.line_states[bi].word_count;
                if u_len == 0 || l_len == 0 {
                    continue;
                }

                let mut u_scan = 0usize;
                for l in 0..l_len {
                    let lw = self.words[l_start_idx + l];
                    if lw.x1 <= lw.x0 {
                        continue;
                    }
                    if u_non_dec {
                        while u_scan < u_len && self.words[u_start_idx + u_scan].x1 <= lw.x0 {
                            u_scan += 1;
                        }
                    } else {
                        while u_scan < u_len && self.words[u_start_idx + u_scan].max_x1 <= lw.x0 {
                            u_scan += 1;
                        }
                    }
                    let mut l_asc = -1.0_f64;
                    for u in u_scan..u_len {
                        let uw = self.words[u_start_idx + u];
                        if uw.x0 >= lw.x1 {
                            break;
                        }
                        if uw.x1 <= lw.x0 || uw.x1 <= uw.x0 {
                            continue;
                        }
                        if !lw.marked && !uw.marked {
                            continue;
                        }
                        if l_asc < 0.0 {
                            let lw_mut = &mut self.words[l_start_idx + l];
                            if !lw_mut.ink_ready {
                                let t0 = lw_mut.text_start as usize;
                                let t1 = (t0 + lw_mut.text_len as usize).min(text_buf.len());
                                let Some(font) = fonts.get(lw_mut.font_slot as usize) else {
                                    return false;
                                };
                                let Some(m) = cache.measure(reg, font, &text_buf[t0..t1], false, true) else {
                                    return false;
                                };
                                lw_mut.ascent = m.ascent;
                                lw_mut.descent = m.descent;
                                lw_mut.ink_ready = true;
                            }
                            l_asc = lw_mut.ascent - lw_mut.shift;
                        }
                        let u_desc = {
                            let uw_mut = &mut self.words[u_start_idx + u];
                            if !uw_mut.ink_ready {
                                let t0 = uw_mut.text_start as usize;
                                let t1 = (t0 + uw_mut.text_len as usize).min(text_buf.len());
                                let Some(font) = fonts.get(uw_mut.font_slot as usize) else {
                                    return false;
                                };
                                let Some(m) = cache.measure(reg, font, &text_buf[t0..t1], false, true) else {
                                    return false;
                                };
                                uw_mut.ascent = m.ascent;
                                uw_mut.descent = m.descent;
                                uw_mut.ink_ready = true;
                            }
                            uw_mut.descent + uw_mut.shift
                        };
                        let boxes = l_asc + u_desc;
                        if boxes > threshold {
                            self.candidates_out.push(AmCandidateOut {
                                upper_line: ai as u32,
                                lower_line: bi as u32,
                                upper_seg_orig: uw.orig_seg_idx,
                                lower_seg_orig: lw.orig_seg_idx,
                                ux0: uw.x0,
                                ux1: uw.x1,
                                lx0: lw.x0,
                                lx1: lw.x1,
                                boxes,
                            });
                        }
                    }
                }
            }
        }

        true
    }
}
