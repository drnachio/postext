//! Resolve the publication policy separately from script analysis of a
//! particular word. The shared measurement kernel ranks insertion points.
use super::{Alignment, TextStyle};
use crate::language::tag::{normalized, parts};
use serde_json::Value;

fn automatic(family: &str) -> Option<u32> {
    let name = family.to_lowercase();
    if ["ruqa", "ruqʿa", "ruq'a", "diwani", "dīwānī"].iter().any(|s| name.contains(s)) {
        return None;
    }
    let nastaliq = ["nastaliq", "nastalīq", "nastaʿliq", "nastaʿlīq", "nasta'liq", "nasta'līq"];
    Some(if nastaliq.iter().any(|s| name.contains(s)) { 2 } else { 0 })
}

pub(super) fn resolve(body: &Value, locale: &str, text: &TextStyle, align: Alignment) -> Option<(u32, u32, f64)> {
    if align != Alignment::Justify {
        return None;
    }
    match body["kashida"].as_str() {
        Some("none") => return None,
        Some("auto") => {}
        _ if !matches!(parts(&normalized(locale)).script, "arab" | "aran") => return None,
        _ => {}
    }
    let em = body["kashidaMaxLength"].as_f64().filter(|v| *v >= 0.).unwrap_or(0.6);
    if em == 0. {
        return None;
    }
    let preset = match body["kashidaPatterns"].as_str() {
        Some("naskh") => 0,
        Some("simple") => 1,
        Some("nastaliq") => 2,
        _ => automatic(&text.family)?,
    };
    let count = body["kashidaPerWord"].as_f64().filter(|n| *n >= 1.).unwrap_or(1.) as u32;
    Some((preset, count, em * text.size))
}
