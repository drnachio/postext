//! Resolve list levels by their declared number. The bundled snapshot is
//! already fully expanded for the default face, weight and counter.
use super::{array, defaults};
use serde_json::Value;

pub(super) fn resolve(full: &mut Value, source: &Value) {
    for (name, size, offset) in [
        ("orderedLists", "numberFontSize", "numberVerticalOffset"),
        ("unorderedLists", "bulletFontSize", "bulletVerticalOffset"),
    ] {
        let raw = &source[name];
        if raw.is_null() && full["bodyText"]["fontFamily"] == full[name]["fontFamily"] {
            continue;
        }
        if raw["fontFamily"].is_null() {
            full[name]["fontFamily"] = full["bodyText"]["fontFamily"].clone();
        }
        let base = &full[name];
        let ordered = name == "orderedLists";
        let custom = array(&raw["levels"]);
        let mut levels = defaults()[name]["levels"].clone();
        for level in levels.as_array_mut().expect("five bundled list levels") {
            let local = custom.iter().find(|item| item["level"] == level["level"]).unwrap_or(&Value::Null);
            for (field, from) in [
                ("fontFamily", "fontFamily"),
                ("fontWeight", "fontWeight"),
                ("italic", "italic"),
                ("fontSize", size),
                ("verticalOffset", offset),
                ("color", "color"),
            ] {
                level[field] = local.get(field).unwrap_or(&base[from]).clone();
            }
            if let Some(indent) = local.get("indent") {
                level["indent"] = indent.clone();
            }
            if ordered {
                for field in ["prefix", "separator", "numberFormat", "separatorGap"] {
                    level[field] = local.get(field).unwrap_or(&base[field]).clone();
                }
                for (field, from) in [
                    ("separatorFontFamily", "fontFamily"),
                    ("separatorFontWeight", "fontWeight"),
                    ("separatorItalic", "italic"),
                    ("separatorColor", "color"),
                ] {
                    level[field] = local.get(field).or_else(|| raw.get(field)).unwrap_or(&level[from]).clone();
                }
            } else {
                level["bulletChar"] = local.get("bulletChar").unwrap_or(&base["bulletChar"]).clone();
            }
        }
        full[name]["levels"] = levels;
    }
}
