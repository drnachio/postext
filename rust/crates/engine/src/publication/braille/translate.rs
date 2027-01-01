use super::{
    BLANK, Code, Grade,
    cells::{Table, sign},
};
use crate::Diagnostic;
use serde_json::Value;
use std::ops::Range;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

/// A text run with its original emphasis, or pre-transcribed six-dot cells.
#[derive(Clone, Copy, Debug)]
pub enum Piece<'a> {
    /// Prose with independent typeform indicators.
    Text {
        /// Text before literary translation.
        value: &'a str,
        /// Bold typeform.
        bold: bool,
        /// Italic typeform.
        italic: bool,
    },
    /// A pre-transcribed expression. Valid cells and spaces are preserved.
    Cells(&'a str),
}
impl<'a> From<&'a str> for Piece<'a> {
    fn from(value: &'a str) -> Self {
        Self::Text { value, bold: false, italic: false }
    }
}

/// Unpaginated cells together with findings requiring attention.
#[derive(Clone, Debug)]
pub struct Translation {
    /// Unicode six-dot braille, with blank cells between words.
    pub cells: String,
    /// Character substitutions or omissions and their counts.
    pub diagnostics: Vec<Diagnostic>,
}
/// Translate a single run without Markdown interpretation.
pub fn translate(text: &str, code: Code, grade: Grade) -> Translation {
    translate_pieces(&[text.into()], code, grade)
}
/// Translate a sequence without losing word context at style boundaries.
pub fn translate_pieces(pieces: &[Piece<'_>], code: Code, grade: Grade) -> Translation {
    translate_pieces_with(pieces, code, grade, None, None)
}

/// What happened to one character in the supplied text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Substitution {
    /// The character has no representation in the selected code.
    Untranslated,
    /// The sign comes from the UEB fallback table.
    Borrowed,
    /// The code has only the base letter.
    Accent,
}

/// Translate with an optional table in the public `BrailleTable` shape.
/// The observer sees every substitution in source order, including repeats.
/// Separately, the returned diagnostics group occurrences for a book report.
pub fn translate_pieces_with<'a>(
    pieces: &[Piece<'_>],
    code: Code,
    grade: Grade,
    table: Option<&'a Value>,
    observer: Option<&'a mut dyn FnMut(Substitution, char)>,
) -> Translation {
    let mut t = Translator::new(code);
    if let Some(data) = table {
        t.table = Table::new(code, data);
    }
    t.observer = observer;
    let mut source = Words::default();
    for piece in pieces {
        match *piece {
            Piece::Text { value, bold, italic } => source.text(value, bold, italic),
            Piece::Cells(value) => {
                for cell in value.chars() {
                    source.push(cell, RAW)
                }
            }
        }
    }
    let cells = t.words(&mut source, grade);
    let mut diagnostics = Vec::new();
    if grade == Grade::Contracted && code != Code::Ueb {
        diagnostics.push(Diagnostic::warning(
            "braille.gradeUnavailable",
            format!("Grade 2 is written for UEB only: the {} text is uncontracted (grade 1)", code.key()),
        ));
    }
    t.report(&mut diagnostics);
    Translation { cells, diagnostics }
}

/// The characters of `Default_Ignorable_Code_Point`: a variation selector,
/// a direction mark, a filler.
fn ignorable(c: char) -> bool {
    matches!(u32::from(c), 0xad | 0x34f | 0x61c | 0x115f..=0x1160 | 0x17b4..=0x17b5 | 0x180b..=0x180f | 0x200b..=0x200f
        | 0x202a..=0x202e | 0x2060..=0x206f | 0x3164 | 0xfe00..=0xfe0f | 0xfeff | 0xffa0 | 0xfff0..=0xfff8
        | 0x1bca0..=0x1bca3 | 0x1d173..=0x1d17a | 0xe0000..=0xe0fff)
}
/// Whether a character shows nothing in a message, which gives its code.
fn blank(c: char) -> bool {
    c.is_control()
        || matches!(c, '\u{2800}' | '\u{fff9}'..='\u{fffb}')
        || matches!(c.general_category(), GeneralCategory::PrivateUse)
        || c.general_category_group() == GeneralCategoryGroup::Separator
}

// The source editor uses the ECMAScript whitespace set (not U+0085).
// Keep spaces on the edges of a piece until all runs have been joined.
fn normalized(value: &str) -> impl Iterator<Item = char> {
    value.nfc().filter_map(|c| match c {
        '\u{ad}' | '\u{fffc}' | '\u{200b}'..='\u{200d}' | '\u{2060}' | '\u{feff}' => None,
        '‐' | '‑' => Some('-'),
        c if c.is_whitespace() && c != '\u{85}' => Some(' '),
        _ => Some(c),
    })
}

/// Normalize a print run for braille, retaining a space at either edge.
pub fn normalize(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    for c in normalized(text) {
        if c != ' ' || !result.ends_with(' ') {
            result.push(c)
        }
    }
    result
}

#[derive(Default)]
struct Tally {
    counts: Vec<(char, usize)>,
    more: bool,
}
impl Tally {
    fn add(&mut self, c: char) {
        // One that prints nothing is no loss.
        if ignorable(c) {
            return;
        }
        if let Some((_, n)) = self.counts.iter_mut().find(|(seen, _)| *seen == c) {
            *n += 1;
        } else if self.counts.len() < 12 {
            self.counts.push((c, 1))
        } else {
            self.more = true
        }
    }
    fn report(self, issues: &mut Vec<Diagnostic>, code: &'static str, mut text: String) {
        if self.counts.is_empty() {
            return;
        }
        text.push_str(
            &self
                .counts
                .iter()
                .map(|(c, n)| if blank(*c) { format!("U+{:04X} ×{n}", u32::from(*c)) } else { format!("\"{c}\" ×{n}") })
                .collect::<Vec<_>>()
                .join(", "),
        );
        if self.more {
            text.push_str(", …")
        }
        issues.push(Diagnostic::warning(code, text))
    }
}

const BOLD: u8 = 1;
const ITALIC: u8 = 2;
const RAW: u8 = 4;
const LETTER: u8 = 8;
const CAPITAL_WORD: u8 = 16;
const CAPITAL_PASSAGE: u8 = 32;
const CAPITAL_END: u8 = 64;
const CAPITAL_COVERED: u8 = 128;
#[derive(Clone, Copy, Default)]
struct Unit {
    ch: char,
    flags: u8,
    before: u8,
    after: u8,
}
impl Unit {
    fn raw(self) -> bool {
        self.flags & RAW != 0
    }
    fn letter(self) -> bool {
        self.flags & LETTER != 0
    }
    fn alphanumeric(self) -> bool {
        self.letter() || self.ch.is_ascii_digit()
    }
    fn capital(self) -> bool {
        self.letter() && self.ch.to_lowercase().next() != Some(self.ch)
    }
}
#[derive(Default)]
pub(super) struct Words {
    units: Vec<Unit>,
    words: Vec<Range<usize>>,
    separated: bool,
    emphasis: u8,
}
impl Words {
    fn push(&mut self, ch: char, flags: u8) {
        let n = self.units.len();
        if self.separated || self.words.is_empty() {
            self.words.push(n..n + 1);
            self.separated = false;
        } else if let Some(w) = self.words.last_mut() {
            w.end += 1;
        }
        self.units.push(Unit { ch, flags, ..Unit::default() });
    }
    pub fn raw(&mut self, value: &str) {
        for c in value.chars() {
            match c {
                ' ' => self.push(BLANK, RAW),
                '\u{2800}'..='\u{283f}' => self.push(c, RAW),
                _ => self.push(c, 0),
            }
        }
    }
    pub fn plain(&mut self, value: &str) {
        self.text(value, false, false)
    }
    pub fn text(&mut self, value: &str, bold: bool, italic: bool) {
        let flags = (u8::from(bold) * BOLD) | (u8::from(italic) * ITALIC);
        self.emphasis |= flags;
        for c in normalized(value) {
            if c == ' ' {
                self.separated = true;
                continue;
            }
            let letter = if c.is_ascii() {
                c.is_ascii_alphabetic()
            } else {
                c.general_category_group() == GeneralCategoryGroup::Letter
            };
            self.push(c, flags | if letter { LETTER } else { 0 })
        }
    }
    // CBFU §2.1. A capital word may contain punctuation. Mixed case
    // and alphanumerics use individual indicators, even inside a run.
    fn french_capitals(&mut self) {
        let mut start = 0;
        while start < self.words.len() {
            let mut end = start;
            while end < self.words.len() {
                let w = &self.units[self.words[end].clone()];
                if !w.iter().any(|u| u.capital())
                    || w.iter().any(|u| u.raw() || u.ch.is_ascii_digit() || (u.letter() && !u.capital()))
                {
                    break;
                }
                end += 1;
            }
            let passage = end - start >= 4;
            for k in start..end {
                let word = &mut self.units[self.words[k].clone()];
                let mut letters = word.iter_mut().filter(|u| u.capital());
                let Some(first) = letters.next() else { continue };
                if !passage && letters.next().is_none() {
                    continue;
                }
                first.flags |= if !passage {
                    CAPITAL_WORD
                } else if k == start {
                    CAPITAL_PASSAGE
                } else if k + 1 == end {
                    CAPITAL_END
                } else {
                    0
                };
                for u in word {
                    u.flags |= CAPITAL_COVERED
                }
            }
            start = end + 1;
        }
    }
    fn marks(&mut self, flag: u8) {
        if self.emphasis & flag == 0 {
            return;
        }
        let mut spans = Vec::with_capacity(self.words.len());
        for range in &self.words {
            let mut first = None;
            let mut last = 0;
            let mut full = true;
            let mut rest = false;
            for k in range.clone() {
                let u = self.units[k];
                if !u.alphanumeric() {
                    continue;
                }
                if u.flags & flag != 0 {
                    first.get_or_insert(k);
                    last = k;
                    rest = false;
                } else {
                    full = false;
                    rest = true;
                }
            }
            spans.push((first, last, full && first.is_some(), rest));
        }
        let mut w = 0;
        while w < spans.len() {
            let (Some(first), _, full, _) = spans[w] else {
                w += 1;
                continue;
            };
            let mut end = w;
            if full {
                while end + 1 < spans.len() && spans[end + 1].2 {
                    end += 1
                }
            }
            if end - w >= 3 {
                self.units[first].before |= flag << 2;
                self.units[spans[end].1].after |= flag;
            } else {
                for &(start, last, _, rest) in &spans[w..=end] {
                    if let Some(start) = start {
                        self.units[start].before |= flag
                    }
                    if rest {
                        self.units[last].after |= flag
                    }
                }
            }
            w = end + 1;
        }
    }
}

pub(super) struct Translator<'a> {
    pub table: Table<'a>,
    observer: Option<&'a mut dyn FnMut(Substitution, char)>,
    missing: Tally,
    borrowed: Tally,
    bare: Tally,
}
impl<'a> Translator<'a> {
    pub fn new(code: Code) -> Self {
        Self {
            table: code.table(),
            observer: None,
            missing: Tally::default(),
            borrowed: Tally::default(),
            bare: Tally::default(),
        }
    }
    fn record(&mut self, kind: Substitution, c: char) {
        if let Some(observer) = &mut self.observer {
            observer(kind, c);
        }
        match kind {
            Substitution::Untranslated => self.missing.add(c),
            Substitution::Borrowed => self.borrowed.add(c),
            Substitution::Accent => self.bare.add(c),
        }
    }
    pub fn report(self, issues: &mut Vec<Diagnostic>) {
        let name = self.table.code.key();
        self.missing.report(
            issues,
            "braille.untranslated",
            format!("Characters with no braille in the {name} code were left out: "),
        );
        self.borrowed.report(
            issues,
            "braille.borrowedSign",
            format!("Signs the {name} code lacks were written with their UEB sign: "),
        );
        self.bare.report(
            issues,
            "braille.accentDropped",
            format!("Accented letters the {name} code has no cell for were written without the accent: "),
        );
    }
    pub fn text(&mut self, s: &str, grade: Grade) -> String {
        let mut input = Words::default();
        input.plain(s);
        self.words(&mut input, grade)
    }
    pub fn words(&mut self, input: &mut Words, grade: Grade) -> String {
        if self.table.data["emphasis"].is_object() {
            input.marks(BOLD);
            input.marks(ITALIC);
        }
        if self.table.code == Code::French && !self.table.data["capitalWord"].is_object() {
            input.french_capitals();
        }
        let mut result = String::with_capacity(input.units.len() * 3);
        for span in &input.words {
            let at = result.len();
            if at > 0 {
                result.push(BLANK)
            }
            let begin = result.len();
            self.word(&input.units[span.clone()], grade, &mut result);
            if result.len() == begin {
                result.truncate(at)
            }
        }
        result
    }
    fn emphasis(&self, flags: u8, ending: bool, out: &mut String) {
        if flags == 0 {
            return;
        }
        for (f, key) in [(BOLD, "bold"), (ITALIC, "italic")] {
            let which = if flags & f != 0 {
                if ending { "end" } else { "word" }
            } else if flags & (f << 2) != 0 {
                "passage"
            } else {
                continue;
            };
            if let Some(s) = self.table.data["emphasis"][key][which].as_str() {
                out.push_str(s)
            }
        }
    }
    fn word(&mut self, word: &[Unit], grade: Grade, out: &mut String) {
        let t = self.table;
        let mut numeric = false;
        let mut capitals = false;
        let mut has_content = false;
        let short = if grade == Grade::Contracted && t.code == Code::Ueb { contraction(word, t) } else { None };
        let mut i = 0;
        while i < word.len() {
            let u = word[i];
            let c = u.ch;
            let next = word.get(i + 1);
            self.emphasis(u.before, false, out);
            if let Some((range, sign)) = &short
                && range.start == i
            {
                out.push_str(sign);
                i = range.end - 1;
                has_content = true;
            } else if u.raw() {
                out.push(c);
                numeric = false;
                capitals = false;
                has_content = true;
            } else if c.is_ascii_digit() {
                if !numeric {
                    out.push_str(t.value("numberSign"))
                }
                numeric = true;
                has_content = true;
                out.push_str(t.digit(c));
            } else if numeric
                && next.is_some_and(|x| x.ch.is_ascii_digit())
                && let Some(s) = t.number_punctuation(c)
            {
                out.push_str(s);
            } else {
                let was_numeric = numeric;
                // CBFU §1.2. The Antoine modifier lasts until a space,
                // a return to the base value, or a switch to raw cells.
                numeric &= t.code == Code::French;
                if u.letter() {
                    let upper = u.capital();
                    let lower = c.to_lowercase().next().unwrap_or(c);
                    if t.code == Code::French {
                        if numeric
                            && (i == 0 || !word[i - 1].letter())
                            && word[i..].iter().take_while(|u| u.letter()).any(|u| {
                                // The fourth-series letters also represent digits.
                                u.ch.to_lowercase().next().is_some_and(|c| "âêîôûëïüœ".contains(c))
                            })
                        {
                            out.push('⠰'); // CBFU §1.7, before the entire literal sequence.
                            numeric = false;
                        }
                    } else if t.code == Code::Spanish && t.value("digitLetters").contains(c) {
                        // CBE B 2 §8.2. Even a leading letter can be part
                        // of a number (b1d4). Prefix each ambiguous letter.
                        if was_numeric
                            || ((i == 0 || !word[i - 1].alphanumeric())
                                && word[i..]
                                    .iter()
                                    .find(|u| !t.value("digitLetters").contains(u.ch))
                                    .is_some_and(|u| u.ch.is_ascii_digit()))
                        {
                            if !was_numeric {
                                out.push_str(t.value("numberSign"))
                            }
                            out.push_str(t.value("letterAfterNumber"));
                            numeric = true;
                        }
                    } else if t.code == Code::Ueb
                        && was_numeric
                        && !upper
                        && t.value("digitLetters").contains(lower.nfd().next().unwrap_or(lower))
                    {
                        out.push_str(t.value("letterAfterNumber"));
                    }
                    if u.flags & CAPITAL_COVERED != 0 {
                        let capital = t.value("capital");
                        if u.flags & CAPITAL_PASSAGE != 0 {
                            out.push('⠒')
                        }
                        if u.flags & CAPITAL_WORD != 0 {
                            out.push_str(capital)
                        }
                        if u.flags & (CAPITAL_PASSAGE | CAPITAL_END | CAPITAL_WORD) != 0 {
                            out.push_str(capital)
                        }
                    } else if upper && !capitals {
                        if t.data["capitalWord"].is_object() && next.is_some_and(|x| x.capital()) {
                            capitals = true;
                            out.push_str(t.nested("capitalWord", "start"));
                        } else {
                            out.push_str(t.value("capital"));
                        }
                    } else if !upper && capitals {
                        out.push_str(t.nested("capitalWord", "end"));
                        capitals = false;
                    }
                    self.letter(c, lower, out);
                    has_content = true;
                } else if c == '\'' || c == '’' && i != 0 && word[i - 1].letter() {
                    out.push_str(t.value("apostrophe"))
                } else if matches!(c, '"' | '„') {
                    out.push_str(t.value(if has_content { "quoteClose" } else { "quoteOpen" }))
                } else if c == '-' {
                    out.push_str(t.value("hyphen"))
                } else if let Some(s) = t.punctuation(c) {
                    out.push_str(s)
                } else if let Some(s) = Code::Ueb.table().punctuation(c) {
                    if c != '’' {
                        self.record(Substitution::Borrowed, c)
                    }
                    out.push_str(s);
                } else {
                    self.record(Substitution::Untranslated, c)
                }
            }
            self.emphasis(word[i].after, true, out);
            i += 1;
        }
    }
    fn letter(&mut self, c: char, lower: char, out: &mut String) {
        let t = self.table;
        if let Some(s) = t.letter(lower)
            && c.to_lowercase().nth(1).is_none()
        {
            out.push_str(s);
            return;
        }
        let mut decomposition = c.to_lowercase().nfd();
        let Some(letter) = decomposition.next().and_then(|b| t.letter(b)) else {
            self.record(Substitution::Untranslated, c);
            return;
        };
        let before = out.len();
        for accent in decomposition {
            if let Some(a) = t.accent(accent) {
                out.push_str(a)
            } else {
                out.truncate(before);
                self.record(Substitution::Accent, c);
                break;
            }
        }
        out.push_str(letter)
    }
}
fn contraction(word: &[Unit], t: Table<'_>) -> Option<(Range<usize>, String)> {
    let mut start = 0;
    let mut end = word.len();
    while start < end && !word[start].raw() && "\"“‘«„([{¿¡".contains(word[start].ch) {
        start += 1
    }
    while end > start && !word[end - 1].raw() && "\"”’»)]},.;:!?…".contains(word[end - 1].ch) {
        end -= 1
    }
    let units = &word[start..end];
    if units.is_empty() || units.len() > 16 || units.iter().any(|u| u.raw() || !u.ch.is_ascii_alphabetic()) {
        return None;
    }
    let mut lower = [0_u8; 16];
    for (i, u) in units.iter().enumerate() {
        lower[i] = u.ch.to_ascii_lowercase() as u8
    }
    let lower = std::str::from_utf8(&lower[..units.len()]).ok()?;
    let caps = if units.iter().all(|u| u.ch.is_lowercase()) {
        ""
    } else if units.len() > 1 && units.iter().all(|u| u.ch.is_uppercase()) {
        t.nested("capitalWord", "start")
    } else if units[0].ch.is_uppercase() && units[1..].iter().all(|u| u.ch.is_lowercase()) {
        t.value("capital")
    } else {
        return None;
    };
    let text = if let Some(sign) = sign(lower) {
        format!("{caps}{sign}")
    } else if units.len() == 1 && !"aio".contains(lower) && t.data["grade1"].is_object() {
        format!("{}{caps}{}", t.nested("grade1", "symbol"), t.letter(lower.as_bytes()[0] as char)?)
    } else {
        return None;
    };
    Some((start..end, text))
}
