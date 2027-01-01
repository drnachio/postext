//! Size and placement are resolved independently for each supplied run.
//! A paragraph may contain a superscript, a scaled call and another call
//! above the line. Each uses the same face slots and pen as a book note.
use super::invalid;
use crate::{
    CharacterStyle, Color, Inline, ParagraphStyle, Result, TextLength,
    markup::{Attributes, Span},
    style::annotations,
};
use serde_json::Value;
use std::sync::Arc;

#[derive(Default)]
pub(super) struct Faces(Vec<CharacterStyle>);

impl Faces {
    fn install(&mut self, span: &mut Span, mut face: CharacterStyle) -> Result<()> {
        // The group limit is the one used by the paragraph's font slots.
        let mut found = None;
        for own in &self.0 {
            face.id = own.id.clone();
            if *own == face {
                found = Some(own.id.clone());
                break;
            }
        }
        let id = if let Some(id) = found {
            id
        } else {
            if self.0.len() >= CharacterStyle::MAX_GROUPS {
                return Err(crate::Error::Limit("paragraph annotation faces"));
            }
            face.id = format!("postext/{}", self.0.len()).into();
            let id = face.id.clone();
            self.0.push(face);
            id
        };
        span.attrs.insert(annotations::RESOLVED_FACE.into(), id.to_string());
        Ok(())
    }

    pub(super) fn set_style(self, style: &mut ParagraphStyle) {
        // A supplied annotation face may cover only Western characters.
        // Fall back to the surrounding family before the other requested
        // families, as for a reading set over its base.
        if self.0.iter().any(|s| s.family.is_some()) {
            let text = &mut style.text;
            text.fallback = std::iter::once(text.family.clone()).chain(text.fallback.iter().cloned()).collect();
        }
        if !self.0.is_empty() {
            style.characters = self.0.into();
        }
    }

    pub(super) fn apply(&mut self, span: &mut Span, s: &Value) -> Result<()> {
        match &span.role {
            Inline::Footnote(_) => {
                let call = &s["footnote"];
                let placed = call["place"].as_str().filter(|v| matches!(*v, "side" | "right"));
                if let Some(place) = placed {
                    span.attrs.insert(annotations::CALL_POSITION.into(), place.into());
                }
                if (placed.is_some() || span.script().is_none())
                    && let Some(scale) = call["scale"].as_f64().filter(|&n| n > 0. && (n - 1.).abs() > 1e-6)
                {
                    if scale > 1e6 {
                        return Err(invalid("footnote.scale"));
                    }
                    self.install(span, CharacterStyle::sized(TextLength::Em(scale)))?;
                }
            }
            Inline::Ruby(..) => {
                let ruby = &s["ruby"];
                for field in ["position", "align", "overhang"] {
                    if let Some(value) = ruby[field].as_str() {
                        span.attrs.insert(field.into(), value.into());
                    }
                }
                for mode in ["mono", "jukugo"] {
                    if ruby[mode] == true {
                        span.attrs.insert("mode".into(), mode.into());
                    }
                }
                if ruby["fullKana"] == true {
                    span.attrs.insert("smallKana".into(), "full".into());
                }
                if let Some(id) = ruby["id"].as_u64() {
                    span.attrs.insert(annotations::RUBY_ID.into(), id.to_string());
                }
                annotation(&mut span.attrs, ruby);
            }
            _ if span.attrs.contains_key(annotations::FOLD) => {
                annotation(&mut span.attrs, &s["warichu"]);
                if let Some(font) = span.attrs.get(annotations::READING_FONT)
                    && let Some((px, family)) = reading_face(font)
                {
                    let mut style = CharacterStyle::sized(TextLength::Pixels(px));
                    style.family = family.map(Arc::from);
                    style.color = s["warichu"]["color"].as_str().and_then(Color::from_hex);
                    self.install(span, style)?;
                }
            }
            _ => (),
        }
        Ok(())
    }
}

fn annotation(attrs: &mut Attributes, v: &Value) {
    for (field, key) in [("fontString", annotations::READING_FONT), ("color", annotations::READING_INK)] {
        if let Some(value) = v[field].as_str().filter(|v| !v.is_empty()) {
            attrs.insert(key.into(), value.into());
        }
    }
}

/// The public inline representation has already resolved ems and points
/// to the px size in a CSS font shorthand.
pub(in crate::paragraph) fn reading_face(css: &str) -> Option<(f64, Option<&str>)> {
    let (head, tail) = css.split_once("px")?;
    let size = head.split_ascii_whitespace().next_back()?.parse::<f64>().ok()?;
    let family = tail.trim().split(',').next()?.trim().trim_matches(['"', '\'']);
    (size > 0. && size <= 1e6).then_some((size, (!family.is_empty()).then_some(family)))
}
