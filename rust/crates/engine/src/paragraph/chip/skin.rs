//! Intrinsic label dimensions. Publication needs these before minimum
//! width centring and clipping a corner to the actual painted box.
use crate::{Color, ParagraphStyle, markup::Span, style::dim};
use serde_json::Value;

pub(crate) fn pick<'a>(span: &Span, style: &'a ParagraphStyle) -> &'a Value {
    let id = span.attrs.get("style").map_or("", |s| s.trim());
    let styles = style.chip_styles.as_array().map_or(&[][..], |s| s.as_slice());
    styles.iter().find(|s| s["id"] == id).or_else(|| styles.first()).unwrap_or(&Value::Null)
}

pub(crate) struct LabelStyle {
    pub size: f64,
    pub border: f64,
    pub top: f64,
    pub bottom: f64,
    pub pad: f64,
    pub min_width: f64,
    pub radius: f64,
    pub gap: f64,
    pub background: Color,
    pub stroke: Color,
}

impl LabelStyle {
    pub fn new(v: &Value, style: &ParagraphStyle) -> Self {
        let dpi = style.dpi;
        let size = dim(&v["fontSize"], dpi, style.text.size, style.text.size).max(0.01);
        let length = |key: &str, default: f64| if v.is_null() { 0. } else { dim(&v[key], dpi, size, default).max(0.) };
        let y = length("paddingY", size * 0.1);
        Self {
            size,
            border: length("borderWidth", dpi / 144.),
            top: length("paddingTop", y),
            bottom: length("paddingBottom", y),
            pad: length("paddingX", size * 0.3),
            min_width: length("minWidth", 0.),
            radius: length("borderRadius", 0.3 * size),
            gap: length("gap", 0.25 * size),
            background: if v.is_null() || v["backgroundEnabled"] == false {
                Color::CLEAR
            } else {
                Color::read(&v["background"], Color::rgb(232, 238, 247))
            },
            stroke: Color::read(&v["borderColor"], Color::rgb(41, 90, 163)),
        }
    }
}
