use crate::utf16::Utf16 as _;
use serde_json::Value;
use unicode_normalization::UnicodeNormalization;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

fn whitespace(ch: char) -> bool {
    ch == '\u{feff}' || ch != '\u{85}' && ch.is_whitespace()
}

fn word(ch: char) -> bool {
    matches!(ch.general_category_group(), GeneralCategoryGroup::Letter | GeneralCategoryGroup::Number)
}

fn unspaced(ch: char) -> bool {
    matches!(ch.script(), Script::Han | Script::Hiragana | Script::Katakana | Script::Hangul | Script::Thai)
}

fn identifier(name: &str) -> bool {
    let (main, field) = name.split_once('.').map_or((name, None), |(main, field)| (main, Some(field)));
    main.starts_with(|c: char| c.is_ascii_alphabetic())
        && main.bytes().all(|c| c.is_ascii_alphanumeric())
        && field.is_none_or(|key| {
            !key.is_empty()
                && !key.starts_with('-')
                && key.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-'))
        })
}

fn join<'a>(words: impl Iterator<Item = &'a str>) -> String {
    let mut result = String::new();
    for token in words.filter(|s| !s.is_empty()) {
        if !result.is_empty() {
            result.push(' ');
        }
        result.push_str(token);
    }
    result
}

/// Literal part of a design template, normalized to one line. A placeholder
/// separates adjacent words even if its value is unknown. A doubled brace
/// denotes a literal brace. Malformed fields remain visible in the sample.
pub fn design_text_literal(mut template: &str) -> String {
    let mut text = String::with_capacity(template.len());
    while let Some(index) = template.find(['{', '}']) {
        text.push_str(&template[..index]);
        template = &template[index..];
        if template.starts_with("{{") || template.starts_with("}}") {
            text.push_str(&template[..1]);
            template = &template[2..];
        } else if template.starts_with('}') {
            text.push('}');
            template = &template[1..];
        } else if let Some(end) = template.find('}') {
            if identifier(&template[1..end]) {
                text.push(' ');
            } else {
                text.push_str(&template[..=end]);
            }
            template = &template[end + 1..];
        } else {
            break;
        }
    }
    text.push_str(template);
    if text.contains("\\n") {
        text = text.replace("\\n", " ");
    }
    join(text.split(whitespace))
}

fn comparable(s: &str) -> String {
    let lower = s.nfkc().collect::<String>().to_lowercase();
    join(lower.split(whitespace).map(|w| {
        w.trim_start_matches(|c| !word(c))
            .trim_end_matches(|c| !word(c) && c.general_category_group() != GeneralCategoryGroup::Mark)
    }))
}

struct Phrase {
    value: String,
    embedded: bool,
}

impl Phrase {
    fn remove(&self, rest: &mut String) {
        if !rest.contains(&self.value) {
            return;
        }
        // Match whole space-delimited phrases or substrings in scripts
        // normally written without spaces. Keep 1.x non-overlapping matches.
        let text = if self.embedded {
            rest.replace(&self.value, " ")
        } else {
            format!(" {rest} ").replace(&format!(" {} ", self.value), " ")
        };
        *rest = join(text.split(' '));
    }
}

/// A reusable configuration and metadata policy for reviewing design text.
pub struct ContentRule {
    max_chars: usize,
    max_words: usize,
    allow: Vec<Phrase>,
}

/// A single element's result before grouping by the setting that owns it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DesignTextVerdict {
    /// Visible literal with the placeholders removed.
    pub literal: String,
    /// Normalized text after removing metadata and explicitly allowed phrases.
    pub rest: String,
    /// Unicode letters and numbers in the remaining text.
    pub chars: usize,
    /// Whether this element exceeds either limit.
    pub content: bool,
}

fn number(n: &serde_json::Number) -> String {
    let v = n.as_f64().unwrap_or_default();
    if v == 0.0 {
        "0".into()
    } else if v.abs() >= 1e21 {
        format!("{v:e}").replace('e', "e+")
    } else if v.abs() < 1e-6 {
        format!("{v:e}")
    } else {
        v.to_string()
    }
}

impl ContentRule {
    /// Read the thresholds and allowed phrases once. Metadata may contain
    /// title, subtitle, author and publisher as scalars or arrays.
    pub fn new(settings: &Value, metadata: &Value) -> Self {
        Self::from_fields(settings, super::FIELDS.map(|name| &metadata[name]))
    }

    pub(super) fn from_fields(settings: &Value, fields: [&Value; 4]) -> Self {
        let config = &settings["checks"]["contentInConfig"];
        let limit = |name: &str, fallback| {
            config[name].as_f64().filter(|n| *n >= 0.0 && n.fract() == 0.0).map_or(fallback, |n| n as usize)
        };
        let mut allow: Vec<Phrase> = Vec::new();
        let mut add = |phrase: &str| {
            let value = comparable(phrase);
            if !value.is_empty() && !allow.iter().any(|entry| entry.value == value) {
                allow.push(Phrase { embedded: value.chars().any(unspaced), value });
            }
        };
        for s in config["allow"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            add(s);
        }
        for field in fields {
            for item in field.as_array().map_or_else(|| std::slice::from_ref(field), Vec::as_slice) {
                match item {
                    Value::String(s) => add(s),
                    Value::Number(n) => add(&number(n)),
                    Value::Bool(v) => add(if *v { "true" } else { "false" }),
                    _ => {}
                }
            }
        }
        allow.sort_by_cached_key(|entry| std::cmp::Reverse(entry.value.utf16_len()));
        Self { max_chars: limit("maxChars", 24), max_words: limit("maxWords", 2), allow }
    }

    /// Apply the thresholds even if warning emission is disabled. Tools that
    /// migrate content out of designs can use the same test as composition.
    pub fn evaluate(&self, text: &str) -> DesignTextVerdict {
        let literal = design_text_literal(text);
        if !literal.chars().any(word) {
            return DesignTextVerdict { literal, ..Default::default() };
        }
        let mut rest = comparable(&literal);
        for phrase in &self.allow {
            phrase.remove(&mut rest);
        }
        let mut chars = 0;
        let mut words = 0;
        let mut weight = 0;
        for token in rest.split(' ') {
            let mut letters = 0;
            let mut compact = 0;
            for c in token.chars() {
                letters += usize::from(word(c));
                compact += usize::from(unspaced(c));
            }
            chars += letters;
            weight += letters + 2 * compact;
            words += usize::from(letters > 0 && compact == 0);
        }
        let content = chars > 0 && (words > self.max_words || weight > self.max_chars);
        DesignTextVerdict { literal, rest, chars, content }
    }
}
