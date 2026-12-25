//! One English line for each finding, for logs, terminals and simple panels.
//!
//! The functions read a finding as JSON. A field that is missing or of
//! another type prints as `undefined` and never stops the report.
mod article;
mod code;
mod composed;
mod composed_extra;
mod conditions;
mod diagram;
mod gfm;
mod glossary;
mod lines;
mod marks;
mod math;
mod pages;
mod places;
mod settings;

pub(super) use composed::reflow;
use serde_json::Value;

/// Describe a finding in one line, with the document, page and offset it
/// carries. A kind without a wording prints its name.
#[must_use]
pub fn describe(finding: &Value) -> String {
    let w = finding;
    let text = match w["kind"].as_str().unwrap_or_default() {
        "gfmConverted" | "gfmImageUnresolved" | "gfmInlineImage" => gfm::text(w),
        "decorationOverlap" => Some(composed::overlap(w)),
        "codeOverflow" => code::overflow(w),
        "codeCallout" => code::callout(w),
        "diagram" => diagram::text(w),
        "math" => math::text(w),
        "condition" => conditions::text(w),
        "glossary" | "glossaryMarginUnplaced" | "glossaryUnmarkedUse" => glossary::text(w),
        "articleMetadata" => article::text(w),
        _ => composed_extra::text(w)
            .or_else(|| marks::text(w))
            .or_else(|| pages::text(w))
            .or_else(|| lines::text(w))
            .or_else(|| places::text(w))
            .or_else(|| settings::text(w)),
    };
    text.unwrap_or_else(|| format!(r#"Warning "{}""#, s(w, "kind"))) + &place(w)
}

/// Where a finding sits: ` (page 3, offset 120)`, or nothing.
fn place(w: &Value) -> String {
    let mut parts = Vec::new();
    if has(w, "documentIndex") {
        parts.push(format!("document {}", next(w, "documentIndex")));
    }
    if has(w, "pageIndex") {
        parts.push(format!("page {}", next(w, "pageIndex")));
    }
    if has(w, "sourceStart") {
        parts.push(format!("offset {}", s(w, "sourceStart")));
    }
    if parts.is_empty() { String::new() } else { format!(" ({})", parts.join(", ")) }
}

/// A value as JavaScript prints it in a template: text as written, numbers
/// without a needless fraction, lists joined by commas.
pub(super) fn say(v: &Value) -> String {
    match v {
        Value::Null => "undefined".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => js(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(t) => t.clone(),
        Value::Array(list) => join(list, ",", |v| if v.is_null() { String::new() } else { say(v) }),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// A field as [`say`] prints it.
pub(super) fn s(w: &Value, key: &str) -> String {
    say(&w[key])
}

/// Whether a field is neither absent nor null.
pub(super) fn has(w: &Value, key: &str) -> bool {
    !w[key].is_null()
}

/// Whether JavaScript takes a field as true: not absent, false, zero or empty.
pub(super) fn truthy(w: &Value, key: &str) -> bool {
    match &w[key] {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.),
        Value::String(t) => !t.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

/// A numeric field, or NaN.
pub(super) fn num(w: &Value, key: &str) -> f64 {
    w[key].as_f64().unwrap_or(f64::NAN)
}

/// A number as JavaScript prints it.
pub(super) fn js(n: f64) -> String {
    let size = n.abs();
    if n.is_nan() {
        "NaN".into()
    } else if n.is_infinite() {
        if n > 0. { "Infinity".into() } else { "-Infinity".into() }
    } else if n == 0. {
        "0".into()
    } else if size >= 1e21 {
        format!("{n:e}").replace('e', "e+")
    } else if size < 1e-6 {
        format!("{n:e}")
    } else {
        n.to_string()
    }
}

/// The nearest whole number, halves upwards.
pub(super) fn round(n: f64) -> f64 {
    let floor = n.floor();
    if n - floor >= 0.5 { floor + 1. } else { floor }
}

/// The position after an index, as readers count.
fn next(w: &Value, key: &str) -> String {
    js(num(w, key) + 1.)
}

/// A numeric field at the nearest whole number.
fn whole(w: &Value, key: &str) -> String {
    js(round(num(w, key)))
}

/// A share of one as a whole percentage.
fn percent(w: &Value, key: &str) -> String {
    js(round(num(w, key) * 100.))
}

/// Whether a field is this text.
fn is(w: &Value, key: &str, text: &str) -> bool {
    w[key].as_str() == Some(text)
}

/// A field between two pieces of text, or nothing when it is absent or empty.
fn around(w: &Value, key: &str, before: &str, after: &str) -> String {
    if truthy(w, key) { format!("{before}{}{after}", s(w, key)) } else { String::new() }
}

/// The locale of the edition a finding is about: ` (es)`.
fn edition(w: &Value) -> String {
    around(w, "locale", " (", ")")
}

/// The closest known name: ` (did you mean "…"?)`.
fn hint(w: &Value) -> String {
    around(w, "suggestion", r#" (did you mean ""#, r#""?)"#)
}

/// The resource that uses a file: ` (resource "fig")`.
fn owner(w: &Value) -> String {
    if has(w, "resourceId") { format!(" (resource {})", quoted(&w["resourceId"])) } else { String::new() }
}

/// A field that is a list, or an empty list.
fn list<'a>(w: &'a Value, key: &str) -> &'a [Value] {
    w[key].as_array().map_or(&[], Vec::as_slice)
}

/// Print every item and join them.
fn join(list: &[Value], between: &str, print: impl Fn(&Value) -> String) -> String {
    list.iter().map(print).collect::<Vec<_>>().join(between)
}

/// A value between straight quotes.
fn quoted(v: &Value) -> String {
    format!(r#""{}""#, say(v))
}

/// Text without the white space JavaScript trims.
fn trim(text: &str) -> &str {
    text.trim_matches(|c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn numbers_print_as_in_javascript() {
        let cases =
            [(3., "3"), (-0., "0"), (0.1, "0.1"), (1e21, "1e+21"), (1.5e-7, "1.5e-7"), (1e20, "100000000000000000000")];
        for (n, text) in cases {
            assert_eq!(js(n), text);
        }
        assert_eq!([round(2.5), round(-2.5), round(0.499_999_999_999_999_94)], [3., -2., 0.]);
    }

    #[test]
    fn a_finding_names_its_place() {
        let w =
            json!({"kind": "unknownDirective", "name": "box", "documentIndex": 0, "pageIndex": 2, "sourceStart": 120});
        assert_eq!(
            describe(&w),
            "Unknown directive \":::box\" — the line is set as text (document 1, page 3, offset 120)"
        );
    }

    #[test]
    fn unknown_kinds_and_missing_fields_still_print() {
        assert_eq!(describe(&json!({"kind": "later", "pageIndex": 0})), r#"Warning "later" (page 1)"#);
        assert_eq!(describe(&json!({})), r#"Warning "undefined""#);
        assert_eq!(
            describe(&json!({"kind": "missingImage", "resourceId": 4})),
            r#"No image for file "undefined" (resource "4") — painted as a placeholder"#
        );
    }
}
