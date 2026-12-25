//! The design of a book, kept apart from its text, to set another book with.
//!
//! A design holds the chosen parts of a configuration, never what belongs
//! to the book (its language, numbering, resource types or conditions). The
//! font families it sets text in and the chapter styles travel with it.
//! Applying one replaces the parts: a setting that the design leaves out
//! returns to its default. Lists of named entries merge instead, so the
//! names that the text of the book uses keep working.
//!
//! ```
//! use postext_engine::designs::{Design, DesignPart};
//! use serde_json::json;
//!
//! let model = json!({"locale": "es", "bodyText": {"fontFamily": "Lora", "stacks": "avoid"}, "toc": {"title": "X"}});
//! let design = Design::extract(&model, &[DesignPart::Text]);
//! assert_eq!(design.config, json!({"bodyText": {"fontFamily": "Lora"}}));
//!
//! let book = json!({"locale": "en", "bodyText": {"fontSize": {"value": 9, "unit": "pt"}, "stacks": "warn"}});
//! let set = design.apply(&book, None);
//! assert_eq!(set, json!({"locale": "en", "bodyText": {"fontFamily": "Lora", "stacks": "warn"}}));
//! ```
mod breaks;
mod bundle;
mod parts;
mod presets;

pub use bundle::DesignFile;
pub use parts::DesignPart;
pub use presets::{Convention, Starter};

use parts::{Slot, put, slots};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// Settings of the book and never of its design.
const OWN: &str = "locale direction numerals resourceTypes numbering debug checks composedViewerLeaf production \
    markdown conditions variables glossary";

/// Parts of a configuration to set a book with.
#[derive(Clone, Debug, PartialEq)]
pub struct Design {
    /// The parts it holds, in the order of the panel.
    pub parts: Vec<DesignPart>,
    /// Their settings.
    pub config: Value,
}

fn ordered(parts: &[DesignPart]) -> Vec<DesignPart> {
    DesignPart::ALL.iter().copied().filter(|part| parts.contains(part)).collect()
}

fn of(parts: &[DesignPart]) -> impl Iterator<Item = &'static Slot> + Clone {
    slots().iter().filter(|slot| parts.contains(&slot.part))
}

fn list<'a>(config: &'a Value, key: &str) -> &'a [Value] {
    config.get(key).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

/// Whether a value is a list of entries with an identifier.
fn named(value: &Value) -> bool {
    value.as_array().is_some_and(|list| !list.is_empty() && list.iter().all(|entry| entry["id"].is_string()))
}

/// Put the entries in place of those with the same key, or at the end.
fn merge(base: Option<Value>, entries: &[Value], key: &str) -> Value {
    let mut out = match base {
        Some(Value::Array(list)) => list,
        _ => Vec::new(),
    };
    for entry in entries {
        match out.iter_mut().find(|own| own[key] == entry[key]) {
            Some(own) => *own = entry.clone(),
            None => out.push(entry.clone()),
        }
    }
    Value::Array(out)
}

/// The slots of a configuration and nothing else.
fn cut(config: &Value, parts: &[DesignPart]) -> Map<String, Value> {
    let mut out = Map::new();
    for slot in of(parts) {
        if let Some(value) = slot.read(config) {
            slot.write(&mut out, Some(value));
        }
    }
    out
}

/// Every string of a value, and the palette entries that its colours name.
fn visit<'a>(node: &'a Value, texts: &mut BTreeSet<&'a str>, colors: &mut BTreeSet<&'a str>) {
    match node {
        Value::String(text) => {
            texts.extend(text.split(',').map(|name| {
                let name = name.trim();
                let name = name.strip_prefix(['"', '\'']).unwrap_or(name);
                name.strip_suffix(['"', '\'']).unwrap_or(name)
            }));
        }
        Value::Array(list) => list.iter().for_each(|node| visit(node, texts, colors)),
        Value::Object(object) => {
            if let (Some(id), true) = (node["paletteId"].as_str(), node["hex"].is_string()) {
                colors.insert(id);
            }
            object.values().for_each(|node| visit(node, texts, colors));
        }
        _ => (),
    }
}

fn used(families: &[Value], names: &BTreeSet<&str>) -> Vec<Value> {
    families.iter().filter(|family| family["name"].as_str().is_some_and(|name| names.contains(name))).cloned().collect()
}

impl Design {
    /// Take the design of a configuration, or only some of its parts.
    pub fn extract(config: &Value, parts: &[DesignPart]) -> Self {
        let parts = ordered(parts);
        let mut out = cut(config, &parts);
        let mut styles = Vec::new();
        for style in list(config, "chapterStyles") {
            let own = cut(&style["config"], &parts);
            if !own.is_empty() {
                let mut style = style.clone();
                style["config"] = Value::Object(own);
                styles.push(style);
            }
        }
        if !styles.is_empty() {
            out.insert("chapterStyles".into(), Value::Array(styles));
        }
        let mut config_out = Value::Object(out);
        let (mut names, mut colors) = Default::default();
        visit(&config_out, &mut names, &mut colors);
        let families = used(list(config, "customFonts"), &names);
        if !families.is_empty() {
            config_out["customFonts"] = Value::Array(families);
        }
        Self { parts, config: config_out }
    }

    /// Set a book with the design, or with some of the parts it holds.
    ///
    /// Fonts are added and none is removed. A colour that the applied parts
    /// name joins the palette of the book even when the palette stays. The
    /// page breaks go with the elements drawn on blank pages.
    pub fn apply(&self, book: &Value, parts: Option<&[DesignPart]>) -> Value {
        let mut chosen = self.parts.clone();
        chosen.retain(|part| parts.is_none_or(|parts| parts.contains(part)));
        let mut next = book.as_object().cloned().unwrap_or_default();
        for slot in of(&chosen) {
            let value = slot.read(&self.config);
            let own = slot.read(book);
            match value {
                Some(value) if named(&value) => {
                    let merged = merge(own, value.as_array().unwrap_or(&Vec::new()), "id");
                    slot.write(&mut next, Some(merged));
                }
                None if own.as_ref().is_some_and(named) => (),
                value => slot.write(&mut next, value),
            }
        }
        if breaks::paint_blank(book, slots().iter().filter(|slot| !chosen.contains(&slot.part))) {
            breaks::take(&mut next, book);
        } else if breaks::paint_blank(&self.config, of(&chosen)) {
            breaks::take(&mut next, &self.config);
        }
        // What the applied parts name, chapter styles included.
        let mut applied = vec![Value::Object(cut(&self.config, &chosen))];
        self.styles(&mut next, &chosen, &mut applied);
        let (mut names, mut colors) = Default::default();
        applied.iter().for_each(|part| visit(part, &mut names, &mut colors));
        let fonts = used(list(&self.config, "customFonts"), &names);
        if !fonts.is_empty() {
            let merged = merge(next.remove("customFonts"), &fonts, "name");
            next.insert("customFonts".into(), merged);
        }
        if !chosen.contains(&DesignPart::Colors) {
            let palette = list(&self.config, "colorPalette").iter();
            let have = next.get("colorPalette").and_then(Value::as_array).cloned().unwrap_or_default();
            let missing: Vec<_> = palette
                .filter(|entry| entry["id"].as_str().is_some_and(|id| colors.contains(id)))
                .filter(|entry| have.iter().all(|own| own["id"] != entry["id"]))
                .cloned()
                .collect();
            if !missing.is_empty() {
                next.insert("colorPalette".into(), Value::Array([have, missing].concat()));
            }
        }
        Value::Object(next)
    }

    /// The chapter styles: one that the book has takes the settings of the
    /// applied parts and keeps the others.
    fn styles(&self, next: &mut Map<String, Value>, chosen: &[DesignPart], applied: &mut Vec<Value>) {
        let mut merged = next.get("chapterStyles").and_then(Value::as_array).cloned().unwrap_or_default();
        for style in list(&self.config, "chapterStyles") {
            let own = cut(&style["config"], chosen);
            if own.is_empty() {
                continue;
            }
            let own = Value::Object(own);
            if let Some(book) = merged.iter_mut().find(|book| book["id"] == style["id"]) {
                let mut config = book["config"].as_object().cloned().unwrap_or_default();
                of(chosen).for_each(|slot| slot.write(&mut config, slot.read(&own)));
                book["config"] = Value::Object(config);
            } else {
                let mut style = style.clone();
                style["config"] = own.clone();
                merged.push(style);
            }
            applied.push(own);
        }
        if !merged.is_empty() {
            next.insert("chapterStyles".into(), Value::Array(merged));
        }
    }

    /// Take a design back: what it changed returns to the value before it,
    /// as long as the book still has what the design set. Other edits stay.
    pub fn revert(current: &Value, before: &Value, applied: &Value) -> Value {
        let mut next = current.as_object().cloned().unwrap_or_default();
        for slot in slots() {
            let (was, set) = (slot.read(before), slot.read(applied));
            if was != set && slot.read(current) == set {
                slot.write(&mut next, was);
            }
        }
        for key in ["customFonts", "chapterStyles"] {
            let (was, set) = (before.get(key), applied.get(key));
            if was != set && current.get(key) == set {
                put(&mut next, key, was.cloned());
            }
        }
        Value::Object(next)
    }

    /// The font files and the colour profiles that its settings name.
    pub fn files(&self) -> impl Iterator<Item = &str> {
        let fonts = list(&self.config, "customFonts").iter().flat_map(|family| list(family, "variants"));
        let print = &self.config["print"];
        let profiles = [&print["customProfile"], &print["imageColor"]["assignedRgbProfile"]];
        fonts.chain(profiles).filter_map(|holder| holder["fileId"].as_str()).filter(|id| !id.is_empty())
    }
}

/// A configuration without the settings that belong to the book.
fn without_own(config: &Value) -> Value {
    let mut out = config.clone();
    if let Some(object) = out.as_object_mut() {
        OWN.split_whitespace().for_each(|key| put(object, key, None));
    }
    out
}

#[cfg(test)]
mod tests;
