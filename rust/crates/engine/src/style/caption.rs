//! Resolve metrics that depend on the *final* caption face and size.
//! A resource type can override the document's caption settings without
//! resetting an explicitly selected size or colour for its closing note.
use super::Styles;
use crate::{Error, Result, merge_config};
use serde_json::Value;
use std::borrow::Cow;

fn value(size: &Value) -> Option<f64> {
    size["value"].as_f64().or_else(|| size.as_f64())
}

fn note_size(size: &Value) -> Option<Value> {
    let n = value(size)? * 0.85;
    Some(if size.is_object() { serde_json::json!({"value": n, "unit": size["unit"]}) } else { n.into() })
}

pub(super) fn resolve(style: &mut Value, input: &Value) -> Result<()> {
    if !style.is_object() || !style["note"].is_object() {
        return Err(Error::Configuration("expected caption and caption note settings".into()));
    }
    // A resource type with a family of its own takes no figures from here.
    super::figures::write(style, "fontFamily");
    if let Some(fields) = style.as_object_mut() {
        fields.shift_remove("figureStyle");
    }
    if input["labelColor"].is_null() {
        style["labelColor"] = style["color"].clone();
    }
    if input["note"]["color"].is_null() {
        style["note"]["color"] = style["color"].clone();
    }
    if input["note"]["fontSize"].is_null()
        && let Some(size) = note_size(&style["fontSize"])
    {
        style["note"]["fontSize"] = size;
    }
    Ok(())
}

impl Styles {
    pub(crate) fn caption_style(&self, kind: Option<&Value>) -> Result<Cow<'_, Value>> {
        let base = &self.settings["captionStyle"];
        let Some(extra) = kind.and_then(|v| v.get("captionStyle")).filter(|v| v.is_object()) else {
            return Ok(Cow::Borrowed(base));
        };
        let mut style = merge_config(base, extra);
        super::figures::write(&mut style, "fontFamily");
        if !style["note"].is_object() {
            return Err(Error::Configuration("expected resource type caption note settings".into()));
        }
        // The host treats a note equal to the derived value as inherited
        // even if the document has serialized the resolved defaults.
        if extra["labelColor"].is_null() && base["labelColor"] == base["color"] {
            style["labelColor"] = style["color"].clone();
        }
        if extra["note"]["color"].is_null() && base["note"]["color"] == base["color"] {
            style["note"]["color"] = style["color"].clone();
        }
        if extra["note"]["fontSize"].is_null()
            && let Some(size) = note_size(&base["fontSize"])
            && base["note"]["fontSize"]["unit"] == size["unit"]
            && value(&base["note"]["fontSize"]) == value(&size)
            && let Some(next) = note_size(&style["fontSize"])
        {
            style["note"]["fontSize"] = next;
        }
        Ok(Cow::Owned(style))
    }
}
