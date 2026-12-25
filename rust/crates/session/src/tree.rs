//! The document tree of 1.x as a PVDT v1 frame, for the renderers that
//! read it. Numbers, texts and places are those of the composed snapshot.
use super::{Reply, commands::index};
use postext_engine::{
    Error, Result, Snapshot,
    vdt::compact::{self, Value as Wire},
};
use serde_json::Value;

/// The same value for the codec. It borrows every text and name.
fn wire(value: &Value) -> Wire<'_> {
    match value {
        Value::Null => Wire::Null,
        Value::Bool(b) => Wire::Bool(*b),
        Value::Number(n) => Wire::Number(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => Wire::String(s),
        Value::Array(list) => Wire::Array(list.iter().map(wire).collect()),
        Value::Object(fields) => {
            if let Some(bounds) = bounds(value).filter(|_| fields.len() == 4) {
                return Wire::Bounds(bounds);
            }
            Wire::Object(fields.iter().map(|(k, v)| (k.as_str(), wire(v))).collect())
        }
    }
}

fn bounds(value: &Value) -> Option<[f64; 4]> {
    Some([value.get("x")?.as_f64()?, value.get("y")?.as_f64()?, value["width"].as_f64()?, value["height"].as_f64()?])
}

pub fn write(view: &Snapshot, command: &Value, op: &str) -> Result<Reply> {
    let tree = match op {
        "pageTree" => view.page_tree(index(command, "page")?).ok_or(Error::InvalidPosition)?,
        _ => view.document_tree(),
    };
    compact::encode(&wire(&tree)).map(Reply::binary).map_err(super::archive::error)
}
