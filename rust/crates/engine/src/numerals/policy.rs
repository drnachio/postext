//! Resolve publishing conventions without consulting the host locale.
use super::format_numeral;
use crate::language::tag::{normalized, parts};

/// Digits for decimal counters, independent of writing direction.
/// A named nondecimal series keeps its own alphabet.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum DigitSystem {
    /// European digits 0–9.
    #[default]
    Latin,
    /// Arabic-Indic digits ٠–٩.
    ArabicIndic,
    /// Extended Arabic-Indic digits ۰–۹.
    ExtendedArabicIndic,
}

impl DigitSystem {
    /// Read one of the three exact configuration names.
    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "latn" => Some(Self::Latin),
            "arab" => Some(Self::ArabicIndic),
            "arabext" => Some(Self::ExtendedArabicIndic),
            _ => None,
        }
    }

    /// The Unicode numbering system identifier used by Postext.
    pub fn name(self) -> &'static str {
        match self {
            Self::Latin => "latn",
            Self::ArabicIndic => "arab",
            Self::ExtendedArabicIndic => "arabext",
        }
    }

    /// Resolve a document setting. An omitted, automatic or unknown choice
    /// uses the locale's Unicode numbering extension, then the conventions
    /// for books in the given language and region.
    pub fn resolve(setting: Option<&str>, locale: &str) -> Self {
        if let Some(value) = setting.and_then(Self::from_name) {
            return value;
        }
        let tag = normalized(locale);
        if let Some(value) = extension(&tag) {
            return value;
        }
        let parts = parts(&tag);
        match (parts.language, parts.region) {
            ("ar", "ma" | "dz" | "tn" | "ly" | "mr" | "eh") => Self::Latin,
            ("ar", _) => Self::ArabicIndic,
            ("fa" | "ps", _) | ("ur", "in") => Self::ExtendedArabicIndic,
            _ => Self::Latin,
        }
    }

    /// Name of the effective series in the VDT. The authored series is
    /// still needed to distinguish a decimal zero from an explicit zero.
    pub fn style(self, series: &str) -> &str {
        match (series, self) {
            ("decimal", Self::ArabicIndic) => "arabic-indic",
            ("decimal", Self::ExtendedArabicIndic) => "persian",
            _ => series,
        }
    }

    /// A visible decimal zero for lists and template padding.
    pub(crate) fn zero(self) -> char {
        match self {
            Self::Latin => '0',
            Self::ArabicIndic => '٠',
            Self::ExtendedArabicIndic => '۰',
        }
    }

    /// Format an integer in a canonical series. Only decimal and padded
    /// decimal adapt to this digit choice. Literal strings never pass here.
    pub fn format(self, n: i64, series: &str) -> String {
        if self == Self::Latin || !matches!(series, "decimal" | "decimal-02") {
            return format_numeral(n, series);
        }
        if n <= 0 {
            return String::new();
        }
        let mut s = format_numeral(n, self.style("decimal"));
        if series == "decimal-02" && n < 10 {
            s.insert(0, self.zero())
        }
        s
    }
}

// Inspect keys in the Unicode extension only. A private-use sequence
// or a second type component cannot choose the document's digits.
fn extension(tag: &str) -> Option<DigitSystem> {
    let mut fields = tag.split('-');
    let language = fields.next()?;
    if !(2..=8).contains(&language.len()) || language.len() == 4 || !language.bytes().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    let mut fields = fields.peekable();
    while let Some(field) = fields.next() {
        if field == "x" {
            return None;
        }
        if field == "u" {
            while let Some(key) = fields.next() {
                if key.len() <= 1 {
                    return None;
                }
                if key == "nu" {
                    let value = fields.next()?;
                    if fields.peek().is_some_and(|s| s.len() > 2) {
                        return None;
                    }
                    return DigitSystem::from_name(value);
                }
            }
        }
    }
    None
}

const STYLES: &[&str] = &[
    "decimal",
    "lower-roman",
    "upper-roman",
    "lower-alpha",
    "upper-alpha",
    "simp-chinese-informal",
    "trad-chinese-informal",
    "simp-chinese-formal",
    "trad-chinese-formal",
    "japanese-informal",
    "japanese-formal",
    "hiragana",
    "katakana",
    "hiragana-iroha",
    "katakana-iroha",
    "cjk-decimal",
    "cjk-heavenly-stem",
    "cjk-earthly-branch",
    "circled-decimal",
    "fullwidth-decimal",
    "arabic-indic",
    "persian",
    "abjad",
    "hijai",
    "arabic-abjad",
    "arabic-abjad-maghrebi",
    "lower-russian",
    "upper-russian",
    "lower-ukrainian",
    "upper-ukrainian",
    "lower-belorussian",
    "upper-belorussian",
    "lower-bulgarian",
    "upper-bulgarian",
    "lower-serbian",
    "upper-serbian",
    "lower-macedonian",
    "upper-macedonian",
];

/// Canonical series for a Postext format field or one-character token.
/// Names ignore ASCII case. Tokens are case sensitive. An unknown
/// directive keeps the active series, while initial page settings default
/// to decimal. Counter templates have additional options of their own.
pub fn parse_number_format(raw: &str, locale: &str) -> Option<&'static str> {
    let token = raw.trim();
    Some(match token {
        "1" => "decimal",
        "i" => "lower-roman",
        "I" => "upper-roman",
        "a" => "lower-alpha",
        "A" => "upper-alpha",
        "〇" => "cjk-decimal",
        "①" => "circled-decimal",
        "甲" => "cjk-heavenly-stem",
        "子" => "cjk-earthly-branch",
        "１" => "fullwidth-decimal",
        "壱" => "japanese-formal",
        "あ" => "hiragana",
        "ア" => "katakana",
        "い" => "hiragana-iroha",
        "イ" => "katakana-iroha",
        "١" => "arabic-indic",
        "۱" => "persian",
        "أبجد" => "abjad",
        "أبتث" => "hijai",
        "一" | "壹" => {
            let tag = normalized(locale);
            let info = parts(&tag);
            match (token, info.language, info.script) {
                ("一", "ja", _) => "japanese-informal",
                ("一", _, "hant") => "trad-chinese-informal",
                ("一", _, _) => "simp-chinese-informal",
                (_, _, "hant") => "trad-chinese-formal",
                _ => "simp-chinese-formal",
            }
        }
        "а" | "А" => {
            let tag = normalized(locale);
            let (low, high) = match parts(&tag).language {
                "uk" => ("lower-ukrainian", "upper-ukrainian"),
                "be" => ("lower-belorussian", "upper-belorussian"),
                "bg" => ("lower-bulgarian", "upper-bulgarian"),
                "sr" => ("lower-serbian", "upper-serbian"),
                "mk" => ("lower-macedonian", "upper-macedonian"),
                _ => ("lower-russian", "upper-russian"),
            };
            if token == "а" { low } else { high }
        }
        _ => {
            if let Some(s) = STYLES.iter().find(|s| s.eq_ignore_ascii_case(token)) {
                return Some(*s);
            }
            match token.to_ascii_lowercase().as_str() {
                "arabic" => "decimal",
                "roman-lower" => "lower-roman",
                "roman-upper" => "upper-roman",
                "alpha-lower" | "lower-latin" => "lower-alpha",
                "alpha-upper" | "upper-latin" => "upper-alpha",
                "cjk-ideographic" => "trad-chinese-informal",
                "urdu" => "persian",
                "maghrebi-abjad" => "arabic-abjad-maghrebi",
                "arabic-alpha" | "arabic-alphabetic" => "hijai",
                _ => return None,
            }
        }
    })
}
