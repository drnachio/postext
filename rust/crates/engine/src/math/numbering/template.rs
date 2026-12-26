//! Shared numbering tokens. Missing heading counters collapse the
//! neighboring separator. Unknown tokens remain literal.
use crate::{Block, Styles, parse_number_format};
use serde_json::Value;

pub(crate) fn heading_style<'a>(block: &Block, settings: &'a Value) -> Option<(usize, &'a Value)> {
    let id = block.attrs.get("style")?;
    settings["headingStyles"].as_array()?.iter().enumerate().find(|(_, x)| x["id"] == id.as_str())
}
fn positive(s: &str) -> Option<u32> {
    let mut n = 0u32;
    for c in s.trim().chars() {
        let d = ['0', '٠', '۰', '０', '०', '০']
            .into_iter()
            .find_map(|zero| (c as u32).checked_sub(zero as u32).filter(|n| *n < 10))?;
        n = n.checked_mul(10)?.checked_add(d)?;
    }
    (n != 0).then_some(n)
}
/// Whether a heading takes a number.
pub(crate) fn counted(b: &Block, settings: &Value) -> bool {
    heading_style(b, settings).is_none_or(|(_, v)| v["numbered"] != false)
}
pub(crate) fn advance_heading(state: &mut [u32; 6], level: u8, b: &Block, settings: &Value) -> bool {
    if !counted(b, settings) {
        return false;
    }
    let i = level.saturating_sub(1).min(5) as usize;
    state[i] = b.attrs.get("startAt").and_then(|v| positive(v)).unwrap_or_else(|| state[i].saturating_add(1));
    state[i + 1..].fill(0);
    true
}
fn number(n: u32, style: &str, styles: &Styles) -> String {
    if n == 0 {
        return String::new();
    }
    if let Some(words) = crate::numerals::Spelled::parse(style) {
        return words.format(n, &styles.locale);
    }
    styles.numerals.format(n.into(), series(style, &styles.locale))
}
/// The series that a style of a template names.
pub(crate) fn series(style: &str, locale: &str) -> &'static str {
    match style {
        "" | "1" | "decimal" => "decimal",
        "01" | "decimal-02" => "decimal-02",
        "Roman" => "upper-roman",
        "roman" => "lower-roman",
        _ => parse_number_format(style, locale).unwrap_or("decimal"),
    }
}
pub(crate) fn render(
    template: &str,
    headings: &[u32; 6],
    counter: Option<u32>,
    format: &str,
    styles: &Styles,
) -> String {
    let mut result = String::new();
    let mut remaining = template;
    let mut literal = String::new();
    let mut empty = false;
    while let Some(c) = remaining.chars().next() {
        remaining = &remaining[c.len_utf8()..];
        if c == '\\' && remaining.starts_with(['{', '}', '\\']) {
            literal.push(remaining.as_bytes()[0] as char);
            remaining = &remaining[1..];
            continue;
        }
        if c != '{' {
            literal.push(c);
            continue;
        }
        let Some(at) = remaining.find(['{', '}']) else {
            literal.push(c);
            literal += remaining;
            break;
        };
        if remaining.as_bytes()[at] != b'}' {
            literal.push(c);
            continue;
        }
        let t = remaining[..at].trim();
        let (key, style) = t.split_once(':').map_or((t, ""), |(k, s)| (k.trim(), s.trim()));
        let value = if let Some(counter) = counter.filter(|_| key == "n") {
            number(counter, if style.is_empty() { format } else { style }, styles)
        } else if let Some(i) = level(key) {
            number(headings[i - 1], style, styles)
        } else {
            literal.push(c);
            continue;
        };
        remaining = &remaining[at + 1..];
        if !empty && !literal.is_empty() {
            if value.is_empty() && (remaining.is_empty() || remaining.starts_with('{')) {
                result += literal.trim_end_matches(|c: char| !c.is_alphanumeric());
            } else {
                result += &literal;
            }
        }
        literal.clear();
        empty = value.is_empty();
        result += &value;
    }
    if !empty {
        result += &literal;
    }
    result
}
pub(super) fn level(k: &str) -> Option<usize> {
    match k.as_bytes() {
        [b'h', d @ b'1'..=b'6'] | [d @ b'1'..=b'6'] => Some((d - b'0') as usize),
        _ => None,
    }
}
