use super::manifest::{array, extend};
use serde_json::{Value, json};
use std::sync::OnceLock;

fn data() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/resource-types.json")).expect("embedded resource labels")
    })
}

pub(super) fn resource_types(locale: &str) -> &'static Value {
    let data = data();
    let key = super::locale::label_key(locale);
    data.get(key.as_str()).unwrap_or(&data["en"])
}

pub(crate) fn base(locale: &str) -> Value {
    let data = data();
    let list = resource_types(locale);
    json!({"colorPalette":data["colorPalette"],"resourceTypes":list})
}

pub(crate) fn atom(value: &Value) -> bool {
    value.get("hex").is_some() || (value.get("value").is_some() && value.get("unit").is_some())
}

fn apply(base: &mut Value, layer: &Value, key: &str) {
    if let Some(entries) = layer.as_array() {
        let field = match key {
            "levels" => "level",
            "customFonts" => "name",
            _ => "id",
        };
        let keyed = array(base).iter().chain(entries).all(|item| item[field].is_string() || item[field].is_number());
        if keyed {
            if !base.is_array() {
                *base = json!([]);
            }
            let list = base.as_array_mut().unwrap();
            for entry in entries {
                let index = list.iter().position(|v| v[field] == entry[field]);
                if entry["$remove"] == true {
                    if let Some(i) = index {
                        list.remove(i);
                    }
                } else if let Some(i) = index {
                    apply(&mut list[i], entry, "");
                } else {
                    list.push(entry.clone());
                }
            }
            return;
        }
    }
    if base.is_object() && layer.is_object() && !atom(base) && !atom(layer) {
        fields(base, layer, false);
    } else {
        *base = layer.clone();
    }
}

fn fields(base: &mut Value, layer: &Value, factory: bool) {
    let object = base.as_object_mut().unwrap();
    for (key, value) in layer.as_object().unwrap() {
        if value.is_null() {
            object.shift_remove(key);
        } else if factory && value.is_array() && matches!(key.as_str(), "pageTemplates" | "calloutStyles") {
            // Edition overlays have already been applied. Preserve all
            // definitions and their indices, even when two names agree.
            object.insert(key.clone(), value.clone());
        } else {
            apply(object.entry(key.clone()).or_insert(Value::Null), value, key);
        }
    }
}

/// Apply a resolved edition over the factory settings. The caller checks
/// that the edition is a JSON object before entering the style reader.
pub(crate) fn with_defaults(config: &Value) -> Value {
    let mut full = crate::style::defaults().clone();
    fields(&mut full, config, true);
    full
}

/// Merge an edition or style over general editorial settings. Dimensions and
/// colors are atomic. Keyed lists support in-place changes and removals.
/// A null object member restores the default by deleting the general setting.
pub fn merge_config(general: &Value, overrides: &Value) -> Value {
    let mut merged = general.clone();
    if overrides.is_object() {
        apply(&mut merged, overrides, "");
    }
    merged
}

pub(super) fn resolve(mut base: Value, general: &Value, local: &Value, version: u64) -> Value {
    for (i, layer) in [general, local].into_iter().enumerate() {
        if !layer.is_object() {
            continue;
        }
        if version < 3 {
            let mut layer = layer.clone();
            super::migrate::heading_breaks(&mut layer);
            extend(&mut base, &layer);
        } else if i > 0 && version >= 21 {
            apply(&mut base, layer, "");
        } else {
            extend(&mut base, layer);
        }
    }
    base
}
