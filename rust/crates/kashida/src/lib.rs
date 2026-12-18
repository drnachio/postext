//! Arabic kashida insertion-point engine for postext (#2350), implementing
//! the 3 built-in pattern sets (`naskh`, `simple`, `nastaliq`) bit-for-bit
//! identically to `packages/postext/src/measure/rtl/kashidaPatterns.ts`.

mod data;
mod patterns;

use data::{ASTRAL_JOINING_TYPE_RANGES, BMP_JOINING_TYPE_RANGES, GROUP_COUNT, JOINING_GROUP_RANGES, NO_GROUP};
use patterns::{CompiledRule, CompiledToken, Weight, compile_preset};

pub use data::{JT_C, JT_D, JT_L, JT_R, JT_T, JT_U};
pub use patterns::{PRESET_NASKH, PRESET_NASTALIQ, PRESET_SIMPLE};

/// Returns the Unicode `Joining_Type` constant (`JT_U`, `JT_T`, `JT_C`, `JT_D`,
/// `JT_R`, or `JT_L`) for Unicode scalar value `cp`.
#[inline]
pub fn joining_type_of(cp: u32) -> u8 {
    if cp < 0x10000 { joining_type_bmp_search(cp as u16) } else { joining_type_astral_search(cp) }
}

const TATWEEL: u32 = 0x0640;
const ZWNJ: u32 = 0x200C;
const ZWJ: u32 = 0x200D;
const NONE_PRIORITY: u8 = u8::MAX;

/// A candidate kashida insertion point in logical order.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KashidaPoint {
    /// UTF-16 code-unit offset in the input word where tatweel is inserted.
    pub offset: u32,
    /// Grapheme cluster index (matching `raqim-kashida`).
    pub index: u32,
    /// Priority `0..=9` (higher is better).
    pub priority: u8,
}

#[derive(Clone, Copy)]
struct Grapheme {
    end: usize,
    base: u32,
    group_id: u8,
    jtype: u8,
    seat: bool,
}

/// Reusable scratch buffers and lazily materialized lookup tables so
/// consecutive calls perform zero heap allocations.
pub struct WorkBuf {
    low_jt: Vec<u8>,
    jg_lut: Vec<u8>,
    presets: [Vec<CompiledRule>; 3],
    graphemes: Vec<Grapheme>,
    run: Vec<usize>,
    forms: Vec<u8>,
    priorities: Vec<u8>,
}

impl Default for WorkBuf {
    fn default() -> Self {
        Self::new()
    }
}

impl WorkBuf {
    pub const fn new() -> Self {
        Self {
            low_jt: Vec::new(),
            jg_lut: Vec::new(),
            presets: [Vec::new(), Vec::new(), Vec::new()],
            graphemes: Vec::new(),
            run: Vec::new(),
            forms: Vec::new(),
            priorities: Vec::new(),
        }
    }

    fn ensure_tables(&mut self) {
        if self.low_jt.is_empty() {
            self.low_jt = vec![JT_U; 0x0900];
            for &(first, last, jt) in BMP_JOINING_TYPE_RANGES {
                if first > 0x08FF {
                    break;
                }
                let hi = usize::from(last.min(0x08FF));
                self.low_jt[usize::from(first)..=hi].fill(jt);
            }
        }
        if self.jg_lut.is_empty() {
            self.jg_lut = vec![NO_GROUP; 0x0300];
            for &(first, last, group) in JOINING_GROUP_RANGES {
                let lo = usize::from(first - 0x0600);
                let hi = usize::from(last - 0x0600);
                self.jg_lut[lo..=hi].fill(group);
            }
        }
    }

    fn ensure_preset(&mut self, preset_id: u32) -> bool {
        let idx = preset_id as usize;
        if idx >= 3 {
            return false;
        }
        if self.presets[idx].is_empty() {
            self.presets[idx] = compile_preset(preset_id);
        }
        true
    }
}

#[inline]
fn joining_type_bmp_search(cp: u16) -> u8 {
    let mut lo = 0usize;
    let mut hi = BMP_JOINING_TYPE_RANGES.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let (first, last, jt) = BMP_JOINING_TYPE_RANGES[mid];
        if cp < first {
            hi = mid;
        } else if cp > last {
            lo = mid + 1;
        } else {
            return jt;
        }
    }
    JT_U
}

#[inline]
fn joining_type_astral_search(cp: u32) -> u8 {
    let mut lo = 0usize;
    let mut hi = ASTRAL_JOINING_TYPE_RANGES.len();
    while lo < hi {
        let mid = (lo + hi) >> 1;
        let (first, last, jt) = ASTRAL_JOINING_TYPE_RANGES[mid];
        if cp < first {
            hi = mid;
        } else if cp > last {
            lo = mid + 1;
        } else {
            return jt;
        }
    }
    JT_U
}

#[inline]
fn joining_type(low_jt: &[u8], cp: u32) -> u8 {
    if cp < 0x0900 {
        low_jt[cp as usize]
    } else if cp < 0x10000 {
        joining_type_bmp_search(cp as u16)
    } else {
        joining_type_astral_search(cp)
    }
}

#[inline]
fn joining_group(jg_lut: &[u8], cp: u32) -> u8 {
    if (0x0600..=0x08FF).contains(&cp) { jg_lut[(cp - 0x0600) as usize] } else { NO_GROUP }
}

#[inline]
fn is_joining(jt: u8) -> bool {
    jt == JT_D || jt == JT_R || jt == JT_L || jt == JT_C
}

#[inline]
fn decode_utf16(text: &[u16], i: usize) -> (u32, usize) {
    let c0 = text[i];
    if (0xD800..=0xDBFF).contains(&c0) && i + 1 < text.len() {
        let c1 = text[i + 1];
        if (0xDC00..=0xDFFF).contains(&c1) {
            let cp = 0x10000 + (u32::from(c0 - 0xD800) << 10) + u32::from(c1 - 0xDC00);
            return (cp, 2);
        }
    }
    (u32::from(c0), 1)
}

#[inline]
fn joins_left(g: &[Grapheme], i: usize) -> bool {
    let cur = g[i];
    if !is_joining(cur.jtype) || cur.jtype == JT_R {
        return false;
    }
    if i + 1 < g.len() {
        let next = g[i + 1];
        is_joining(next.jtype) && next.jtype != JT_L
    } else {
        false
    }
}

#[inline]
fn joins_right(g: &[Grapheme], i: usize) -> bool {
    let cur = g[i];
    if !is_joining(cur.jtype) || cur.jtype == JT_L {
        return false;
    }
    if i > 0 {
        let prev = g[i - 1];
        is_joining(prev.jtype) && prev.jtype != JT_R
    } else {
        false
    }
}

#[inline]
fn form_code_of(g: &[Grapheme], i: usize) -> u8 {
    let right = joins_right(g, i);
    let left = joins_left(g, i);
    if right {
        if left { 2 } else { 3 }
    } else if left {
        1
    } else {
        0
    }
}

#[inline]
fn match_token(tok: CompiledToken, x: Grapheme, form: u8) -> bool {
    match tok {
        CompiledToken::Any => is_joining(x.jtype),
        CompiledToken::Tatweel => x.base == TATWEEL,
        CompiledToken::Mask(mask) => {
            usize::from(x.group_id) < GROUP_COUNT && (mask[usize::from(form)] & (1u128 << x.group_id)) != 0
        }
    }
}

fn resolve_run(
    g: &[Grapheme],
    run: &[usize],
    rules: &[CompiledRule],
    forms: &mut Vec<u8>,
    priorities: &mut Vec<u8>,
    out: &mut Vec<KashidaPoint>,
) {
    let len = run.len();
    if len < 2 {
        return;
    }
    forms.clear();
    for &idx in run {
        forms.push(form_code_of(g, idx));
    }
    let last_is_c = g[run[len - 1]].jtype == JT_C;
    priorities.clear();
    priorities.resize(len - 1, NONE_PRIORITY);

    for rule in rules {
        let m = rule.len;
        if m > len {
            continue;
        }
        let start_lo = if rule.trailing { len - m } else { 0 };
        let start_hi = if rule.leading { 0 } else { len - m };
        if rule.trailing && (last_is_c || start_lo > start_hi) {
            continue;
        }
        for start in start_lo..=start_hi {
            let mut matched = true;
            for k in 0..m {
                if !match_token(rule.tokens[k], g[run[start + k]], forms[start + k]) {
                    matched = false;
                    break;
                }
            }
            if !matched {
                continue;
            }
            let point = (start + rule.gap) as isize - 1;
            if point < 0 || point > (len - 2) as isize {
                continue;
            }
            let p_idx = point as usize;
            priorities[p_idx] = match rule.weight {
                Weight::Suppress => NONE_PRIORITY,
                Weight::Score { base, min } => {
                    let dist = (len as i32 - rule.floor as i32).abs();
                    (base - dist).max(min) as u8
                }
            };
        }
    }

    for (point, &priority) in priorities.iter().enumerate() {
        if priority == NONE_PRIORITY {
            continue;
        }
        let mut index = run[point];
        while index + 1 < g.len() && g[index + 1].seat {
            index += 1;
        }
        out.push(KashidaPoint { offset: g[index].end as u32, index: index as u32, priority });
    }
}

/// Finds all kashida insertion points in `text` (UTF-16 code units) for built-in
/// `preset_id` (`0` = naskh, `1` = simple, `2` = nastaliq), appending results in
/// logical order into `out`.
pub fn find_kashida_points(text: &[u16], preset_id: u32, ws: &mut WorkBuf, out: &mut Vec<KashidaPoint>) {
    out.clear();
    if text.len() < 2 {
        return;
    }
    ws.ensure_tables();
    if !ws.ensure_preset(preset_id) {
        return;
    }

    // Split into grapheme clusters.
    ws.graphemes.clear();
    let len = text.len();
    let mut i = 0;
    while i < len {
        let (base, step) = decode_utf16(text, i);
        i += step;
        let mut jtype = joining_type(&ws.low_jt, base);
        let mut non_joining_after = false;
        let mut join_causing_after = false;
        let mut mark = false;
        while i < len {
            let (cp, cstep) = decode_utf16(text, i);
            let t = joining_type(&ws.low_jt, cp);
            if cp != ZWJ && cp != ZWNJ && t != JT_T {
                break;
            }
            if t == JT_U {
                non_joining_after = true;
            } else if t == JT_C {
                join_causing_after = true;
            } else if t == JT_T {
                mark = true;
            }
            i += cstep;
        }
        if non_joining_after {
            if jtype == JT_D || jtype == JT_C {
                jtype = JT_R;
            } else if jtype == JT_L || jtype == JT_T {
                jtype = JT_U;
            }
        } else if jtype == JT_D && join_causing_after {
            jtype = JT_C;
        }
        ws.graphemes.push(Grapheme {
            end: i,
            base,
            group_id: joining_group(&ws.jg_lut, base),
            jtype,
            seat: base == TATWEEL && mark,
        });
    }

    // Stream joined runs without per-run allocation.
    let preset_idx = preset_id as usize;
    let rules = &ws.presets[preset_idx];
    let g = &ws.graphemes;
    ws.run.clear();
    for (idx, x) in g.iter().enumerate() {
        if x.jtype == JT_T || x.seat {
            continue;
        }
        if !is_joining(x.jtype) {
            if ws.run.len() >= 2 {
                resolve_run(g, &ws.run, rules, &mut ws.forms, &mut ws.priorities, out);
            }
            ws.run.clear();
            continue;
        }
        if let Some(&last) = ws.run.last()
            && (g[last].jtype == JT_R || x.jtype == JT_L)
        {
            if ws.run.len() >= 2 {
                resolve_run(g, &ws.run, rules, &mut ws.forms, &mut ws.priorities, out);
            }
            ws.run.clear();
        }
        ws.run.push(idx);
    }
    if ws.run.len() >= 2 {
        resolve_run(g, &ws.run, rules, &mut ws.forms, &mut ws.priorities, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(preset: u32, word: &str) -> Vec<(u32, u8)> {
        let utf16: Vec<u16> = word.encode_utf16().collect();
        let mut ws = WorkBuf::new();
        let mut out = Vec::new();
        find_kashida_points(&utf16, preset, &mut ws, &mut out);
        out.into_iter().map(|p| (p.index, p.priority)).collect()
    }

    #[test]
    fn naskh_vectors_match_raqim() {
        assert_eq!(find(PRESET_NASKH, "بط"), vec![(0, 7)]);
        assert_eq!(find(PRESET_NASKH, "مبط"), vec![(1, 8)]);
        assert_eq!(find(PRESET_NASKH, "ممبط"), vec![(0, 3), (2, 9)]);
        assert_eq!(find(PRESET_NASKH, "مممبط"), vec![(0, 2), (1, 2), (3, 8)]);
        assert_eq!(find(PRESET_NASKH, "ممبم"), vec![(0, 3), (2, 6)]);
        assert_eq!(find(PRESET_NASKH, "بب"), vec![]);
        assert_eq!(find(PRESET_NASKH, "ببب"), vec![(0, 2)]);
        assert_eq!(find(PRESET_NASKH, "ببر"), vec![(0, 6), (1, 2)]);
        assert_eq!(find(PRESET_NASKH, "ببم"), vec![(1, 5)]);
        assert_eq!(find(PRESET_NASKH, "تبين"), vec![(2, 6)]);
        assert_eq!(find(PRESET_NASKH, "مببب"), vec![]);
        assert_eq!(find(PRESET_NASKH, "بحه"), vec![(1, 9)]);
        assert_eq!(find(PRESET_NASKH, "مسعد"), vec![(2, 3)]);
        assert_eq!(find(PRESET_NASKH, "كلمة"), vec![(2, 9)]);
        assert_eq!(find(PRESET_NASKH, "سعي"), vec![]);
        assert_eq!(find(PRESET_NASKH, "به"), vec![(0, 9)]);
        assert_eq!(find(PRESET_NASKH, "لا"), vec![]);
        assert_eq!(find(PRESET_NASKH, "يهتم"), vec![(0, 6), (1, 6), (2, 6)]);
    }

    #[test]
    fn naskh_seat_tatweels_and_utf16_offsets() {
        assert_eq!(find(PRESET_NASKH, "ٱلرَّحۡمَـٰنِ"), vec![(3, 2), (5, 2)]);
        assert_eq!(find(PRESET_NASKH, "ٱلۡعَـٰلَمِینَ"), vec![(3, 1), (6, 4)]);
        assert_eq!(find(PRESET_NASKH, "ٱلصَّـٰلِحَـٰتِ"), vec![(3, 5)]);

        let word = "ٱلرَّحۡمَـٰنِ";
        let utf16: Vec<u16> = word.encode_utf16().collect();
        let mut ws = WorkBuf::new();
        let mut out = Vec::new();
        find_kashida_points(&utf16, PRESET_NASKH, &mut ws, &mut out);
        let prefix = String::from_utf16(&utf16[..out[0].offset as usize]).unwrap();
        assert_eq!(prefix, "ٱلرَّحۡ");
    }

    #[test]
    fn simple_and_nastaliq_vectors() {
        assert_eq!(find(PRESET_SIMPLE, "سبت"), vec![(0, 8), (1, 3)]);
        assert_eq!(find(PRESET_SIMPLE, "بيبت"), vec![(2, 3)]);
        assert_eq!(find(PRESET_SIMPLE, "بني"), vec![(0, 5), (1, 3)]);
        assert_eq!(find(PRESET_SIMPLE, "لا"), vec![]);
        assert_eq!(find(PRESET_SIMPLE, "لب"), vec![(0, 3)]);
        assert!(find(PRESET_SIMPLE, "بـت").contains(&(1, 9)));

        assert_eq!(find(PRESET_NASTALIQ, "يهتم"), vec![(1, 6), (2, 6)]);
        assert_eq!(find(PRESET_NASTALIQ, "سقتم"), vec![(2, 6)]);
        assert_eq!(find(PRESET_NASTALIQ, "متهم"), vec![]);
        assert_eq!(find(PRESET_NASTALIQ, "بحه"), vec![(1, 5)]);
    }

    #[test]
    fn non_arabic_and_zwj_zwnj() {
        assert_eq!(find(PRESET_NASKH, "word"), vec![]);
        assert_eq!(find(PRESET_NASKH, "١٤٤٥"), vec![]);
        assert_eq!(find(PRESET_NASKH, "و"), vec![]);
        assert_eq!(find(PRESET_NASKH, "ب\u{200c}ط"), vec![]);
        // ZWJ after final heh prevents trailing `.` rule (`* 9 @Heh .`) from overriding `[:4:] @Hah 3\0 ... @Heh`.
        assert_eq!(find(PRESET_NASKH, "بحه\u{200d}"), vec![(1, 2)]);
        // In `simple`, trailing rules (`3 * .`, `4 {@Feh} .`) do not fire when final letter carries ZWJ.
        assert_eq!(find(PRESET_SIMPLE, "بف"), vec![(0, 4)]);
        assert_eq!(find(PRESET_SIMPLE, "بف\u{200d}"), vec![]);
    }
}
