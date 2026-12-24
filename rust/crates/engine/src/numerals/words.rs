//! Counters spelled out, for headings such as "Chapter One" or "Глава
//! первая". A language without words of its own takes the English ones.
mod arabic;
mod germanic;
mod greek;
mod romance;
mod slavic;
mod spanish;

use super::format_numeral;
use crate::language::tag::{normalized, parts};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Gender {
    Masculine,
    Feminine,
    Neuter,
}

impl Gender {
    /// Position in a row that lists the three genders in this order.
    fn index(self) -> usize {
        self as usize
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Case {
    Lower,
    Capital,
    Upper,
}

/// What a template asks for after its colon: `ordinal-feminine`, `Words`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct Spelled {
    ordinal: bool,
    case: Case,
    gender: Option<Gender>,
    /// The Arabic hundreds as the older editions write them.
    classical: bool,
}

impl Spelled {
    pub(crate) fn parse(style: &str) -> Option<Self> {
        let mut parts = style.split('-');
        let (ordinal, case) = match parts.next()? {
            "words" => (false, Case::Lower),
            "Words" => (false, Case::Capital),
            "WORDS" => (false, Case::Upper),
            "ordinal" => (true, Case::Lower),
            "Ordinal" => (true, Case::Capital),
            "ORDINAL" => (true, Case::Upper),
            _ => return None,
        };
        let mut out = Self { ordinal, case, gender: None, classical: false };
        for part in parts {
            match part.to_ascii_lowercase().as_str() {
                "f" | "feminine" => out.gender = Some(Gender::Feminine),
                "m" | "masculine" => out.gender = Some(Gender::Masculine),
                "n" | "neuter" => out.gender = Some(Gender::Neuter),
                "classical" => out.classical = true,
                "modern" => out.classical = false,
                _ => return None,
            }
        }
        Some(out)
    }

    /// A number past the words of the language is printed in digits.
    pub(crate) fn format(self, n: u32, locale: &str) -> String {
        if n == 0 {
            return String::new();
        }
        let tag = normalized(locale);
        let p = parts(&tag);
        let words = self.words(n as usize, p.language, p.script, p.region);
        match self.case {
            Case::Lower => words,
            Case::Upper => capitals(&words),
            Case::Capital => {
                let mut chars = words.chars();
                let first = chars.next().map(|c| c.to_uppercase().collect::<String>()).unwrap_or_default();
                first + chars.as_str()
            }
        }
    }

    fn words(self, n: usize, language: &str, script: &str, region: &str) -> String {
        let feminine = self.gender == Some(Gender::Feminine);
        if matches!(language, "zh" | "ja") {
            let series = match (language, script) {
                ("ja", _) => "japanese-informal",
                (_, "hant") => "trad-chinese-informal",
                _ => "simp-chinese-informal",
            };
            return format!("{}{}", if self.ordinal { "第" } else { "" }, format_numeral(n as i64, series));
        }
        if language == "ar" {
            return arabic::words(n, self.ordinal, feminine, self.classical).unwrap_or_else(|| n.to_string());
        }
        let slavic = if language == "sr" && script == "latn" { None } else { slavic::words(language) };
        let short = slavic.is_some() || matches!(language, "es" | "ca" | "pt" | "el" | "grc");
        if n > if self.ordinal && short { 999 } else { 999_999 } {
            return n.to_string();
        }
        if let Some(words) = slavic {
            return if self.ordinal {
                words.ordinal(n, self.gender.unwrap_or(words.heading))
            } else {
                words.cardinal(n, self.gender.unwrap_or(Gender::Masculine))
            };
        }
        match (language, self.ordinal) {
            ("el" | "grc", false) => greek::cardinal(n, self.gender.unwrap_or(Gender::Neuter)),
            ("el" | "grc", true) => greek::ordinal(n, self.gender.unwrap_or(Gender::Neuter)),
            ("es", false) => spanish::cardinal(n, feminine),
            ("es", true) => spanish::ordinal(n, feminine),
            ("fr", false) => romance::french(n, feminine),
            ("fr", true) => romance::french_ordinal(n, feminine),
            ("it", false) => romance::italian(n, feminine),
            ("it", true) => romance::italian_ordinal(n, feminine),
            ("ca", false) => romance::catalan(n, feminine),
            ("ca", true) => romance::catalan_ordinal(n, feminine),
            ("pt", false) => romance::portuguese(n, feminine, !matches!(region, "" | "br")),
            ("pt", true) => romance::portuguese_ordinal(n, feminine),
            ("de", ordinal) => {
                let words = if ordinal { germanic::german_ordinal(n, self.gender) } else { germanic::german(n) };
                // Swiss German has no ß.
                if matches!(region, "ch" | "li") { words.replace('ß', "ss") } else { words }
            }
            (_, false) => germanic::english(n),
            (_, true) => germanic::english_ordinal(n),
        }
    }
}

/// Greek capitals carry no accent, and a German ß becomes two letters.
fn capitals(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match u16::try_from(c as u32) {
            Ok(unit @ (0x370..=0x3ff | 0x1f00..=0x1fff)) => {
                out.extend(char::from_u32(crate::paragraph::upper_unit(unit, true).into()))
            }
            _ => out.extend(c.to_uppercase()),
        }
    }
    out
}

/// The text up to its last space or hyphen, and the last word.
fn last_word(words: &str) -> (&str, &str) {
    words.split_at(words.rfind([' ', '-']).map_or(0, |i| i + 1))
}

/// Rewrite every word, leaving the separators where they are.
fn each_word(words: &str, separators: &[char], change: impl Fn(&str) -> String) -> String {
    words
        .split_inclusive(separators)
        .map(|part| {
            let word = part.trim_end_matches(separators);
            change(word) + &part[word.len()..]
        })
        .collect()
}

fn joined(parts: &[&str], separator: &str) -> String {
    parts.iter().copied().filter(|s| !s.is_empty()).collect::<Vec<_>>().join(separator)
}

#[cfg(test)]
mod tests;
