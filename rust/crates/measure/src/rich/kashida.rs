//! Arabic kashida point cache, capacity marking, and line distribution (#2406).
//!
//! Matches `packages/postext/src/measure/rtl/kashida.ts` bit-for-bit.

mod broken;
pub use broken::{JustifiedLine, LineOptions, LinePiece};

use postext_kashida::{JT_T, KashidaPoint, WorkBuf as KashidaWorkBuf, find_kashida_points, joining_type_of};
use postext_shaping::ShaperRegistry;

use super::tokenize::{Token, joining_script_in};
use super::{LineWork, SegWork, justified_space_ratios};
use crate::word_measure::{FontSpec, WordMeasureCache};

const TATWEEL_U16: u16 = 0x0640;
const SPACE_SHARE: f64 = 1.25;
const RAGGED_SPACE_RATIO: f64 = 3.0;
const EPS: f64 = 1e-6;

#[derive(Clone, Copy, Default)]
pub struct ChosenPoint {
    pub offset: u32,
    pub priority: u8,
}

#[derive(Clone, Copy, Default)]
struct CacheSlot {
    hash: u64,
    key_meta: u32, // (preset << 16) | per_word
    text_off: u32,
    text_len: u16,
    pts_off: u32,
    pts_len: u16,
    occupied: bool,
}

const MAX_KASHIDA_CACHE: usize = 131_072;

/// Bounded open-addressed FNV-1a cache mapping `(preset, per_word, word_u16)`
/// to chosen kashida insertion points.
#[derive(Default)]
pub struct KashidaPointCache {
    table: Vec<CacheSlot>,
    text_pool: Vec<u16>,
    pts_pool: Vec<ChosenPoint>,
    count: usize,
    work: KashidaWorkBuf,
    raw_pts: Vec<KashidaPoint>,
    tmp_chosen: Vec<ChosenPoint>,
}

impl KashidaPointCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.table.clear();
        self.text_pool.clear();
        self.pts_pool.clear();
        self.count = 0;
    }

    #[inline]
    fn hash_word(key_meta: u32, word: &[u16]) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ u64::from(key_meta);
        for &c in word {
            h ^= u64::from(c);
            h = h.wrapping_mul(0x0100_0000_01b3);
        }
        h ^= h >> 33;
        h = h.wrapping_mul(0xff51_afd7_ed55_8ccd);
        h ^= h >> 33;
        h
    }

    fn ensure_cap(&mut self) {
        if self.count >= MAX_KASHIDA_CACHE {
            self.clear();
        }
        if self.table.is_empty() {
            self.table.resize(2048, CacheSlot::default());
            return;
        }
        if (self.count + 1) * 10 >= self.table.len() * 7 {
            let new_cap = (self.table.len() * 2).min(262_144);
            if new_cap <= self.table.len() {
                self.clear();
                self.table.resize(2048, CacheSlot::default());
                return;
            }
            let mask = new_cap - 1;
            let mut next = vec![CacheSlot::default(); new_cap];
            for s in &self.table {
                if !s.occupied {
                    continue;
                }
                let mut slot = (s.hash as usize) & mask;
                while next[slot].occupied {
                    slot = (slot + 1) & mask;
                }
                next[slot] = *s;
            }
            self.table = next;
        }
    }

    /// Returns chosen kashida points for `word` under `(preset, per_word)`,
    /// matching `chosenKashidaPoints` in `measure/rtl/kashida.ts` bit-for-bit.
    pub fn chosen(&mut self, word: &[u16], preset: u32, per_word: u32) -> &[ChosenPoint] {
        let key_meta = (preset << 16) | (per_word & 0xFFFF);
        let hash = Self::hash_word(key_meta, word);

        if !self.table.is_empty() {
            let mask = self.table.len() - 1;
            let mut slot = (hash as usize) & mask;
            loop {
                let s = self.table[slot];
                if !s.occupied {
                    break;
                }
                if s.hash == hash && s.key_meta == key_meta && usize::from(s.text_len) == word.len() {
                    let to = s.text_off as usize;
                    if &self.text_pool[to..to + word.len()] == word {
                        let po = s.pts_off as usize;
                        return &self.pts_pool[po..po + usize::from(s.pts_len)];
                    }
                }
                slot = (slot + 1) & mask;
            }
        }

        self.tmp_chosen.clear();
        // Check for a bare author-typed tatweel first.
        let mut bare: Option<usize> = None;
        for (i, &c) in word.iter().enumerate() {
            if c == TATWEEL_U16 {
                let is_bare = match word.get(i + 1) {
                    None => true,
                    Some(&next) => joining_type_of(u32::from(next)) != JT_T,
                };
                if is_bare {
                    bare = Some(i);
                    break;
                }
            }
        }
        if let Some(mut end) = bare {
            while end < word.len() && word[end] == TATWEEL_U16 {
                end += 1;
            }
            self.tmp_chosen.push(ChosenPoint { offset: end as u32, priority: 9 });
        } else {
            find_kashida_points(word, preset, &mut self.work, &mut self.raw_pts);
            if per_word == 1 {
                let mut best_off: i64 = -1;
                let mut best_prio: i32 = -1;
                for p in &self.raw_pts {
                    let pr = i32::from(p.priority);
                    let off = i64::from(p.offset);
                    if pr > best_prio || (pr == best_prio && off > best_off) {
                        best_prio = pr;
                        best_off = off;
                    }
                }
                if best_off >= 0 {
                    self.tmp_chosen.push(ChosenPoint { offset: best_off as u32, priority: best_prio as u8 });
                }
            } else {
                self.raw_pts.sort_by(|a, b| b.priority.cmp(&a.priority).then_with(|| b.offset.cmp(&a.offset)));
                for p in &self.raw_pts {
                    if self.tmp_chosen.len() >= per_word as usize {
                        break;
                    }
                    if !self.tmp_chosen.iter().any(|x| x.offset == p.offset) {
                        self.tmp_chosen.push(ChosenPoint { offset: p.offset, priority: p.priority });
                    }
                }
            }
        }

        if word.len() <= u16::MAX as usize {
            self.ensure_cap();
            let mask = self.table.len() - 1;
            let mut slot = (hash as usize) & mask;
            while self.table[slot].occupied {
                slot = (slot + 1) & mask;
            }
            let text_off = self.text_pool.len() as u32;
            self.text_pool.extend_from_slice(word);
            let pts_off = self.pts_pool.len() as u32;
            let pts_len = self.tmp_chosen.len() as u16;
            self.pts_pool.extend_from_slice(&self.tmp_chosen);
            self.table[slot] =
                CacheSlot { hash, key_meta, text_off, text_len: word.len() as u16, pts_off, pts_len, occupied: true };
            self.count += 1;
            let po = pts_off as usize;
            return &self.pts_pool[po..po + usize::from(pts_len)];
        }

        &self.tmp_chosen
    }
}

/// Marks `token.kashida` capacity on every eligible Arabic word token before
/// Knuth–Plass breaking (matching `markKashidaCapacity` in `tabsAndBidi.ts`).
#[allow(clippy::too_many_arguments)]
pub fn mark_kashida_capacity(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    kashida_cache: &mut KashidaPointCache,
    fonts: &[FontSpec],
    text: &[u16],
    tokens: &mut [Token],
    preset: u32,
    per_word: u32,
    max_length_px: f64,
) -> bool {
    let tatweel = [TATWEEL_U16];
    let mut unit_cap = [-1.0_f64; super::tokenize::NATIVE_FONT_SLOTS];

    for t in tokens.iter_mut() {
        if t.is_space {
            continue;
        }
        let word = &text[t.start as usize..(t.start + t.len) as usize];
        if !joining_script_in(word) {
            continue;
        }
        let pts_len = kashida_cache.chosen(word, preset, per_word).len();
        if pts_len == 0 {
            continue;
        }
        let fi = usize::from(t.font_slot);
        if fi >= unit_cap.len() {
            return false;
        }
        if unit_cap[fi] < 0.0 {
            let Some(font) = fonts.get(fi) else {
                return false;
            };
            let Some(m) = word_cache.measure(reg, font, &tatweel, false, false) else {
                return false;
            };
            let tatweel_px = m.advance;
            let units = if tatweel_px > 0.0 { (max_length_px / tatweel_px + EPS).floor() } else { 0.0 };
            unit_cap[fi] = if units > 0.0 { units * tatweel_px } else { 0.0 };
        }
        if unit_cap[fi] > 0.0 {
            t.kashida = (pts_len as f64) * unit_cap[fi];
        }
    }
    true
}

struct Trial {
    seg_idx: usize,
    font_slot: u8,
    use_rtl: bool,
    text: Vec<u16>,
    width: f64,
    kashida: Vec<u32>,
    changed: bool,
}

#[derive(Clone, Copy)]
struct Candidate {
    seg_idx: usize,
    trial_idx: usize,
    offset: u32,
    priority: u8,
    unit: f64,
    count: u32,
    max: u32,
    done: bool,
}

/// Reusable scratch for kashida line distribution.
#[derive(Default)]
pub struct KashidaLineScratch {
    trials: Vec<Trial>,
    cands: Vec<Candidate>,
    next_text: Vec<u16>,
}

/// Applies kashida justification to all eligible lines of a paragraph
/// (matching `justifyLinesWithKashida` in `measure/rtl/kashida.ts` bit-for-bit).
#[allow(clippy::too_many_arguments)]
pub fn justify_lines_with_kashida(
    reg: &mut ShaperRegistry,
    word_cache: &mut WordMeasureCache,
    kashida_cache: &mut KashidaPointCache,
    fonts: &[FontSpec],
    face_reads_script_mask: u8,
    script_context_enabled: bool,
    has_measure_lang: bool,
    plain_text: &[u16],
    out_text: &mut Vec<u16>,
    out_kashida: &mut Vec<u32>,
    lines: &mut [LineWork],
    segs: &mut [SegWork],
    widths: &[f64],
    normal_space_width: f64,
    preset: u32,
    per_word: u32,
    max_length_px: f64,
    scratch: &mut KashidaLineScratch,
) -> bool {
    let tatweel = [TATWEEL_U16];
    let mut cached_unit = [-1.0_f64; super::tokenize::NATIVE_FONT_SLOTS];
    let mut cached_max = [0_u32; super::tokenize::NATIVE_FONT_SLOTS];

    for (li, line) in lines.iter_mut().enumerate() {
        if line.is_last_line || line.seg_count == 0 {
            continue;
        }
        let target = widths[li.min(widths.len() - 1)];
        let s0 = line.seg_start;
        let s1 = s0 + line.seg_count;
        let mut natural = 0.0_f64;
        let mut space_count = 0_u32;
        for seg in &segs[s0..s1] {
            natural += seg.width;
            if seg.is_space {
                space_count += 1;
            }
        }
        let space_share = f64::from(space_count) * normal_space_width * (SPACE_SHARE - 1.0);
        let slack = target - natural - space_share;
        if slack <= 0.0 {
            continue;
        }

        let mut trial_count = 0usize;
        scratch.cands.clear();

        for rel in 0..line.seg_count {
            let seg = segs[s0 + rel];
            if seg.is_space {
                continue;
            }
            let slice = if seg.text_in_out {
                &out_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
            } else {
                &plain_text[seg.text_start as usize..(seg.text_start + seg.text_len) as usize]
            };
            if !joining_script_in(slice) {
                continue;
            }
            let fi = usize::from(seg.font_slot);
            let use_rtl =
                script_context_enabled && (has_measure_lang || ((face_reads_script_mask >> (fi & 7)) & 1) != 0);
            if fi >= cached_unit.len() {
                return false;
            }
            if cached_unit[fi] < 0.0 {
                let Some(font) = fonts.get(fi) else {
                    return false;
                };
                let Some(m) = word_cache.measure(reg, font, &tatweel, use_rtl, false) else {
                    return false;
                };
                cached_unit[fi] = m.advance;
                cached_max[fi] = if m.advance > 0.0 { (max_length_px / m.advance + EPS).floor() as u32 } else { 0 };
            }
            let unit = cached_unit[fi];
            let max = cached_max[fi];
            if max == 0 || unit > slack + EPS {
                continue;
            }
            let pts = kashida_cache.chosen(slice, preset, per_word);
            if pts.is_empty() {
                continue;
            }
            let trial_idx = trial_count;
            trial_count += 1;
            if trial_idx < scratch.trials.len() {
                let st = &mut scratch.trials[trial_idx];
                st.seg_idx = s0 + rel;
                st.font_slot = seg.font_slot;
                st.use_rtl = use_rtl;
                st.text.clear();
                st.text.extend_from_slice(slice);
                st.width = seg.width;
                st.kashida.clear();
                st.changed = false;
            } else {
                scratch.trials.push(Trial {
                    seg_idx: s0 + rel,
                    font_slot: seg.font_slot,
                    use_rtl,
                    text: slice.to_vec(),
                    width: seg.width,
                    kashida: Vec::new(),
                    changed: false,
                });
            }
            for p in pts {
                scratch.cands.push(Candidate {
                    seg_idx: rel,
                    trial_idx,
                    offset: p.offset,
                    priority: p.priority,
                    unit,
                    count: 0,
                    max,
                    done: false,
                });
            }
        }

        if scratch.cands.is_empty() {
            continue;
        }
        // Best first; between equals, the one nearer the line's end.
        scratch.cands.sort_by(|a, b| {
            b.priority.cmp(&a.priority).then_with(|| b.seg_idx.cmp(&a.seg_idx)).then_with(|| b.offset.cmp(&a.offset))
        });

        let mut remaining = slack;
        let mut total_inserted = 0_u32;
        loop {
            let mut progressed = false;
            for c in &mut scratch.cands {
                if c.done || c.count >= c.max || c.unit > remaining + EPS {
                    continue;
                }
                let st = &mut scratch.trials[c.trial_idx];
                let mut at = c.offset as usize;
                for &k in &st.kashida {
                    if (k as usize) < at {
                        at += 1;
                    }
                }
                scratch.next_text.clear();
                scratch.next_text.reserve(st.text.len() + 1);
                scratch.next_text.extend_from_slice(&st.text[..at]);
                scratch.next_text.push(TATWEEL_U16);
                scratch.next_text.extend_from_slice(&st.text[at..]);

                let font = &fonts[usize::from(st.font_slot)];
                let Some(m) = word_cache.measure(reg, font, &scratch.next_text, st.use_rtl, false) else {
                    return false;
                };
                let w = m.advance;
                let delta = w - st.width;
                if delta <= 0.0 || delta > remaining + EPS {
                    c.done = true;
                    continue;
                }
                st.text.clear();
                st.text.extend_from_slice(&scratch.next_text);
                st.width = w;
                st.changed = true;
                // Keep `st.kashida` sorted, shifting offsets >= at by +1.
                let mut ins = st.kashida.len();
                st.kashida.push(0);
                for ki in (0..ins).rev() {
                    if (st.kashida[ki] as usize) >= at {
                        st.kashida[ki + 1] = st.kashida[ki] + 1;
                        ins = ki;
                    } else {
                        break;
                    }
                }
                st.kashida[ins] = at as u32;
                remaining -= delta;
                c.count += 1;
                total_inserted += 1;
                progressed = true;
            }
            if !progressed {
                break;
            }
        }

        if total_inserted == 0 {
            continue;
        }
        let added = slack - remaining;
        // Recompute justified space ratios with updated widths before committing.
        let mut word_w = 0.0_f64;
        let mut own_spaces = 0.0_f64;
        let mut sp_count = 0_u32;
        for (rel, seg) in segs[s0..s1].iter().enumerate() {
            if seg.is_space {
                sp_count += 1;
                own_spaces += seg.width;
            } else {
                let w = scratch.trials[..trial_count]
                    .iter()
                    .find(|t| t.seg_idx == s0 + rel && t.changed)
                    .map_or(seg.width, |t| t.width);
                word_w += w;
            }
        }
        let (ratio, limit) = justified_space_ratios(target - word_w, own_spaces, sp_count, normal_space_width);
        if let Some(r) = ratio
            && r > RAGGED_SPACE_RATIO
        {
            continue;
        }

        // Commit modified segments into `out_text` and `out_kashida`.
        for st in &scratch.trials[..trial_count] {
            if !st.changed {
                continue;
            }
            let seg = &mut segs[st.seg_idx];
            seg.text_start = out_text.len() as u32;
            seg.text_len = st.text.len() as u32;
            seg.text_in_out = true;
            out_text.extend_from_slice(&st.text);
            seg.kashida_start = out_kashida.len() as u32;
            seg.kashida_count = st.kashida.len() as u32;
            out_kashida.extend_from_slice(&st.kashida);
            seg.width = st.width;
        }
        line.content_width = natural + added;
        line.space_ratio = ratio;
        line.limit_ratio = limit;
        line.kashida_count = total_inserted;
    }

    true
}
