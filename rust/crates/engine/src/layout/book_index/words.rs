//! What an index prints beside its terms, in its language.
use crate::language::tag::{normalized, parts};
use serde_json::Value;

pub(in crate::layout) struct Words {
    pub see: String,
    pub also: String,
    /// What follows the targets of a "see also" whose verb comes last.
    pub after: &'static str,
    pub symbols: String,
    pub numbers: String,
    /// Before a cross-reference, after its label and between two targets.
    pub before: String,
    pub gap: &'static str,
    pub join: &'static str,
    pub italic: bool,
    pub separator: String,
    pub between: String,
    pub range: String,
}

/// Capitals of a character in a language. Turkish keeps the dot of its i.
pub(super) fn upper(c: char, language: &str) -> String {
    if c == 'i' && matches!(language, "tr" | "az") { "İ".into() } else { c.to_uppercase().collect() }
}

/// A label opens with a capital after the end of a sentence only.
fn cased(label: &str, before: &str, language: &str) -> String {
    let Some(first) = label.chars().next().filter(|c| c.is_alphabetic()) else { return label.into() };
    let ends = before.trim_end().ends_with(['.', '!', '?', '。', '．', '！', '？']);
    let first_word = if ends { upper(first, language) } else { first.to_lowercase().collect() };
    first_word + &label[first.len_utf8()..]
}

/// "See", "see also", the heads of the symbols and of the numbers, and
/// what follows the entries of a "see also", in a language.
fn row(tag: &str) -> [&'static str; 5] {
    let key = crate::project::label_key(tag);
    let find = |key: &str| {
        include_str!("../../../data/index-words.tsv")
            .lines()
            .filter_map(|line| line.split_once('\t'))
            .find(|(k, _)| *k == key)
            .map(|(_, words)| words)
    };
    let mut cells = find(&key).or_else(|| find("en")).unwrap_or_default().split('\t');
    std::array::from_fn(|_| cells.next().unwrap_or(""))
}

/// The labels of a cross-reference that opens a sentence.
pub(in crate::layout) fn labels(tag: &str) -> [String; 2] {
    let tag = normalized(tag);
    let [see, also, ..] = row(&tag);
    [see, also].map(|word| cased(word, ". ", parts(&tag).language))
}

impl Words {
    pub fn new(cfg: &Value, tag: &str) -> Self {
        let tag = normalized(tag);
        let p = parts(&tag);
        let arabic = matches!(p.script, "arab" | "aran");
        let [see, also, symbols, numbers, after] = row(&tag);
        let text = |v: &Value, default: &str| v.as_str().unwrap_or(default).to_owned();
        let before = text(
            &cfg["see"]["separator"],
            match p.language {
                "fr" | "it" | "el" | "ru" | "uk" | "be" | "bg" | "sr" | "mk" | "de" | "ko" => ", ",
                "pt" | "ca" => " ",
                "zh" => "。",
                "ja" => "\u{3000}",
                _ => ". ",
            },
        );
        let (gap, join) = match p.language {
            "zh" => ("", "；"),
            "ja" => ("", "、"),
            "ko" => ("", ", "),
            "ar" => (" ", "؛ "),
            _ => (" ", "; "),
        };
        let comma = if arabic { "، " } else { ", " };
        let label = |v: &Value, own: &str| v.as_str().map_or_else(|| cased(own, &before, p.language), str::to_owned);
        Self {
            see: label(&cfg["see"]["label"], see),
            also: label(&cfg["see"]["alsoLabel"], also),
            after: if cfg["see"]["alsoLabel"].is_string() { "" } else { after },
            symbols: text(&cfg["groups"]["symbolsLabel"], symbols),
            numbers: text(&cfg["groups"]["numbersLabel"], numbers),
            gap,
            join,
            italic: cfg["see"]["italic"].as_bool().unwrap_or(!arabic && !matches!(p.language, "ja" | "ko")),
            separator: text(&cfg["separator"], comma),
            between: text(&cfg["locatorSeparator"], comma),
            range: text(&cfg["rangeSeparator"], "–"),
            before,
        }
    }
}
