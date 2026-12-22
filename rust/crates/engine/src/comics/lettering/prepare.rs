//! House rules for lettering. A scalar carries a pair of indices into
//! the original string and run table. Only the final pass materializes
//! styles and a UTF-16 source map, including expansions.
use super::super::parse::space;
use super::{LetterText, Marks};
use crate::paragraph::upper_unit;
use postext_measure::rich::tokenize::joins_letters;

/// Editorial policy for one balloon, caption or sound effect.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TextPolicy<'a> {
    /// Language tag controlling casing and punctuation.
    pub locale: &'a str,
    /// Set punctuation for an upright column.
    pub vertical: bool,
    /// Remove a terminal ideographic or fullwidth stop.
    /// The default follows the language (Japanese and Chinese).
    pub drop_final_stop: Option<bool>,
    /// Capitalize cased letters, allowing multi-character expansions.
    pub uppercase: bool,
    /// Set each em dash as two hyphens.
    pub double_dash: bool,
    /// Leave author-supplied emphasis unchanged. By default emphasis is
    /// bold italic, upright for joining or East Asian runs.
    pub preserve_emphasis: bool,
    /// The lettering face can set an ellipsis. Use three stops otherwise.
    pub ellipsis: bool,
}

impl Default for TextPolicy<'_> {
    fn default() -> Self {
        Self {
            locale: "und",
            vertical: false,
            drop_final_stop: None,
            uppercase: false,
            double_dash: false,
            preserve_emphasis: false,
            ellipsis: true,
        }
    }
}

impl TextPolicy<'_> {
    /// Select the punctuation form using advances measured at the
    /// same face, variation and size. Missing measurements use U+2026.
    pub fn with_advances(mut self, stop: f64, ellipsis: f64) -> Self {
        self.ellipsis = stop <= 0.0 || !stop.is_finite() || !ellipsis.is_finite() || ellipsis >= stop * 1.5;
        self
    }
}

#[derive(Clone, Copy, Debug)]
struct Unit {
    at: usize,
    run: usize,
    ch: char,
    repeat: bool,
}

/// Reusable scratch space. One preparer can process a whole book
/// sequentially. Results own all their text, marks and source positions.
#[derive(Default, Debug)]
pub struct Preparer {
    units: Vec<Unit>,
}

pub(super) fn east(ch: char) -> bool {
    matches!(ch,'\u{3000}'..='\u{30ff}'|'\u{3400}'..='\u{9fff}'|'\u{f900}'..='\u{faff}'|'\u{ff00}'..='\u{ffef}')
}

fn dots(ch: char) -> bool {
    matches!(ch, '…' | '‥')
}

fn collapsible(ch: char) -> bool {
    !matches!(ch, '\u{a0}' | '\u{202f}' | '\n' | '\u{3000}') && space(ch)
}

fn whitespace(input: &LetterText, units: &mut Vec<Unit>) {
    let mut previous_space = false;
    for (run, r) in input.runs.iter().enumerate() {
        let mut i = r.units.start;
        for ch in input.value[r.bytes.clone()].chars() {
            let at = i;
            i += ch.len_utf16();
            let merge = collapsible(ch);
            let skip = merge && (previous_space || units.last().is_some_and(|u| u.ch == '\n'));
            previous_space = merge;
            if skip {
                continue;
            }
            if ch == '\n'
                && let Some(s) = units.last_mut().filter(|u| u.ch == ' ')
            {
                // Both the position and the styling come from the
                // beginning of the replacement, even on a forced break.
                s.ch = '\n';
                continue;
            }
            units.push(Unit { ch: if merge { ' ' } else { ch }, at, run, repeat: false });
        }
    }
}

// A long series of stops is consumed just once. The replacement uses
// the first mark and, when three stops are kept, the first three offsets.
fn stops(units: &mut [Unit], ellipsis: bool) -> usize {
    let (mut i, mut write) = (0, 0);
    while i < units.len() {
        let start = units[i];
        let mut j = i + 1;
        if start.ch == '.' {
            let mut n = 1;
            loop {
                let k = if units.get(j).is_some_and(|u| u.ch == ' ') { j + 1 } else { j };
                if !units.get(k).is_some_and(|u| u.ch == '.') {
                    break;
                }
                n += 1;
                j = k + 1;
            }
            if n >= 3 {
                if ellipsis {
                    units[write] = Unit { ch: '…', ..start };
                    write += 1;
                } else {
                    for k in 0..3 {
                        units[write + k] = Unit { at: units[i + k].at, ..start };
                    }
                    write += 3;
                }
                i = j;
                continue;
            }
        }
        // Keep a pair (possibly separated by a space) literally.
        units.copy_within(i..j, write);
        write += j - i;
        i = j;
    }
    write
}

fn compact(units: &mut [Unit]) -> usize {
    let mut write = 0;
    let mut east_exclamation = false;
    for i in 0..units.len() {
        let ch = units[i].ch;
        if ch == ' '
            && write > 0
            && let Some(next) = units.get(i + 1)
        {
            let left = units[write - 1].ch;
            let right = next.ch;
            if (east(left) || dots(left)) && (east(right) || dots(right) || matches!(right, '!' | '?'))
                || east_exclamation && dots(right)
                || dots(left) && !space(right)
            {
                continue;
            }
        }
        if !matches!(ch, '!' | '?') {
            east_exclamation = east(ch);
        }
        units[write] = units[i];
        write += 1;
    }
    write
}

fn punctuation(units: &mut [Unit], ja: bool, zh: bool, policy: TextPolicy<'_>) {
    let mut i = 0;
    while i < units.len() {
        let start = units[i];
        if zh && start.ch == '…' {
            let mut end = i + 1;
            while end < units.len() && units[end].ch == '…' {
                end += 1;
            }
            for unit in &mut units[i..end] {
                unit.run = start.run;
            }
            units[end - 1].repeat = (end - i) % 2 == 1;
            i = end;
        } else if policy.vertical && (ja || zh) && matches!(start.ch, '!' | '?') {
            let mut end = i + 1;
            while end < units.len() && matches!(units[end].ch, '!' | '?') {
                end += 1;
            }
            let pair = ja && end - i == 2;
            for unit in &mut units[i..end] {
                unit.run = start.run;
                if !pair {
                    unit.ch = if unit.ch == '!' { '！' } else { '？' };
                }
            }
            i = end;
        } else {
            if policy.double_dash && start.ch == '—' {
                units[i].ch = '-';
                units[i].repeat = true;
            }
            i += 1;
        }
    }
}

fn capital(c: char, turkic: bool, mut emit: impl FnMut(char)) {
    if !c.is_lowercase() {
        emit(c);
    } else if turkic && c == 'i' {
        emit('İ');
    } else if matches!(c,'\u{370}'..='\u{3ff}'|'\u{1f00}'..='\u{1fff}') {
        emit(char::from_u32(u32::from(upper_unit(c as u16, true))).unwrap_or(c));
    } else {
        c.to_uppercase().for_each(emit);
    }
}

impl LetterText {
    /// Apply a lettering policy and retain the original coordinate
    /// system. Use [Preparer] to share scratch space between calls.
    pub fn prepare(&self, policy: TextPolicy<'_>) -> Self {
        Preparer::default().prepare(self, policy)
    }
}

impl Preparer {
    /// Prepare a styled logical string for line fitting.
    pub fn prepare(&mut self, input: &LetterText, policy: TextPolicy<'_>) -> LetterText {
        let mut out = LetterText::with_capacity(input.value.len(), input.original.len());
        self.prepare_into(input, policy, &mut out);
        out
    }

    /// Replace the result while retaining its buffers. Useful for
    /// repeated edits and for trials with a different punctuation face.
    pub fn prepare_into(&mut self, input: &LetterText, policy: TextPolicy<'_>, out: &mut LetterText) {
        out.value.clear();
        out.original.clear();
        out.runs.clear();
        self.units.clear();
        self.units.reserve(input.original.len());
        whitespace(input, &mut self.units);
        let Some(start) = self.units.iter().position(|u| !space(u.ch)) else { return };
        let end = self.units.iter().rposition(|u| !space(u.ch)).unwrap() + 1;
        let units = &mut self.units[start..end];
        let language = policy.locale.trim().split(['-', '_']).next().unwrap_or("");
        let ja = language.eq_ignore_ascii_case("ja");
        let zh = language.eq_ignore_ascii_case("zh");
        let turkic = (language.eq_ignore_ascii_case("tr") || language.eq_ignore_ascii_case("az"))
            && !policy.locale.contains('_')
            && policy.locale.trim() == policy.locale;
        let mut len = stops(units, policy.ellipsis);
        if ja || zh {
            len = compact(&mut units[..len]);
        }
        punctuation(&mut units[..len], ja, zh, policy);
        if policy.drop_final_stop.unwrap_or(ja || zh) && len > 0 && matches!(units[len - 1].ch, '。' | '．') {
            len -= 1;
        }
        let units = &units[..len];
        let marks = |u: &Unit| &input.runs[u.run].marks;
        let emph = |u: &Unit| u.ch != '\n' && (marks(u).bold || marks(u).italic);
        let mut run_end = 0;
        let mut slant = false;
        for (i, u) in units.iter().enumerate() {
            if i >= run_end && !policy.preserve_emphasis && emph(u) {
                run_end = i + 1;
                slant = !(east(u.ch) || joins_letters(u.ch));
                while run_end < len && emph(&units[run_end]) {
                    let c = units[run_end].ch;
                    slant = slant && !east(c) && !joins_letters(c);
                    run_end += 1;
                }
            }
            let m = marks(u);
            let face;
            let m = if i < run_end && (!m.bold || m.italic != slant) {
                face = Marks { bold: true, italic: slant, ..m.clone() };
                &face
            } else {
                m
            };
            let source = input.original[u.at];
            if policy.uppercase {
                capital(u.ch, turkic, |c| out.push(c, m, [source; 2]));
            } else {
                let next = input.original[u.at + u.ch.len_utf16() - 1];
                out.push(u.ch, m, [source, next]);
            }
            if u.repeat {
                out.push(u.ch, m, [source; 2]);
            }
        }
    }
}
