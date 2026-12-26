//! Derived callout declarations have their own overlay rules. Edition
//! selection has already consumed keyed arrays and removal directives.
use crate::{
    Error, Limits, Result,
    composed::{Issue, warning_value},
    project::atomic_setting,
};
use serde_json::{Value, json};
use std::{borrow::Cow, collections::BTreeMap};

fn issue(k: usize, code: &'static str, text: String) -> Issue {
    Issue::new(code, format!("calloutStyles[{k}].extends"), text, "")
}

fn parents(styles: &[Value], findings: &mut Vec<(usize, Issue)>) -> Vec<Option<usize>> {
    let mut ids = BTreeMap::new();
    for (i, style) in styles.iter().enumerate() {
        if let Some(name) = style["id"].as_str() {
            ids.entry(name).or_insert(i);
        }
    }
    let names = || styles.iter().filter_map(|s| s["id"].as_str());
    styles
        .iter()
        .enumerate()
        .map(|(i, s)| {
            let v = s.get("extends")?;
            let text = v.as_str().map(Cow::Borrowed).unwrap_or_else(|| Cow::Owned(warning_value(v)));
            let parent = ids.get(text.as_ref()).copied();
            if parent.is_none() {
                let known = names().filter(|name| Some(*name) != s["id"].as_str());
                let missing = issue(i, "calloutStyleExtendsUnknown", text.into_owned());
                findings.push((i, missing.suggest(known)));
            }
            parent.filter(|_| v.as_str().is_some_and(|s| !s.is_empty()))
        })
        .collect()
}

// Bound expansion from a large parent repeated in thousands of children.
// Account for copied values and owned keys before allocating a subtree.
// Fixed weights keep the admission decision identical on 32-bit WASM
// and 64-bit hosts, including when serde_json has ordered maps.
const VALUE_UNITS: usize = 72;
const KEY_UNITS: usize = 24;
struct Budget(usize);
impl Budget {
    fn spend(&mut self, n: usize) -> Result<()> {
        self.0 = self.0.checked_sub(n).ok_or(Error::Limit("inherited callout styles"))?;
        Ok(())
    }
    fn value(&mut self, v: &Value) -> Result<()> {
        self.spend(VALUE_UNITS)?;
        match v {
            Value::String(s) => self.spend(s.len())?,
            Value::Array(values) => {
                for e in values {
                    self.value(e)?;
                }
            }
            Value::Object(fields) => {
                for (key, value) in fields {
                    self.field(key, value)?;
                }
            }
            _ => {}
        }
        Ok(())
    }
    fn field(&mut self, key: &str, v: &Value) -> Result<()> {
        self.spend(KEY_UNITS + key.len())?;
        self.value(v)
    }
}

fn inherit(child: &mut Value, parent: &Value, root: bool, budget: &mut Budget) -> Result<()> {
    if !root && (atomic_setting(child) || atomic_setting(parent)) {
        return Ok(());
    }
    if let (Some(own), Some(fields)) = (child.as_object_mut(), parent.as_object()) {
        for (key, value) in fields {
            if root && matches!(key.as_str(), "id" | "name" | "extends") {
                continue;
            }
            if let Some(present) = own.get_mut(key) {
                inherit(present, value, false, budget)?;
            } else {
                budget.field(key, value)?;
                own.insert(key.clone(), value.clone());
            }
        }
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Unseen,
    Visiting,
    Resolved,
    Cyclic,
}

fn cycle(styles: &[Value], chain: &[usize]) -> (usize, Issue) {
    // Report once, starting at the earliest declaration in the loop.
    // The path leading into the loop is excluded from the warning.
    let (first, &k) = chain.iter().enumerate().min_by_key(|&(_, &index)| index).unwrap();
    let names = chain[first..]
        .iter()
        .chain(&chain[..=first])
        .map(|&i| styles[i]["id"].as_str().unwrap_or_default())
        .collect::<Vec<_>>();
    (k, issue(k, "calloutStyleExtendsCycle", names.join(" → ")))
}

pub(super) fn resolve(list: &mut Value) -> Result<Vec<Issue>> {
    let Some(styles) = list.as_array_mut() else { return Ok(Vec::new()) };
    if !styles.iter().any(|s| s.get("extends").is_some()) {
        return Ok(Vec::new());
    }
    let mut issues = Vec::new();
    let parent = parents(styles, &mut issues);
    let mut states = vec![State::Unseen; styles.len()];
    let mut chain = Vec::new();
    let mut budget = Budget(Limits::default().file_bytes);
    for start in 0..styles.len() {
        if states[start] != State::Unseen {
            continue;
        }
        let mut current = Some(start);
        let status = loop {
            let Some(k) = current else {
                break State::Resolved;
            };
            match states[k] {
                State::Unseen => {
                    states[k] = State::Visiting;
                    chain.push(k);
                    current = parent[k];
                }
                State::Visiting => {
                    let begin = chain.iter().position(|&i| i == k).unwrap();
                    let ring = &chain[begin..];
                    issues.push(cycle(styles, ring));
                    break State::Cyclic;
                }
                known => break known,
            }
        };
        // A path reaching a cycle keeps only its own declarations.
        // On an acyclic path every parent is ready before its child.
        for k in chain.drain(..).rev() {
            states[k] = status;
            if let Some(own) = styles[k].as_object_mut() {
                own.shift_remove("extends");
            }
            if status == State::Resolved
                && let Some(base) = parent[k]
            {
                let mut child = styles[k].take();
                inherit(&mut child, &styles[base], true, &mut budget)?;
                styles[k] = child;
            }
        }
    }
    issues.sort_unstable_by_key(|(k, _)| *k);
    Ok(issues.into_iter().map(|(_, i)| i).collect())
}

/// Write the colours that a style leaves out. Those of the text follow the
/// text around it, so they stay out.
pub(super) fn complete(list: &mut Value, factory: &Value) {
    let white = json!({"hex":"#ffffff"});
    // A setting that is missing stays so. A null one would undo the default.
    let fill = |target: Option<&mut Value>, key: &str, color: &Value| {
        if let Some(fields) = target.and_then(Value::as_object_mut)
            && fields.get(key).is_none_or(Value::is_null)
        {
            fields.insert(key.into(), color.clone());
        }
    };
    for style in list.as_array_mut().into_iter().flatten().filter(|s| s.is_object()) {
        if style["titleStyle"].is_null() {
            style["titleStyle"] = json!({});
        }
        for key in ["titleStyle", "stripe", "icon", "marker"] {
            fill(style.get_mut(key), "color", &factory[key]["color"]);
        }
        let main = &factory["stripe"]["color"];
        fill(style.pointer_mut("/marker/rule"), "color", &factory["marker"]["rule"]["color"]);
        fill(style.pointer_mut("/label/rule"), "color", main);
        fill(style.get_mut("label"), "background", main);
        fill(style.get_mut("label"), "color", &white);
    }
}

impl super::Styles {
    /// Complete a selected declaration against this edition. The book
    /// and the flowing Word writer use different recovery policies for
    /// unknown styles, but share the same inheritance for a known one.
    pub(crate) fn callout_configuration(&self, choice: Option<&Value>) -> (Value, Value) {
        let base = &self.factory;
        let mut resolved = choice.map_or_else(|| base.clone(), |v| crate::merge_config(base, v));
        // The factory example is already resolved for its own edition.
        // Reuse its decoration. Text and lists inherit from this publication.
        if !resolved["titleStyle"].is_object() {
            resolved["titleStyle"] = base["titleStyle"].clone();
        }
        for (field, parent) in [("fontFamily", "headings"), ("fontSize", "bodyText")] {
            if choice.is_none_or(|v| v["titleStyle"][field].is_null()) {
                resolved["titleStyle"][field] = self.settings[parent][field].clone();
            }
        }
        for field in ["icon", "marker"] {
            if resolved[field]["kind"] == "glyph" && choice.is_none_or(|v| v[field]["fontFamily"].is_null()) {
                resolved[field]["fontFamily"] = self.settings["headings"]["fontFamily"].clone();
            }
        }
        resolved["body"] = choice.map_or(Value::Null, |v| v["body"].clone());
        (resolved, choice.map_or(Value::Null, |v| v["lists"].clone()))
    }
}

/// A label is opt-in. Unlike the title it has its own face, background
/// and physical attachment to the top or bottom of a box.
pub(crate) struct CalloutLabel {
    pub paragraph: crate::ParagraphStyle,
    pub top: bool,
    pub at_end: bool,
    pub background: crate::Color,
    pub height: f64,
    pub padding: f64,
    pub inset: f64,
}

impl super::Styles {
    pub(crate) fn callout_label(&self, v: &Value) -> Result<Option<CalloutLabel>> {
        if !v.is_object() {
            return Ok(None);
        }
        let mut paragraph = self.body.overlay(v, &self.page)?;
        let text = &mut paragraph.text;
        if v["fontFamily"].is_null()
            && let Some(family) = self.settings["headings"]["fontFamily"].as_str()
        {
            text.set_family(family);
        }
        if v["fontWeight"].is_null() {
            text.weight = 700;
        }
        text.color = crate::Color::read(&v["color"], crate::Color::WHITE);
        text.italic = false;
        text.tracking = 0.;
        text.word_spacing = 0.;
        let em = text.size;
        let px = |key: &str, fallback| super::dim(&v[key], self.page.dpi, em, fallback).max(0.);
        let position = v["position"].as_str().unwrap_or("top-right");
        let at_end = match position.split_once('-').map(|(_, side)| side) {
            // Left and right are those of the flow, whose pages can be
            // turned over.
            Some("right") => paragraph.rtl == self.page.mirrored_flow,
            Some("left") => paragraph.rtl != self.page.mirrored_flow,
            Some("end") => true,
            _ => false,
        };
        Ok(Some(CalloutLabel {
            paragraph,
            top: position.starts_with("top"),
            at_end,
            background: crate::Color::read(&v["background"], crate::Color::rgb(0x29, 0x5a, 0xa3)),
            height: px("height", 1.4 * em),
            padding: px("paddingX", 0.6 * em),
            inset: px("inset", 0.),
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inheritance_replaces_lengths_colors_and_arrays_as_units() {
        let mut styles = json!([
            {"id":"base","name":"Original","background":{"hex":"#aaaaaa","paletteId":"gray"},
             "padding":{"left":{"value":1,"unit":"em","extra":0},"top":{"value":2,"unit":"mm"}},
             "body":{"tabStops":[{"id":"a","x":18}],"paragraphSpacing":true}},
            {"id":"base","title":"Ignored"},
            {"id":"new","extends":"base","background":{"hex":"#abcdef"},
              "padding":{"left":{"value":0,"unit":"px"}},
              "body":{"tabStops":[],"paragraphSpacing":false}}
        ]);
        assert_eq!(resolve(&mut styles).unwrap(), []);
        assert_eq!(
            styles[2],
            json!({"id":"new","background":{"hex":"#abcdef"},
              "padding":{"left":{"value":0,"unit":"px"},"top":{"value":2,"unit":"mm"}},
              "body":{"tabStops":[],"paragraphSpacing":false}})
        );
    }

    #[test]
    fn reading_a_deep_chain_uses_no_recursion_on_the_parent_graph() {
        let mut list = Value::Array(
            (0..10_000)
                .map(|k| {
                    if k == 9999 {
                        json!({"id":k.to_string(),"title":"River"})
                    } else {
                        json!({"id":k.to_string(),"extends":(k+1).to_string()})
                    }
                })
                .collect(),
        );
        assert!(resolve(&mut list).unwrap().is_empty());
        assert_eq!(list[0], json!({"id":"0","title":"River"}));
    }

    #[test]
    fn a_repeated_parent_cannot_expand_past_the_owned_value_budget() {
        let mut child = json!({"id":"side"});
        let parent = json!({"id":"parent","body":{"tabStops":[{"key":"example"}]}});
        assert!(matches!(inherit(&mut child, &parent, true, &mut Budget(64)), Err(Error::Limit(_))));
        assert_eq!(child, json!({"id":"side"}));
    }
}
