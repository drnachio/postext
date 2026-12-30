//! Fingerprint of the resolved frames. Traverse the existing tree without
//! cloning it or allocating a second image of a page as serialized text.
use crate::FontLibrary;
use crate::tree::value::{Map, Value};
use std::hash::{DefaultHasher, Hash, Hasher};

pub(super) fn key(fonts: &FontLibrary, page: &Map, blocks: &[Value]) -> Option<String> {
    let mut ink = DefaultHasher::new();
    fields(&mut ink, page)?;
    list(&mut ink, blocks)?;
    for (_, face) in fonts.iter() {
        ink.write_u64(face.paint_key());
    }
    Some(format!("frames-{:016x}", ink.finish()))
}

fn fields(ink: &mut DefaultHasher, object: &Map) -> Option<()> {
    for (name, value) in object.fields() {
        match (name.as_ref(), value) {
            // Moving a paragraph earlier in the chapter moves every
            // subsequent source position, while its ink stays in place.
            (
                "sourceStart" | "sourceEnd" | "titleSourceStart" | "titleSourceEnd" | "contentIndex" | "containerId",
                Value::Number(_),
            )
            | ("attrSources", Value::Object(_))
            | ("sourceMap", Value::Places(_) | Value::Array(_)) => continue,
            // A file can be replaced under the same name outside the
            // engine. A bitmap with such a dependency must be repainted.
            ("fileId" | "resourceBlock", _) => return None,
            _ => {}
        }
        ink.write_u8(1);
        name.hash(ink);
        visit(ink, value)?;
    }
    ink.write_u8(0);
    Some(())
}

fn list(ink: &mut DefaultHasher, values: &[Value]) -> Option<()> {
    ink.write_u64(values.len() as u64);
    for value in values {
        visit(ink, value)?;
    }
    Some(())
}

fn visit(ink: &mut DefaultHasher, value: &Value) -> Option<()> {
    match value {
        Value::Null => ink.write_u8(0),
        Value::Bool(v) => ink.write_u8(1 + u8::from(*v)),
        Value::Number(v) => {
            ink.write_u8(3);
            ink.write_u64(v.to_bits());
        }
        Value::String(v) => {
            ink.write_u8(4);
            v.as_str().hash(ink);
        }
        Value::Array(v) => {
            ink.write_u8(5);
            list(ink, v)?;
        }
        Value::Object(v) => {
            ink.write_u8(6);
            fields(ink, v)?;
        }
        Value::Places(v) => {
            ink.write_u8(7);
            ink.write_u64(v.len() as u64);
            for n in v {
                ink.write_i32(*n);
            }
        }
    }
    Some(())
}
