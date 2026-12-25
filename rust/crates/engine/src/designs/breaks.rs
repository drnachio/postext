//! Blank pages take their look from the parts of a design and their place
//! from the page breaks, so an element that is only drawn on blank pages
//! brings the breaks of its book.
use super::parts::{Slot, put};
use serde_json::{Map, Value, json};

fn blank(node: &Value) -> bool {
    match node {
        Value::Array(list) => list.iter().any(blank),
        Value::Object(object) => (node["pages"] == "blank" && node["kind"].is_string()) || object.values().any(blank),
        _ => false,
    }
}

/// Whether any of the slots draws an element on blank pages only.
pub(super) fn paint_blank<'a>(config: &Value, mut slots: impl Iterator<Item = &'a Slot>) -> bool {
    slots.any(|slot| slot.read(config).is_some_and(|value| blank(&value)))
}

fn list<'a>(value: &'a Value, key: &str) -> &'a [Value] {
    value.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Give each heading level, each heading style that both have and the part
/// pages the breaks of another configuration.
pub(super) fn take(config: &mut Map<String, Value>, from: &Value) {
    let null = Value::Null;
    let mut levels = list(config.get("headings").unwrap_or(&null), "levels").to_vec();
    let mut changed = false;
    for n in 1..=6 {
        let of =
            |list: &[Value]| list.iter().rev().find(|l| l["level"] == n && l.get("breakBefore").is_some()).cloned();
        let want = of(list(&from["headings"], "levels")).map(|l| l["breakBefore"].clone());
        if want == of(&levels).map(|l| l["breakBefore"].clone()) {
            continue;
        }
        changed = true;
        match levels.iter_mut().find(|l| l["level"] == n) {
            Some(Value::Object(level)) => put(level, "breakBefore", want),
            _ => levels.push(json!({"level": n, "breakBefore": want})),
        }
    }
    if changed {
        levels.retain(|level| level.as_object().is_some_and(|level| level.keys().any(|key| key != "level")));
        nested(config, "headings", &[("levels", (!levels.is_empty()).then_some(Value::Array(levels)))]);
    }
    if let Some(Value::Array(styles)) = config.get_mut("headingStyles") {
        for style in styles {
            let other =
                list(from, "headingStyles").iter().rev().find(|s| s["id"].is_string() && s["id"] == style["id"]);
            if let (Some(other), Some(style)) = (other, style.as_object_mut()) {
                put(style, "breakBefore", other.get("breakBefore").cloned());
            }
        }
    }
    let parts = ["breakBefore", "breakAfter"].map(|key| (key, from["parts"].get(key).cloned()));
    if parts.iter().any(|(key, want)| config.get("parts").and_then(|own| own.get(key)) != want.as_ref()) {
        nested(config, "parts", &parts);
    }
}

fn nested(config: &mut Map<String, Value>, key: &str, fields: &[(&str, Option<Value>)]) {
    let mut object = config.get(key).and_then(Value::as_object).cloned().unwrap_or_default();
    for (field, value) in fields {
        put(&mut object, field, value.clone());
    }
    put(config, key, (!object.is_empty()).then_some(Value::Object(object)));
}
