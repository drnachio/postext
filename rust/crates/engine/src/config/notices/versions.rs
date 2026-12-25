//! The versions of a book: its axes, variants and variables.
use super::{Review, fields, string};
use serde_json::Value;
use std::collections::BTreeSet;

const OUTPUTS: &str = "pdf canvas html epub print screen";

fn built_in(axis: &str) -> bool {
    matches!(axis, "output" | "locale")
}

fn declares(axis: &Value, value: &Value) -> bool {
    axis["values"].as_array().is_some_and(|list| list.contains(value))
}

/// The variables that the texts of the settings print: `{var.name}`.
fn uses<'a>(node: &'a Value, out: &mut Vec<&'a str>, seen: &mut BTreeSet<&'a str>) {
    match node {
        Value::Array(list) => list.iter().for_each(|v| uses(v, out, seen)),
        Value::Object(map) => map.iter().for_each(|(key, v)| {
            mark(key, out, seen);
            uses(v, out, seen);
        }),
        Value::String(text) => mark(text, out, seen),
        _ => (),
    }
}

fn mark<'a>(text: &'a str, out: &mut Vec<&'a str>, seen: &mut BTreeSet<&'a str>) {
    for (at, open) in text.match_indices("{var.") {
        let rest = &text[at + open.len()..];
        let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_' || c == '-')).unwrap_or(rest.len());
        // A doubled brace is a brace.
        let alone = !text[..at].ends_with('{') && rest[end..].starts_with('}') && !rest[end..].starts_with("}}");
        if end > 0 && alone && seen.insert(&rest[..end]) {
            out.push(&rest[..end]);
        }
    }
}

impl Review {
    pub(super) fn versions(&mut self, settings: &Value) {
        let conditions = &settings["conditions"];
        let variables = &settings["variables"];
        let axes = &conditions["axes"];
        for (name, axis) in fields(axes) {
            let path = format!("conditions.axes.{name}");
            if axis["values"].as_array().is_none_or(Vec::is_empty) {
                self.bad(format!("{path}.values"), "", "");
            } else if let Some(value) = axis.get("default").filter(|value| !declares(axis, value)) {
                self.bad(format!("{path}.default"), string(value), "");
            }
        }
        for (name, values) in fields(&conditions["variants"]) {
            self.values_of(axes, values, &format!("conditions.variants.{name}"));
        }
        let active = &conditions["active"];
        self.values_of(axes, active, "conditions.active");
        if let Some(output) = conditions.get("output") {
            self.plain(Some(output), "conditions.output", OUTPUTS, "");
        }
        if let Some(name) = active.as_str().filter(|s| !s.trim().is_empty() && conditions["variants"][*s].is_null()) {
            self.bad("conditions.active", name, "");
        }
        let by: Vec<_> = fields(variables)
            .filter(|(_, v)| v.is_object() || v.is_array())
            .map(|(name, v)| (name, v.get("$by")))
            .collect();
        let known = |axis: &&Value| axis.as_str().is_some_and(|name| axes[name].is_object() || built_in(name));
        for (name, axis) in by.iter().filter(|(_, axis)| axis.filter(known).is_none()) {
            self.bad(format!("variables.{name}.$by"), axis.map_or_else(|| "undefined".into(), string), "");
        }
        let scope = crate::markup::Scope::new(settings);
        for (name, axis) in by.into_iter().filter(|(name, _)| scope.variable(name).is_none()) {
            let value = axis.and_then(Value::as_str).and_then(|axis| scope.value(axis)).unwrap_or_default();
            self.bad(format!("variables.{name}"), value, "");
        }
        let (mut names, mut seen) = (Vec::new(), BTreeSet::new());
        for (key, value) in fields(settings).filter(|(key, _)| !matches!(key.as_str(), "variables" | "conditions")) {
            mark(key, &mut names, &mut seen);
            uses(value, &mut names, &mut seen);
        }
        for name in names.into_iter().filter(|name| variables.get(*name).is_none()) {
            self.bad("variables", name, "");
        }
    }

    /// The value that a variant gives to each axis.
    fn values_of(&mut self, axes: &Value, values: &Value, path: &str) {
        for (axis, value) in fields(values).filter(|(axis, _)| !built_in(axis)) {
            if !axes[axis].is_object() {
                self.bad(format!("{path}.{axis}"), axis.as_str(), "");
            } else if !declares(&axes[axis], value) {
                self.bad(format!("{path}.{axis}"), string(value), "");
            }
        }
    }
}
