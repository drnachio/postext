//! Resolve resource types for an actual occurrence. Authored records and
//! the public catalog view retain the original edition data.
use super::{Document, layers, locale, manifest::array};
use serde_json::Value;
use std::collections::BTreeMap;
use std::sync::{Arc, OnceLock};

pub(super) type Patches = OnceLock<Option<Arc<BTreeMap<String, Value>>>>;

fn supplement() -> &'static Value {
    static DATA: OnceLock<Value> = OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/resource-supplement.json")).expect("embedded resource defaults")
    })
}

fn builtin(locale: &str, id: &str) -> Option<&'static Value> {
    match id {
        "example" => {
            let data = supplement();
            Some(data.get(locale::label_key(locale)).unwrap_or(&data["en"]))
        }
        "figure" | "table" | "video" => array(layers::resource_types(locale)).iter().find(|r| r["id"] == id),
        _ => None,
    }
}

fn valid_reset(row: &Value) -> bool {
    matches!(row["resetOn"].as_str(), Some("never" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6"))
}

fn complete(row: &Value, id: &str, locale: &str) -> Value {
    let builtin = builtin(locale, id).unwrap_or(&Value::Null);
    let mut resolved = builtin.clone();
    if let (Some(base), Some(fields)) = (resolved.as_object_mut(), row.as_object()) {
        base.extend(fields.clone());
    } else {
        resolved = row.clone();
    }
    let name = row["name"].as_str().or_else(|| builtin["name"].as_str()).unwrap_or(id);
    resolved["name"] = name.into();
    if !row["shortLabel"].is_string() {
        resolved["shortLabel"] = row["name"].as_str().or_else(|| builtin["shortLabel"].as_str()).unwrap_or(name).into();
    }
    if !row["captionPrefix"].is_string() {
        resolved["captionPrefix"] = builtin["captionPrefix"].as_str().unwrap_or(name).into();
    }
    if !row["numberingTemplate"].is_string() {
        let local = builtin["numberingTemplate"]
            .as_str()
            .or_else(|| layers::resource_types(locale)[0]["numberingTemplate"].as_str());
        resolved["numberingTemplate"] = local.unwrap_or("{h1}.{n}").into();
    }
    if !valid_reset(row) {
        resolved["resetOn"] = builtin["resetOn"].as_str().unwrap_or("h1").into();
    }
    if !row["counterFormat"].is_string() {
        resolved["counterFormat"] = "decimal".into();
    }
    resolved
}

fn patches(rows: &Value, locale: &str) -> Option<Arc<BTreeMap<String, Value>>> {
    let mut entries = BTreeMap::new();
    for row in array(rows) {
        let Some(id) = row["id"].as_str() else { continue };
        if valid_reset(row)
            && ["name", "shortLabel", "captionPrefix", "numberingTemplate", "counterFormat"]
                .iter()
                .all(|&key| row[key].is_string())
        {
            continue;
        }
        entries.entry(id.to_owned()).or_insert_with(|| complete(row, id, locale));
    }
    (!entries.is_empty()).then(|| Arc::new(entries))
}

impl Document {
    // Resource wording follows documentLocale. A per-dictionary tag
    // selects a hyphenator without changing the project's labels.
    fn label_locale(&self) -> &str {
        let config = self.config();
        [&config["locale"], &config["bodyText"]["hyphenation"]["locale"]]
            .into_iter()
            .filter_map(Value::as_str)
            .map(str::trim)
            .find(|s| !s.is_empty())
            .unwrap_or_else(|| self.locale())
    }

    /// Use the same defaults in placement, caption shaping and references.
    /// The caller has already found a resource with this type.
    pub(crate) fn type_for_resource(&self, id: &str) -> Option<&Value> {
        let Some(rows) = self.config().get("resourceTypes").filter(|v| v.is_array()) else {
            return if id == "unnumbered" {
                Some(&supplement()["unnumbered"])
            } else {
                builtin(self.label_locale(), id)
            };
        };
        let extra = self.project.type_patches.get_or_init(|| patches(rows, self.label_locale()));
        if let Some(record) = extra.as_deref().and_then(|entries| entries.get(id)) {
            return Some(record);
        }
        self.resource_type(id).or_else(|| match id {
            "video" | "example" => builtin(self.label_locale(), id),
            "unnumbered" => Some(&supplement()["unnumbered"]),
            _ => None,
        })
    }
}
