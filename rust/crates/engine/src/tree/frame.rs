//! The document tree as a PVDT v1 frame, for the readers of 1.x. Numbers,
//! texts and places are those of the values.
use crate::tree::value::Value;
use crate::{
    Error, Result, Snapshot,
    vdt::compact::{self, Value as Wire},
};

/// The same value for the codec. It borrows every text and name.
fn wire(value: &Value) -> Wire<'_> {
    match value {
        Value::Null => Wire::Null,
        Value::Bool(b) => Wire::Bool(*b),
        Value::Number(n) => Wire::Number(*n),
        Value::String(s) => Wire::String(s.as_str()),
        Value::Array(list) => Wire::Array(list.iter().map(wire).collect()),
        Value::Places(list) => Wire::Integers(list.clone()),
        Value::Object(fields) => Wire::Object(fields.fields().iter().map(|(k, v)| (k.as_ref(), wire(v))).collect()),
    }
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
        encode(&self.tree())
    }

    /// [Self::page_tree] as a PVDT v1 frame.
    pub fn page_frame(&self, index: usize) -> Result<Vec<u8>> {
        encode(&self.sheet_tree(index).ok_or(Error::InvalidPosition)?)
    }
}
