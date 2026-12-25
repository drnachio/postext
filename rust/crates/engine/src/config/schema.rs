//! The JSON Schema of a configuration. `packages/postext/scripts/config-schema.mjs`
//! writes `data/config-schema.json` from the configuration types.
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// The schema (draft 2020-12) of the configuration of a book.
pub fn schema() -> &'static Value {
    static SCHEMA: OnceLock<Value> = OnceLock::new();
    SCHEMA.get_or_init(|| {
        serde_json::from_str(include_str!("../../data/config-schema.json")).expect("embedded configuration schema")
    })
}

/// The names of the sections of a configuration.
pub fn sections() -> impl Iterator<Item = &'static str> {
    // Hosts set this one for a layout. No book stores it.
    let keys = schema()["properties"].as_object().into_iter().flatten().map(|(key, _)| key.as_str());
    keys.filter(|key| !matches!(*key, "$schema" | "composedViewerLeaf"))
}

fn uses(node: &'static Value, found: &mut BTreeMap<&'static str, &'static Value>) {
    match node {
        Value::Array(list) => list.iter().for_each(|node| uses(node, found)),
        Value::Object(object) => {
            for (key, node) in object {
                let name = node.as_str().filter(|_| key == "$ref").and_then(|name| name.strip_prefix("#/$defs/"));
                match name {
                    Some(name) if !found.contains_key(name) => {
                        let definition = &schema()["$defs"][name];
                        found.insert(name, definition);
                        uses(definition, found);
                    }
                    _ => uses(node, found),
                }
            }
        }
        _ => (),
    }
}

/// The schema of one section, with only the definitions that it uses.
///
/// ```
/// let schema = postext_engine::config::section_schema("bodyText").unwrap();
/// assert_eq!(schema["title"], "Postext configuration: bodyText");
/// assert!(postext_engine::config::section_schema("body").is_none());
/// ```
pub fn section_schema(name: &str) -> Option<Value> {
    let name = sections().find(|section| *section == name)?;
    let whole = schema();
    let own = &whole["properties"][name];
    let mut found = BTreeMap::new();
    uses(own, &mut found);
    let mut out = json!({
        "$schema": whole["$schema"],
        "title": format!("Postext configuration: {name}"),
        "x-postext-configVersion": whole["x-postext-configVersion"],
    });
    for (key, value) in own.as_object().into_iter().flatten() {
        out[key] = value.clone();
    }
    out["$defs"] = Value::Object(Map::from_iter(found.into_iter().map(|(key, node)| (key.to_owned(), node.clone()))));
    Some(out)
}
