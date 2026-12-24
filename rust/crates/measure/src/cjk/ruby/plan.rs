//! Size once with both neighbours, then resettle only the groups
//! touching a candidate line edge. Scratch data are sparse in the
//! number of annotations, independent of the number of unmarked cells.
use super::{Allow, Base, CjkClass, CjkUnit, EPS, Overhang, Placement, Side, UFLAG_RUBY, UnitKind, blank, jis};
use crate::cjk::units::{UFLAG_ATOMIC, UFLAG_AUTO, UFLAG_KUNTEN, UFLAG_NOTE, UFLAG_RUN};

#[derive(Default, Clone, Copy)]
struct Word {
    allow: Allow,
    // Exclusive index into the sparse array.
    end: usize,
}

#[derive(Default)]
pub(in crate::cjk) struct Plan<'a> {
    bases: &'a [Base],
    words: Vec<Word>,
    placed: Vec<Placement>,
}

fn kana(cp: u16) -> bool {
    matches!(cp,0x3041..=0x3096|0x309d..=0x309f|0x30a1..=0x30fa|0x30fc..=0x30ff|0x31f0..=0x31ff|0xff66..=0xff9f)
}

fn adjacent<'a>(u: &CjkUnit, bases: &'a [Base]) -> Option<&'a Base> {
    if !u.flag(UFLAG_RUBY) {
        return None;
    }
    bases.binary_search_by_key(&u.text_start, |b| b.start).ok().map(|i| &bases[i])
}

impl<'a> Plan<'a> {
    pub(in crate::cjk) fn new(bases: &'a [Base], units: &mut [CjkUnit], text: &[u16]) -> Option<Self> {
        if bases.is_empty() {
            return Some(Self::default());
        }
        let mut plan =
            Self { bases, words: vec![Word::default(); bases.len()], placed: vec![Placement::default(); bases.len()] };
        let mut i = 0;
        let mut k = 0;
        while k < units.len() {
            if !units[k].flag(UFLAG_RUBY) {
                k += 1;
                continue;
            }
            let b = bases.get(i)?;
            if b.start != units[k].text_start {
                return None;
            }
            let Some(j) = b.jis else {
                i += 1;
                k += 1;
                continue;
            };
            let mut n = 1;
            if j.word != 0 {
                while k + n < units.len() && units[k + n].flag(UFLAG_RUBY) {
                    let next = bases.get(i + n)?;
                    if next.side != b.side || next.jis.is_none_or(|v| v.word != j.word) {
                        break;
                    }
                    n += 1;
                }
            }
            let allow = Allow {
                start: plan.hang(units, k.checked_sub(1), true, j.overhang, b.em, text),
                end: plan.hang(units, Some(k + n), false, j.overhang, b.em, text),
            };
            let word = &bases[i..i + n];
            let out = &mut plan.placed[i..i + n];
            jis::layout(word, j.align, allow, out);
            jis::growth(word, j.align, allow, out, &mut units[k..k + n]);
            plan.words[i..i + n].fill(Word { allow, end: i + n });
            for (unit, p) in units[k..k + n].iter_mut().zip(out) {
                unit.width = p.width;
            }
            k += n;
            i += n;
        }
        if i != bases.len() {
            return None;
        }

        // Phonetic readings without Japanese rules centre independently.
        i = 0;
        for k in 0..units.len() {
            let u = &units[k];
            if !u.flag(UFLAG_RUBY) {
                continue;
            }
            let b = &bases[i];
            if b.jis.is_none() {
                let neighbor = |v: Option<&CjkUnit>| {
                    let Some(v) = v.filter(|v| v.kind == UnitKind::Text && !v.flag(UFLAG_ATOMIC | UFLAG_NOTE)) else {
                        return 0.;
                    };
                    let q = b.em * 0.25;
                    let Some(other) = adjacent(v, bases) else {
                        return q;
                    };
                    if b.side != other.side || b.side == Side::Right {
                        return q;
                    }
                    let gap = if b.zhuyin && other.zhuyin { q * 0.6 } else { q };
                    q.min((v.width - other.reading) * 0.5 - gap)
                };
                let allow =
                    Allow { start: neighbor(k.checked_sub(1).map(|p| &units[p])), end: neighbor(units.get(k + 1)) };
                let side = b.side == Side::Right;
                let width =
                    if side { b.width + b.reading } else { b.width.max(b.reading - 2. * allow.start.min(allow.end)) };
                plan.words[i] = Word { allow, end: i + 1 };
                plan.placed[i] = Placement {
                    start: b.start,
                    width,
                    inset: if side { 0. } else { (width - b.width) * 0.5 },
                    dx: if side { b.width } else { (width - b.reading) * 0.5 },
                    ..Default::default()
                };
                units[k].width = width;
            }
            i += 1;
        }
        Some(plan)
    }

    fn hang(
        &self,
        units: &[CjkUnit],
        index: Option<usize>,
        before: bool,
        mode: Overhang,
        em: f64,
        text: &[u16],
    ) -> f64 {
        let Some(k) = index.filter(|&k| k < units.len()) else { return 0. };
        let u = &units[k];
        if mode == Overhang::None || u.flag(UFLAG_ATOMIC | UFLAG_NOTE) {
            return 0.;
        }
        if u.kind == UnitKind::Space {
            return if mode == Overhang::Quarter || u.flag(UFLAG_AUTO) {
                0.
            } else {
                u.width.min(if mode == Overhang::Any { em * 0.5 } else { em })
            };
        }
        if let Some(b) = adjacent(u, self.bases) {
            return match mode {
                Overhang::Quarter => ((u.width - b.reading) * 0.5 - em * 0.25).clamp(0., em * 0.25),
                Overhang::Any => ((u.width - b.reading) * 0.5).clamp(0., em * 0.5),
                _ => 0.,
            };
        }
        if mode == Overhang::Quarter {
            return em * 0.25;
        }
        if mode == Overhang::Any {
            return em * 0.5;
        }
        // One intervening glyph cannot be borrowed by both readings.
        if before
            && k > 0
            && let Some(b) = adjacent(&units[k - 1], self.bases)
            && b.jis.is_some()
            && let Ok(i) = self.bases.binary_search_by_key(&b.start, |p| p.start)
        {
            let p = self.placed[i];
            if p.dx + b.reading + p.gap * f64::from(b.count - 1) > p.width + EPS {
                return 0.;
            }
        }
        let class = if before { u.last } else { u.first };
        if class == CjkClass::Opening {
            return em * 0.5;
        }
        if blank(class) {
            return em;
        }
        if u.punct.valid {
            return em.min(if before { u.punct.blank_end() } else { u.punct.blank_start() });
        }
        if !u.flag(UFLAG_RUN) && u.graphemes == 1 && u.first_cp(text).is_some_and(kana) { em } else { 0. }
    }

    /// A word with kanbun marks keeps its layout at the edges of a line.
    pub(in crate::cjk) fn freeze(&self, units: &mut [CjkUnit]) {
        let (mut i, mut k) = (0, 0);
        while k < units.len() {
            if !units[k].flag(UFLAG_RUBY) {
                k += 1;
                continue;
            }
            let n = (self.words[i].end - i).min(units.len() - k);
            if units[k..k + n].iter().any(|u| u.flag(UFLAG_KUNTEN)) {
                units[k..k + n].iter_mut().for_each(|u| u.place = [0.; 2]);
            }
            (i, k) = (i + n, k + n);
        }
    }

    /// The reading of a character: its place, the advances of the character
    /// and of the reading, and its side.
    pub(in crate::cjk) fn reading(&self, u: &CjkUnit) -> Option<(Placement, f64, f64, Side)> {
        let i = self.bases.binary_search_by_key(&u.text_start, |b| b.start).ok()?;
        let (b, p) = (&self.bases[i], self.placed[i]);
        Some((p, b.width, b.reading + p.gap * f64::from(b.count.max(1) - 1), b.side))
    }

    pub(in crate::cjk) fn joined(&self, a: &CjkUnit, b: &CjkUnit) -> bool {
        if !a.flag(UFLAG_RUBY) || !b.flag(UFLAG_RUBY) {
            return false;
        }
        self.bases.binary_search_by_key(&a.text_start, |s| s.start).is_ok_and(|i| self.words[i].end > i + 1)
    }

    pub(in crate::cjk) fn line(&self, units: &mut [CjkUnit], out: &mut Vec<Placement>) -> Option<()> {
        if self.bases.is_empty() {
            return Some(());
        }
        let mut k = 0;
        while k < units.len() {
            if !units[k].flag(UFLAG_RUBY) {
                k += 1;
                continue;
            }
            let i = out.len();
            let b = self.bases.get(i)?;
            if b.start != units[k].text_start {
                return None;
            }
            let word = self.words[i];
            let n = (word.end - i).min(units.len() - k);
            let first = k == 0;
            let last = k + n == units.len();
            out.extend_from_slice(&self.placed[i..i + n]);
            let marked = units[k..k + n].iter().any(|u| u.flag(UFLAG_KUNTEN));
            if (first || last) && !marked {
                if let Some(j) = b.jis {
                    let allow = Allow {
                        start: if first { 0. } else { word.allow.start },
                        end: if last { 0. } else { word.allow.end },
                    };
                    jis::layout(&self.bases[i..i + n], j.align, allow, &mut out[i..]);
                } else if units.len() > 1 && b.side != Side::Right {
                    let reach = if b.reading > b.width { b.reading } else { (b.width + b.reading) * 0.5 };
                    let spend = if first { word.allow.end } else { word.allow.start };
                    let p = &mut out[i];
                    p.width = p.width.min(b.width.max(reach - spend));
                    p.inset = if first { 0. } else { p.width - b.width };
                    p.dx = if b.reading <= b.width {
                        p.inset + (b.width - b.reading) * 0.5
                    } else if first {
                        0.
                    } else {
                        p.width - b.reading
                    };
                }
            }
            for (u, p) in units[k..k + n].iter_mut().zip(&out[i..]) {
                u.width = p.width + if u.flag(UFLAG_KUNTEN) { u.full_width } else { 0. };
            }
            k += n;
        }
        Some(())
    }
}
