//! Inline objects in the unplaced API arrive after markup parsing and
//! resource resolution. Keep the payload borrowed through the layout pass.
//! The private span key survives normalization and inserted line breaks.
use super::{input, invalid};
use crate::{
    Color, Inline, ParagraphStyle, Result,
    exercises::print::{BLANK, ROOM, UPRIGHT},
    markup::{Attributes, Span, Text},
    paragraph::{Chip, Composer, Input, chip::Label, symbol},
};
use serde_json::Value;

const INDEX: &str = "postext/part";

#[derive(Clone, Copy, Default)]
pub(crate) struct Objects<'a>(&'a [Value]);

impl<'a> Objects<'a> {
    pub(super) fn new(text: &Text, request: &'a Value) -> Self {
        if text.spans.iter().any(|s| matches!(s.role, Inline::Object(..))) {
            Self(request["spans"].as_array().map_or(&[], Vec::as_slice))
        } else {
            Self::default()
        }
    }

    pub(crate) fn get(self, span: &Span) -> Option<&'a Value> {
        if self.0.is_empty() {
            return None;
        }
        let index = span.attrs.get(INDEX)?.parse::<usize>().ok()?;
        self.0.get(index)
    }

    /// The caller has already rendered the formula. Its drawing stays
    /// unchanged and its advance participates in the actual line decisions.
    pub(in crate::paragraph) fn formulas(self, text: &Text, input: &mut Input) {
        if self.0.is_empty() || input.units.is_empty() {
            return;
        }
        let first = input.map[0] as usize;
        let start = text.spans.partition_point(|s| s.range.start < first);
        let before = input.advances.len();
        for span in &text.spans[start..] {
            if span.range.start >= *input.map.last().unwrap() as usize {
                break;
            }
            if matches!(&span.role, Inline::Object(name, _) if name.as_ref() == "math")
                && let Some(width) = self.get(span).and_then(|v| v["mathRender"]["widthPx"].as_f64())
            {
                let at = input.unit(span.range.start);
                if at < input.units.len() && input.map[at] as usize == span.range.start {
                    input.advances.push((at as u32, width));
                }
            }
        }
        if before > 0 && before != input.advances.len() {
            input.advances.sort_unstable_by_key(|v| v.0);
        }
    }
}

fn pixels(v: &Value, key: &str) -> Result<Option<f64>> {
    if v[key].is_null() {
        return Ok(None);
    }
    v[key].as_f64().filter(|n| (0.0..=1e6).contains(n)).map(Some).ok_or_else(|| invalid(key))
}

pub(super) fn read(s: &Value, index: usize, attrs: &mut Attributes) -> Result<Option<Inline>> {
    let (kind, label) = if s["chip"].is_object() {
        let c = &s["chip"];
        if !c["spans"].is_array() {
            return Err(invalid("chip.spans"));
        }
        if c["upright"] == true {
            attrs.insert(UPRIGHT.into(), String::new());
        }
        if c["blank"] == true {
            attrs.insert(BLANK.into(), c["blankLabel"].as_str().unwrap_or("").into());
        }
        ("chip", "")
    } else if s["swatch"].is_object() {
        let sample = &s["swatch"];
        if let Some(color) = sample["color"].as_str() {
            attrs.insert("color".into(), color.into());
        }
        let icon = &sample["icon"];
        if icon.is_object() {
            for key in ["resource", "glyph", "font", "line"] {
                if let Some(raw) = icon[key].as_str() {
                    attrs.insert(key.into(), raw.into());
                }
            }
            for key in ["size", "drop"] {
                if let Some(n) = pixels(icon, key)? {
                    attrs.insert(key.into(), n.to_string());
                }
            }
            let picture = &icon["picture"];
            if let Some(file) = picture["fileId"].as_str().filter(|_| attrs.contains_key("resource")) {
                attrs.insert(symbol::FILE.into(), file.into());
                if let Some(n) = pixels(picture, "aspect")?.filter(|&n| n > 0.) {
                    attrs.insert(symbol::ASPECT.into(), n.to_string());
                }
            }
            ("icon", icon["alt"].as_str().unwrap_or(""))
        } else {
            let b = &sample["box"];
            for (key, name) in
                [("sidePx", "size"), ("gapPx", "gap"), ("radiusPx", "radius"), ("borderWidthPx", "borderWidth")]
            {
                if let Some(n) = pixels(b, key)? {
                    attrs.insert(name.into(), format!("{n}px"));
                }
            }
            if let Some(color) = b["borderColor"].as_str() {
                attrs.insert("borderColor".into(), color.into());
            }
            ("swatch", "")
        }
    } else if s["math"].is_object() && s["mathRender"].is_object() {
        pixels(&s["mathRender"], "widthPx")?.ok_or_else(|| invalid("mathRender.widthPx"))?;
        ("math", "")
    } else {
        return Ok(None);
    };
    attrs.insert(INDEX.into(), index.to_string());
    Ok(Some(Inline::Object(kind.into(), label.into())))
}

impl Composer {
    pub(in crate::paragraph) fn resolved_chip(
        &mut self,
        span: &Span,
        c: &Value,
        style: &ParagraphStyle,
    ) -> Result<Chip> {
        let b = &c["box"];
        let size = pixels(b, "fontSizePx")?.unwrap_or(style.text.size);
        let y = pixels(b, "paddingYPx")?.unwrap_or(0.);
        let color = |key: &str| b[key].as_str().and_then(Color::from_hex);
        let look = Label {
            id: b["styleId"].as_str().unwrap_or(""),
            size,
            border: pixels(b, "borderWidthPx")?.unwrap_or_default(),
            top: pixels(b, "paddingTopPx")?.unwrap_or(y),
            bottom: pixels(b, "paddingBottomPx")?.unwrap_or(y),
            pad: pixels(b, "paddingXPx")?.unwrap_or_default(),
            min_width: pixels(b, "minWidthPx")?.unwrap_or_default(),
            radius: pixels(b, "borderRadiusPx")?.unwrap_or_default(),
            gap: pixels(b, "gapPx")?.unwrap_or_default(),
            background: color("background").unwrap_or(Color::CLEAR),
            stroke: color("borderColor").unwrap_or(Color::CLEAR),
            family: b["fontFamily"].as_str(),
            weight: (span.marks.bold || b["bold"] == true).then_some(style.text.bold_weight),
            italic: b["italic"] == true,
            color: color("color"),
            underline: b["underline"].as_str(),
            pen: None,
        };
        let mut own = style.clone();
        let label = input::read(c, &mut own)?;
        own.small_caps |= span.marks.small_caps;
        if label.spans.iter().any(|s| matches!(s.role, Inline::Object(..))) {
            return Err(invalid("chip.spans"));
        }
        let mut sized;
        let span = if let Some(sample) = c["widthText"].as_str().filter(|s| !s.is_empty()) {
            let mut inner = style.clone();
            inner.text.size = size;
            if let Some(family) = look.family {
                inner.text.set_family(family);
            }
            if let Some(weight) = look.weight {
                inner.text.weight = weight;
            }
            inner.text.italic = (span.marks.italic || look.italic || inner.text.italic) && c["upright"] != true;
            sized = span.clone();
            if let Some(line) = self.label_line(&Text::plain(sample, 0), &mut inner)? {
                sized.attrs.insert(ROOM.into(), line.advance.to_string());
            }
            &sized
        } else {
            span
        };
        self.boxed_text(span, &label, &own, look)
    }
}
