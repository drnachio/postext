//! The document tree as a PVDT v1 frame, for the readers of 1.x. Numbers,
//! texts and places are those of the values.
use crate::{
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

pub(super) fn encode(tree: &Value) -> Result<Vec<u8>> {
    compact::encode(&wire(tree)).map_err(|e| match e {
        compact::Error::Limit(what) => Error::Limit(what),
        other => Error::Archive(other.to_string()),
    })
}

impl Snapshot {
    /// [Self::document_tree] as a PVDT v1 frame.
    pub fn document_frame(&self) -> Result<Vec<u8>> {
        encode(&self.document_tree())
    }

    /// [Self::page_tree] as a PVDT v1 frame.
    pub fn page_frame(&self, index: usize) -> Result<Vec<u8>> {
        encode(&self.page_tree(index).ok_or(Error::InvalidPosition)?)
    }
}
