//! Values of a design, which can come from a bundle that anyone made. Every
//! identifier, colour, number and address goes through here before it is
//! written in a drawing, so none can close an attribute or a tag.
use serde_json::{Value, json};

pub(super) const PREFIX: &str = "postext-cover";

pub(super) fn num_or(value: &Value, fallback: f64) -> f64 {
    value.as_f64().filter(|n| n.is_finite()).unwrap_or(fallback)
}

pub(super) fn num(value: &Value) -> f64 {
    num_or(value, 0.)
}

/// Whether a setting is there, as a script reads it.
pub(super) fn is(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(on) => *on,
        Value::Number(n) => n.as_f64().is_some_and(|n| n != 0.),
        Value::String(text) => !text.is_empty(),
        _ => true,
    }
}

pub(super) fn list(value: &Value) -> &[Value] {
    value.as_array().map_or(&[], Vec::as_slice)
}

/// Round half up, as the sheets of 1.x do.
pub(super) fn round(value: f64, unit: f64) -> f64 {
    let value = if value.is_finite() { (value * unit + 0.5).floor() / unit } else { 0. };
    if value == 0. { 0. } else { value }
}

pub(super) fn number(value: f64) -> Value {
    if value.fract() == 0. && value.abs() < 9e15 { (value as i64).into() } else { value.into() }
}

pub(super) fn mm(value: f64) -> Value {
    json!({"value": number(round(value, 1000.)), "unit": "mm"})
}

/// A number to the thousandth.
pub(super) fn n3(value: f64) -> f64 {
    round(value, 1e3)
}

/// A number to the ten-thousandth.
pub(super) fn n4(value: f64) -> f64 {
    round(value, 1e4)
}

pub(super) fn safe(letter: char) -> bool {
    letter.is_ascii_alphanumeric() || matches!(letter, '-' | '_')
}

pub(super) fn is_safe_id(id: &str) -> bool {
    !id.is_empty() && id.chars().all(safe)
}

pub(super) fn safe_id(id: &Value) -> String {
    let id = id.as_str().unwrap_or_default();
    let mut out = String::with_capacity(id.len());
    for c in id.chars() {
        if safe(c) {
            out.push(c);
        } else {
            (0..c.len_utf16()).for_each(|_| out.push('-'));
        }
    }
    if out.is_empty() { "x".into() } else { out }
}

/// `#rrggbb` or `#rrggbbaa`.
pub(super) fn hex<'a>(color: &'a Value, fallback: &'a str) -> std::borrow::Cow<'a, str> {
    let valid = |s: &&str| {
        matches!(s.len(), 7 | 9) && s.starts_with('#') && s.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
    };
    match color["hex"].as_str().filter(valid) {
        Some(text) => text.to_ascii_lowercase().into(),
        None => fallback.into(),
    }
}

/// The channels of a colour, the last one from 0 to 1.
pub(super) fn rgba(color: &Value) -> ([u8; 3], f64) {
    let hex = hex(color, "#000000");
    let at = |i: usize| hex.get(i..i + 2).and_then(|s| u8::from_str_radix(s, 16).ok()).unwrap_or(0);
    ([at(1), at(3), at(5)], if hex.len() == 9 { f64::from(at(7)) / 255. } else { 1. })
}

/// The colour in an SVG, with its opacity.
pub(super) fn fill(color: &Value, opacity: f64) -> String {
    let (rgb, alpha) = rgba(color);
    paint("fill", rgb, alpha * opacity.clamp(0., 1.), n3)
}

pub(super) fn paint(kind: &str, [r, g, b]: [u8; 3], alpha: f64, round: fn(f64) -> f64) -> String {
    let opacity = if alpha < 1. { format!(" {kind}-opacity=\"{}\"", round(alpha)) } else { String::new() };
    format!("{kind}=\"#{r:02x}{g:02x}{b:02x}\"{opacity}")
}

/// A colour with an opacity in its hexadecimal form.
pub(super) fn faded(color: &Value, opacity: &Value) -> Value {
    let Some(opacity) = opacity.as_f64().filter(|o| *o < 1.) else { return color.clone() };
    let mut out = color.clone();
    let alpha = round(opacity.clamp(0., 1.) * 255., 1.) as u8;
    out["hex"] = format!("{}{alpha:02x}", &hex(color, "#000000")[..7]).into();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_stay_inside_their_attributes() {
        assert_eq!(safe_id(&json!("a\"/>é😀")), "a------");
        assert_eq!(safe_id(&Value::Null), "x");
        assert_eq!(hex(&json!({"hex": "#fff\"/>"}), "#000000"), "#000000");
        assert_eq!(fill(&json!({"hex": "#AABBCC80"}), 0.5), "fill=\"#aabbcc\" fill-opacity=\"0.251\"");
        assert_eq!(faded(&json!({"hex": "#aabbcc"}), &json!(0.5))["hex"], "#aabbcc80");
        assert_eq!((mm(1.23456), mm(-0.), number(2.)), (json!({"value": 1.235, "unit": "mm"}), mm(0.), json!(2)));
    }
}
