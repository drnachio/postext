//! Passage and document rules above the language-neutral Liang trie.
use super::{Dictionary, Languages, packed, tag_of};
use crate::utf16::Utf16 as _;
use crate::{Offset, Result};
use postext_measure::rich::tokenize::joining_script_in;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;
#[cfg(feature = "csl")]
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategory, GeneralCategoryGroup, UnicodeGeneralCategory};

const SHY: char = '\u{ad}';
const APOSTROPHE: [char; 2] = ['\'', '’'];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Overrides {
    words: BTreeMap<String, Vec<usize>>,
    capitals: BTreeMap<String, Vec<usize>>,
}
fn capital(word: &str) -> bool {
    word.chars().next().is_some_and(|c| {
        matches!(c.general_category(), GeneralCategory::UppercaseLetter | GeneralCategory::TitlecaseLetter)
    })
}

impl Overrides {
    fn insert(&mut self, entry: &str) {
        let mut points = Vec::new();
        let mut word = String::new();
        let mut at = 0;
        for c in entry.nfc() {
            if c == '-' {
                if at != 0 && points.last() != Some(&at) {
                    points.push(at);
                }
            } else {
                word.push(c);
                at += c.len_utf16();
            }
        }
        if word.is_empty() {
            return;
        }
        points.retain(|&p| p < at);
        let table = if capital(&word) { &mut self.capitals } else { &mut self.words };
        table.insert(word.to_lowercase(), points);
    }

    fn get(&self, lower: &str, capital: bool) -> Option<&[usize]> {
        (if capital { self.capitals.get(lower) } else { None }).or_else(|| self.words.get(lower)).map(Vec::as_slice)
    }
}

/// A document's overrides. Defaults leave the bundled rules in force.
/// Definitions are case insensitive unless they start with a capital.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Hyphenation {
    /// Minimum length of a run. Defaults to four for Catalan, five otherwise.
    pub minimum: Option<usize>,
    /// Override minimum number of units preceding a division.
    pub left: Option<usize>,
    /// Override minimum number of units following a division.
    pub right: Option<usize>,
    /// Keep initial capitals whole unless explicitly overridden.
    pub protect_capitals: bool,
    global: Overrides,
    languages: BTreeMap<String, Overrides>,
}

impl Hyphenation {
    /// Add a dictionary exception, e.g. "You-Tube" or "Alice".
    /// A language-specific definition wins over the global one.
    pub fn exception(&mut self, locale: Option<&str>, entry: &str) {
        match locale {
            Some(lang) => self
                .languages
                .entry(tag_of(lang).unwrap_or_else(|| lang.to_ascii_lowercase()))
                .or_default()
                .insert(entry),
            None => self.global.insert(entry),
        }
    }

    /// Keep the capitalized words of a name together, for cited authors.
    pub fn protect_name(&mut self, name: &str) {
        for range in runs(name, Class::Name) {
            let word = &name[range];
            if capital(word) {
                self.global.capitals.entry(lower(word)).or_default();
            }
        }
    }

    /// The lengths alone, without the words of the document.
    pub(crate) fn limits(&self) -> Self {
        Self { minimum: self.minimum, left: self.left, right: self.right, ..Self::default() }
    }

    pub(crate) fn has_overrides(&self) -> bool {
        self.protect_capitals
            || !self.global.words.is_empty()
            || !self.global.capitals.is_empty()
            || !self.languages.is_empty()
    }

    fn apply(&self, word: &str, lang: &str, names: &BTreeSet<String>, points: &mut Vec<(usize, char)>) {
        if !self.has_overrides() && names.is_empty() {
            return;
        }
        let local = self.languages.get(lang);
        for range in runs(word, Class::Name) {
            if word[..range.start].ends_with(SHY) || word[range.end..].starts_with(SHY) {
                continue;
            }
            let run = &word[range.clone()];
            let key = lower(run);
            let cap = capital(run);
            let custom = local.and_then(|m| m.get(&key, cap)).or_else(|| self.global.get(&key, cap));
            if let Some(breaks) =
                custom.or_else(|| (cap && (self.protect_capitals || names.contains(&key))).then_some(&[][..]))
            {
                points.retain(|&(i, c)| c != SHY || i <= range.start || i >= range.end);
                if !breaks.is_empty() && key.utf16_len() == run.utf16_len() {
                    points.extend(
                        super::positions(run, breaks.iter().copied())
                            .into_iter()
                            .map(|pos| (pos.utf8 + range.start, SHY)),
                    );
                }
            }
        }
        points.sort_unstable();
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Class {
    Legacy,
    Unicode,
    Cyrillic,
    Catalan,
    Name,
}
fn class(lang: &str) -> Class {
    match lang {
        "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "kk" | "ky" | "tt" | "ba" | "tg" | "mn" => Class::Cyrillic,
        "ca" => Class::Catalan,
        "en-us" | "en-gb" | "es" | "fr" | "de" | "it" | "pt" | "nl" | "el" | "grc" => Class::Legacy,
        _ => Class::Unicode,
    }
}
fn letter(c: char) -> bool {
    if c.is_ascii() {
        c.is_ascii_alphabetic()
    } else {
        matches!(c.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Mark)
    }
}

fn runs(word: &str, mode: Class) -> impl Iterator<Item = Range<usize>> + '_ {
    let mut at = None;
    word.char_indices().chain([(word.len(), '\0')]).filter_map(move |(i, c)| {
        let inside = match mode {
            Class::Legacy => {
                packed::legacy_bits().get(c as usize >> 3).is_some_and(|b| b & (1 << (c as usize & 7)) != 0)
            }
            _ => {
                letter(c)
                    || mode != Class::Name && (APOSTROPHE.contains(&c) || c == SHY)
                    || mode == Class::Unicode
                        && (matches!(c, '_' | '\u{200c}' | '\u{200d}')
                            || c.general_category() == GeneralCategory::DecimalNumber)
                    || matches!(mode, Class::Name | Class::Catalan)
                        && c == '·'
                        && word[..i].ends_with(['l', 'L'])
                        && word[i + 2..].starts_with(['l', 'L'])
            }
        };
        if inside {
            at.get_or_insert(i);
            None
        } else {
            at.take().map(|start| start..i)
        }
    })
}

fn cyrillic(dict: &Dictionary, word: &str, min: usize, left: usize, right: usize) -> Vec<usize> {
    let mut simple = String::new();
    let mut map = Vec::new();
    let mut letters = 0;
    for (i, c) in word.char_indices() {
        if matches!(c, '\u{300}' | '\u{301}') {
            continue;
        }
        let ch = if matches!(c, '\'' | '’' | 'ʼ') { '\'' } else { c };
        map.push((simple.len(), i, letters));
        simple.push(ch);
        if ch != '\'' {
            letters += ch.len_utf16()
        }
    }
    if letters < min {
        return vec![];
    }
    dict.limited_points(&simple, left, right)
        .into_iter()
        .filter_map(|p| {
            let (_, i, before) = map[map.binary_search_by_key(&p.utf8, |e| e.0).ok()?];
            if before < left || letters - before < right || simple[..p.utf8].ends_with('\'') {
                return None;
            }
            let mut rest = simple[p.utf8..].chars();
            let next = rest.next()?;
            if matches!(next, 'ь' | 'Ь' | 'ъ' | 'Ъ' | '\'')
                || matches!(next, 'й' | 'Й')
                    && !rest.next().is_some_and(|c| "аеёиоуыэюяіїєүөәұ".contains(c.to_lowercase().next().unwrap()))
            {
                return None;
            }
            Some(i)
        })
        .collect()
}

fn catalan(word: &str, i: usize, next_break: usize) -> bool {
    let prev = word[..i].chars().next_back().unwrap();
    let vowel = |c| "aeiouàèéíïòóúüAEIOUÀÈÉÍÏÒÓÚÜ".contains(c);
    let mut next = word[i..next_break].chars();
    let head = next.next().unwrap();
    !APOSTROPHE.contains(&prev)
        && (!vowel(prev) || !vowel(head) || "iuIU".contains(head) && next.next().is_some_and(vowel))
}
fn elision(lang: &str, word: &str, i: usize, left: usize, right: usize) -> bool {
    fn scan(chars: impl Iterator<Item = char>) -> (usize, bool) {
        let (mut count, mut apostrophe) = (0, false);
        for c in chars {
            if APOSTROPHE.contains(&c) {
                apostrophe = true
            } else if letter(c) {
                count += c.len_utf16()
            } else {
                break;
            }
        }
        (count, apostrophe)
    }
    let before = scan(word[..i].chars().rev());
    let after = scan(word[i..].chars());
    if (before.1 || after.1) && (before.0 < left || after.0 < right) {
        return false;
    }
    if matches!(lang, "it" | "fr") {
        if word[..i].ends_with(APOSTROPHE) {
            return false;
        }
        if let Some(j) = word[i..].find(|c| !letter(c))
            && word[i + j..].starts_with(APOSTROPHE)
        {
            let stripped = word[i..i + j].nfd().collect::<String>().to_lowercase().replace("qu", "q");
            if !stripped.contains(['a', 'e', 'i', 'o', 'u', 'y']) {
                return false;
            }
        }
    }
    true
}

impl Dictionary {
    fn divide(&self, word: &str, lang: &str, rules: &Hyphenation, out: &mut Vec<(usize, char)>) {
        let mode = class(lang);
        let left = rules.left.unwrap_or(self.left);
        let right = rules.right.unwrap_or(self.right);
        let min = rules.minimum.unwrap_or(if lang == "ca" { 4 } else { 5 });
        let mut end = 0;
        for range in runs(word, mode) {
            if matches!(mode, Class::Legacy | Class::Unicode) && end > 0 && word[end..range.start].contains('/') {
                out.push((range.start, '\u{200b}'));
            }
            end = range.end;
            let run = &word[range.clone()];
            if run.len() < min || run.utf16_len() < min || run.contains(SHY) {
                continue;
            }
            if mode == Class::Cyrillic {
                out.extend(cyrillic(self, run, min, left, right).into_iter().map(|i| (range.start + i, SHY)));
                continue;
            }
            let turkish = lang == "tr" && run.contains(['İ', 'I']);
            let normalized =
                if turkish { Cow::Owned(run.replace('İ', "i").replace('I', "ı")) } else { Cow::Borrowed(run) };
            let mut candidates = self.limited_points(&normalized, left, right);
            if turkish {
                candidates = super::positions(run, candidates.iter().map(|p| p.utf16))
            }
            let apostrophe = run.contains(APOSTROPHE)
                && (matches!(lang, "en-us" | "en-gb" | "it" | "fr")
                    || lang == "ca" && (rules.left.is_some() || rules.right.is_some()));
            for (k, &Offset { utf8: i, .. }) in candidates.iter().enumerate() {
                if mode == Class::Catalan && !catalan(run, i, candidates.get(k + 1).map_or(run.len(), |p| p.utf8)) {
                    continue;
                }
                if apostrophe && !elision(lang, run, i, left, right) {
                    continue;
                }
                out.push((range.start + i, SHY));
            }
        }
    }
}

fn lower(word: &str) -> String {
    word.nfc().collect::<String>().to_lowercase()
}

impl Languages {
    /// The words of these names that start with a capital.
    #[cfg(feature = "csl")]
    pub(crate) fn words_of<'a>(names: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
        names
            .flat_map(|name| runs(name, Class::Name).map(move |range| &name[range]))
            .filter(|word| capital(word))
            .map(lower)
            .collect()
    }
    /// The words that are kept whole where they start with a capital.
    #[cfg(feature = "csl")]
    pub(crate) fn names(&self) -> Arc<BTreeSet<String>> {
        self.names.clone()
    }
    /// Keep these words whole where they start with a capital. An exception
    /// of the document wins. Tells whether the set changed.
    #[cfg(feature = "csl")]
    pub(crate) fn keep_names(&mut self, names: Arc<BTreeSet<String>>) -> bool {
        let changed = names != self.names;
        self.names = names;
        changed
    }

    /// Apply a passage dictionary and document rules, preserving the original
    /// code points. U+00AD marks a discretionary hyphen and U+200B a slash
    /// break. A missing dictionary leaves the passage unchanged.
    pub fn hyphenate(&mut self, text: &str, locale: &str, rules: &Hyphenation) -> Result<String> {
        let Some(dict) = self.dictionary(locale)? else { return Ok(text.to_owned()) };
        let lang = tag_of(locale).unwrap_or_else(|| locale.to_ascii_lowercase());
        let mut out = String::with_capacity(text.len());
        let mut points = vec![];
        let mut input = vec![];
        let mut offset = 0;
        for word in text.split_whitespace() {
            let start = word.as_ptr() as usize - text.as_ptr() as usize;
            out.push_str(&text[offset..start]);
            offset = start + word.len();
            points.clear();
            let joined = if word.is_ascii() {
                false
            } else {
                input.clear();
                input.extend(word.encode_utf16());
                joining_script_in(&input)
            };
            if !joined {
                if lang == "el" && word.chars().any(|c| ('\u{1f00}'..='\u{1fff}').contains(&c)) {
                    if let Some(greek) = self.dictionary("grc")? {
                        greek.divide(word, "grc", rules, &mut points);
                    }
                } else {
                    dict.divide(word, &lang, rules, &mut points);
                }
            }
            rules.apply(word, &lang, &self.names, &mut points);
            let mut from = 0;
            for &(i, c) in &points {
                out.push_str(&word[from..i]);
                out.push(c);
                from = i;
            }
            out.push_str(&word[from..]);
        }
        out.push_str(&text[offset..]);
        Ok(out)
    }
}
