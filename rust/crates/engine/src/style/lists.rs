//! Resolve list levels by their declared number. The bundled snapshot is
//! already fully expanded for the default face, weight and counter.
use super::{array, defaults};
use crate::{ParagraphStyle, Result, Styles};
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

// Keep overrides borrowed. A frame's list settings can apply to thousands
// of items, including levels with distinct faces and colours.
pub(crate) struct ListSettings<'a> {
    pub base: &'a Value,
    common: &'a Value,
    local: &'a Value,
    pub ordered: bool,
}
impl<'a> ListSettings<'a> {
    pub fn new(styles: &'a Styles, ordered: bool, local: Option<&'a Value>) -> Self {
        let base = styles.list(ordered);
        let common = if local.is_some() { styles.list(false) } else { base };
        Self { base, common, local: local.unwrap_or(&Value::Null), ordered }
    }

    pub fn level(&self, depth: usize) -> &'a Value {
        self.base["levels"].get(depth.min(4)).unwrap_or(self.base)
    }

    pub fn dimension(&self, name: &str) -> &Value {
        let parent = match name {
            "indent" | "gap" | "itemSpacing" => self.common,
            _ => self.base,
        };
        self.local.get(name).filter(|v| !v.is_null()).unwrap_or(&parent[name])
    }

    pub fn bullet(&self, level: &'a Value) -> &'a str {
        let authored = &self.local["bulletChar"];
        let value =
            if !authored.is_null() && authored != &self.base["bulletChar"] { authored } else { &level["bulletChar"] };
        value.as_str().unwrap_or("•")
    }

    pub fn face(&self, level: &Value, body: &ParagraphStyle, styles: &Styles) -> Result<ParagraphStyle> {
        let bullet = if self.ordered { &Value::Null } else { self.local };
        let mut face = body.list_face(level, bullet, &styles.page, &styles.body)?;
        let color = &self.local["color"];
        if !color.is_null() && (self.ordered || color["hex"] != self.base["color"]["hex"]) {
            face.text.color = crate::Color::read(color, face.text.color);
        }
        Ok(face)
    }
}
