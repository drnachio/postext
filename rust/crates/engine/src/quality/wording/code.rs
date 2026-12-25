//! The words of the findings about code listings: their width and their callouts.

use serde_json::Value;

use super::{has, js, num, round, s, truthy};

/// The message of a `codeOverflow` finding: lines wider than the listing's box.
#[allow(clippy::unnecessary_wraps)]
pub(super) fn overflow(w: &Value) -> Option<String> {
    let one = w["lines"].as_f64() == Some(1.0);
    let lines = if one { "A line".to_owned() } else { format!("{} lines", s(w, "lines")) };
    let lang = if truthy(w, "lang") { format!(" {}", s(w, "lang")) } else { String::new() };
    let are = if one { "is" } else { "are" };
    let what = format!("{lines} of a{lang} code listing {are} wider than its box");
    Some(match w["mode"].as_str() {
        Some("wrap") => format!("{what} — turned over"),
        Some("clip") => format!("{what} — cut at the box's edge"),
        _ => {
            let scale = if has(w, "scale") { num(w, "scale") } else { 1.0 };
            format!(
                "{what} — the listing is set at {} % of its size, and what still does not fit is turned over",
                js(round(scale * 100.0))
            )
        }
    })
}

/// The message of a `codeCallout` finding: markers that do not match the list after the listing.
#[allow(clippy::unnecessary_wraps)]
pub(super) fn callout(w: &Value) -> Option<String> {
    let n = s(w, if w.get("number").is_some() { "number" } else { "line" });
    let what = match w["problem"].as_str() {
        Some("missingItem") => format!("marker {n} has no item in the ordered list after the listing"),
        Some("orphanItem") => format!("item {n} of the list after the listing explains no marker"),
        Some("noList") => "the listing has callout markers but no ordered list right after it".to_owned(),
        Some("outOfOrder") => format!("marker {n} comes after a higher number"),
        Some("mixedNumbering") => "the listing mixes <.> with numbered markers — they are numbered in order".to_owned(),
        Some("lineOutOfRange") => {
            format!("callouts=\"…\" names line {n}, past the listing's end — that marker is skipped")
        }
        _ => "undefined".to_owned(),
    };
    let listing =
        if truthy(w, "lang") { format!("A {} code listing", s(w, "lang")) } else { "A code listing".to_owned() };
    Some(format!("{listing}: {what}"))
}
