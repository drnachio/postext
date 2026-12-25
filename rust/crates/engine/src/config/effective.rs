//! What a configuration comes to with every default filled in.
//!
//! The table in `data/effective.json` has each section as it is without
//! settings, an entry of each named list, the settings of a design element
//! of each kind, the ones that take their value from another setting of
//! the same book, and what each language changes.
//! `migration/config/effective.py` writes it from 1.x.
use crate::project::{atomic_setting, factory_settings, label_key};
use serde_json::{Map, Value, json};
use std::sync::OnceLock;

fn table() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| serde_json::from_str(include_str!("../../data/effective.json")).expect("embedded settings"))
}

/// Settings of an object that its own levels take before those of the text.
const LEVELS: &str = "fontFamily color fontWeight italic lineHeight textAlign bulletChar indent hangingIndent \
    separatorFontFamily separatorColor separatorFontWeight fontSize numberFormat \
    separator separatorItalic hangNumber gap";

fn get<'a>(node: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(node, |node, key| &node[key])
}

/// Set a field of an object, or of every entry of a list on the way.
fn set(node: &mut Value, path: &str, value: &Value) {
    let (key, rest) = path.split_once('.').map_or((path, None), |(key, rest)| (key, Some(rest)));
    let (key, list) = key.strip_suffix("[]").map_or((key, false), |key| (key, true));
    let node = match (key.parse::<usize>(), &mut *node) {
        (Ok(index), Value::Array(list)) => match list.get_mut(index) {
            Some(node) => node,
            None => return,
        },
        _ if key.is_empty() => node,
        _ => &mut node[key],
    };
    match (list, rest) {
        (true, Some(rest)) => {
            node.as_array_mut().into_iter().flatten().for_each(|entry| set(entry, rest, value));
        }
        (false, Some(rest)) => set(node, rest, value),
        _ => *node = value.clone(),
    }
}

/// Put the settings of the book over the defaults. An entry of a named
/// list starts from the defaults of its list.
fn over(base: &mut Value, own: &Value, entry: &Value) {
    match own {
        Value::Null => (),
        Value::Object(fields) if base.is_object() && !atomic_setting(base) && !atomic_setting(own) => {
            for (key, value) in fields {
                over(&mut base[key], value, &Value::Null);
            }
        }
        Value::Array(own) if base[0]["level"].is_u64() && own.iter().all(|level| level["level"].is_u64()) => {
            let levels = base.as_array_mut().into_iter().flatten();
            for level in levels {
                let own = own.iter().rev().find(|own| own["level"] == level["level"]);
                over(level, own.unwrap_or(&Value::Null), &Value::Null);
            }
        }
        Value::Array(own) if entry.is_object() => {
            let filled = own.iter().map(|own| {
                let mut entry = entry.clone();
                over(&mut entry, own, &Value::Null);
                entry
            });
            *base = filled.collect();
        }
        own => *base = own.clone(),
    }
}

/// Give the linked colours their value in the palette of the book. They
/// keep the link, which says where the value comes from.
fn paint(node: &mut Value, palette: &[Value]) {
    match node {
        Value::Array(list) => list.iter_mut().for_each(|node| paint(node, palette)),
        Value::Object(object) => {
            let id = object.get("paletteId").cloned();
            let entry = id.as_ref().and_then(|id| palette.iter().find(|entry| entry["id"] == *id));
            if let Some(value) = entry.map(|entry| &entry["value"]).filter(|value| value["hex"].is_string()) {
                *node = value.clone();
                node["paletteId"] = id.into();
            } else {
                object.values_mut().for_each(|node| paint(node, palette));
            }
        }
        _ => (),
    }
}

/// Put `node` over the settings of its kind.
fn fill(node: &mut Value, defaults: &Value) {
    let own = std::mem::replace(node, defaults.clone());
    over(node, &own, &Value::Null);
}

/// Complete the elements of the designs. A text is cut at the end of its
/// box in a running head and takes more lines in the other designs.
fn complete(node: &mut Value, name: &str, running: bool) {
    match node {
        Value::Array(list) => {
            for node in list {
                if let Some(defaults) = node["kind"].as_str().and_then(|kind| table()["elements"].get(kind))
                    && name == "elements"
                {
                    let wraps = !running && node["kind"] == "text" && node["overflow"].is_null();
                    fill(node, defaults);
                    if wraps {
                        node["overflow"] = "wrap".into();
                    }
                }
                complete(node, "", running);
            }
        }
        Value::Object(object) => {
            // A slot that is off has nothing to draw.
            if object.contains_key("elements") && object.shift_remove("enabled") == Some(Value::Bool(false)) {
                object["elements"] = Value::Array(vec![]);
            }
            // The reader's own settings only have what differs.
            object.iter_mut().filter(|(key, _)| *key != "htmlViewer").for_each(|(key, node)| {
                complete(node, key, running || key == "header" || key == "footer");
            });
        }
        _ => (),
    }
}

/// Drop the settings that a language leaves out.
fn strip(node: &mut Value) {
    match node {
        Value::Array(list) => list.iter_mut().for_each(strip),
        Value::Object(object) => {
            object.retain(|_, node| !node.is_null());
            object.values_mut().for_each(strip);
        }
        _ => (),
    }
}

fn screen(node: &mut Value) {
    match node {
        Value::Array(list) => list.iter_mut().for_each(screen),
        Value::Object(color) if color.contains_key("hex") => {
            color.insert("model".into(), "hex".into());
        }
        Value::Object(object) => object.values_mut().for_each(screen),
        _ => (),
    }
}

/// The settings that the others of the book decide by a rule.
fn derive(out: &mut Value, config: &Value, locale: &str) {
    let hyphenation = &mut out["bodyText"]["hyphenation"];
    let asked = config["bodyText"]["hyphenation"]["locale"].as_str().unwrap_or(locale).to_owned();
    let asked = if asked.is_empty() { "en-us".to_owned() } else { asked };
    if let Some(object) = hyphenation.as_object_mut() {
        // The patterns of the nearest language, and the tag asked for when
        // it is another one.
        let lower = asked.to_lowercase();
        let used = match lower.as_str() {
            "en-gb" | "grc" => lower.as_str(),
            _ => table()["languages"][label_key(&asked)]["bodyText.hyphenation.locale"].as_str().unwrap_or("en-us"),
        };
        object["locale"] = used.into();
        if used == asked {
            object.shift_remove("tag");
        } else {
            object.insert("tag".into(), asked.into());
        }
    }
    // The drawings are painted for the screen.
    screen(&mut out["diagrams"]);
    let binding = config["page"]["binding"].as_str().filter(|side| matches!(*side, "left" | "right"));
    let vertical = out["layout"]["writingMode"] == "vertical-rl";
    if vertical {
        for (section, field, value) in
            [("headings", "balancing.enabled", json!(false)), ("footnotes", "markerPosition", json!("right"))]
        {
            if get(&config[section], field).is_null() {
                set(&mut out[section], field, &value);
            }
        }
    }
    let right = vertical || out["direction"] == "rtl";
    out["page"]["binding"] = binding.unwrap_or(if right { "right" } else { "left" }).into();
    let caption = out["captionStyle"]["fontSize"].clone();
    if config["captionStyle"]["note"]["fontSize"].is_null()
        && let Some(size) = caption["value"].as_f64()
    {
        out["captionStyle"]["note"]["fontSize"] = json!({"value": size * 0.85, "unit": caption["unit"]});
    }
    if config["bodyText"]["indentFirstInBox"].is_null() && config["bodyText"]["indentAfterHeading"].is_boolean() {
        out["bodyText"]["indentFirstInBox"] = config["bodyText"]["indentAfterHeading"].clone();
    }
    let ragged = out["bodyText"]["textAlign"] != "justify";
    let fonts = [out["headings"]["fontFamily"].clone(), out["bodyText"]["fontSize"].clone()];
    let own = config["calloutStyles"].as_array();
    for (index, style) in out["calloutStyles"].as_array_mut().into_iter().flatten().enumerate() {
        let own = own.map_or(&Value::Null, |own| &own[index]);
        if own["body"]["textAlign"].is_null() {
            style["body"]["textAlign"] = if ragged { "left" } else { "justify" }.into();
        }
        if own["label"].is_object() {
            let mut label = table()["label"].clone();
            label["fontFamily"] = fonts[0].clone();
            label["fontSize"] = fonts[1].clone();
            fill(&mut style["label"], &label);
        }
    }
    for key in
        table()["entries"].as_object().into_iter().flatten().map(|(key, _)| key).filter(|key| *key != "pageTemplates")
    {
        for entry in out[key].as_array_mut().into_iter().flatten() {
            if entry["name"].is_null() {
                entry["name"] = entry["id"].clone();
            }
        }
    }
}

/// The settings of a book in the shape of its configuration, with the
/// value in effect of each one that it leaves out. `locale` is the language
/// of a configuration that has none.
///
/// ```
/// use serde_json::json;
/// let config = json!({"bodyText": {"fontFamily": "Lora"}});
/// let full = postext_engine::config::effective(&config, "es");
/// assert_eq!(full["toc"]["list"]["fontFamily"], "Lora");
/// assert_eq!(full["bodyText"]["textAlign"], "justify");
/// ```
pub fn effective(config: &Value, locale: &str) -> Value {
    let table = table();
    let sections = &table["sections"];
    let locale = config["locale"].as_str().filter(|own| !own.is_empty()).unwrap_or(locale);
    let words = &table["languages"][label_key(locale)];
    let mut out = Value::Object(Map::new());
    let keys = sections.as_object().into_iter().flatten().map(|(key, _)| key.as_str());
    // The others follow these two.
    let first = ["bodyText", "headings"];
    for key in first.into_iter().chain(keys.filter(|key| !first.contains(key))) {
        let mut section = Value::Object(Map::from_iter([(key.to_owned(), sections[key].clone())]));
        let mut entry = Value::Object(Map::from_iter([(key.to_owned(), table["entries"][key].clone())]));
        for (path, from) in table["follows"].as_object().into_iter().flatten() {
            let Some(rest) = path.strip_prefix(key).filter(|rest| rest.starts_with(['.', '['])) else { continue };
            let from = from.as_str().unwrap_or_default();
            // The headings are only read here once they are complete.
            let value =
                if key == "headings" { get(&config["headings"], &from["headings.".len()..]) } else { get(&out, from) };
            if value.is_null() {
                continue;
            }
            set(&mut section, path, value);
            if let Some(field) = rest.strip_prefix("[].").filter(|_| entry[key].is_object()) {
                set(&mut entry[key], field, value);
            }
        }
        for (path, value) in words.as_object().into_iter().flatten() {
            let Some(rest) = path.strip_prefix(key).filter(|rest| rest.is_empty() || rest.starts_with(['.', '[']))
            else {
                continue;
            };
            set(&mut section, path, value);
            if let Some(field) = rest.strip_prefix("[].").filter(|_| entry[key].is_object()) {
                set(&mut entry[key], field, value);
            }
        }
        if key == "resourceTypes" {
            section[key] = factory_settings(locale)[key].take();
        }
        let (section, own) = (&mut section[key], &config[key]);
        if let Some(levels) = section.get_mut("levels") {
            for field in LEVELS
                .split_whitespace()
                .filter(|field| !own[*field].is_null() && (key != "headings" || *field != "fontSize"))
            {
                levels.as_array_mut().into_iter().flatten().for_each(|level| level[field] = own[field].clone());
            }
        }
        over(section, own, &entry[key]);
        out[key] = section.take();
    }
    if let Some(own) = config.as_object() {
        for (key, value) in own.iter().filter(|(key, _)| sections.get(key).is_none()) {
            out[key] = value.clone();
        }
    }
    let palette = out["colorPalette"].as_array().cloned().unwrap_or_default();
    if config["colorPalette"].is_array() {
        paint(&mut out, &palette);
    }
    derive(&mut out, config, locale);
    complete(&mut out, "", false);
    strip(&mut out);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_configuration_without_settings_is_the_table() {
        let mut out = effective(&json!({}), "");
        let mut table = table()["sections"].clone();
        strip(&mut table);
        // An element of a running head also says its pages here.
        for part in [&mut out, &mut table] {
            part["header"].take();
            part["footer"].take();
        }
        assert_eq!(out, table);
    }

    #[test]
    fn a_setting_reaches_the_ones_that_follow_it() {
        let config = json!({
            "locale": "ja", "direction": "ltr",
            "layout": {"writingMode": "vertical-rl"},
            "colorPalette": [{"id": "main-color", "name": "Red", "value": {"hex": "#aa0000", "model": "hex"}}],
            "bodyText": {"textAlign": "left", "fontSize": {"value": 12, "unit": "pt"}},
            "captionStyle": {"fontSize": {"value": 10, "unit": "pt"}},
            "calloutStyles": [{"id": "tip", "label": {}}],
            "header": {"elements": [{"kind": "text", "id": "a"}]},
            "footer": {"enabled": false},
            "orderedLists": {"levels": [{"level": 2, "separator": ")"}]},
        });
        let full = effective(&config, "es");
        assert_eq!(full["page"]["binding"], "right");
        assert_eq!(full["footnotes"]["markerPosition"], "right");
        assert_eq!(full["captionStyle"]["note"]["fontSize"]["value"], 8.5);
        let tip = &full["calloutStyles"][0];
        assert_eq!((&tip["name"], &tip["body"]["textAlign"]), (&json!("tip"), &json!("left")));
        assert_eq!(tip["label"]["fontSize"]["value"], 12);
        assert_eq!(tip["stripe"]["color"], json!({"hex": "#aa0000", "model": "hex", "paletteId": "main-color"}));
        assert_eq!(full["header"]["elements"][0]["overflow"], "ellipsis-end");
        assert_eq!(full["footer"], json!({"elements": []}));
        assert_eq!(full["bodyText"]["hyphenation"]["tag"], "ja");
        assert_eq!(full["crossRefs"]["chapter"], "第{n}章");
        let levels = &full["orderedLists"]["levels"];
        assert_ne!(levels[0]["separator"], ")");
        assert_eq!(levels[1]["separator"], ")");
    }
}
