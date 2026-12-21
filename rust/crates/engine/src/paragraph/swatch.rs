//! Inline palette samples use the same source, paint and hit boxes as
//! text labels. Their gap is explicit, independent of adjacent spaces.
use super::{Chip, InlineBoxKind};
use crate::{Color, ParagraphStyle, Rect, markup::Span, style::length_px};

fn channel(s: &str, scale: f64) -> Option<u8> {
    let v = match s.strip_suffix('%') {
        Some(pct) => pct.parse::<f64>().ok()? / 100. * 255.,
        None => s.parse::<f64>().ok()? * scale,
    };
    v.is_finite().then(|| v.round().clamp(0., 255.) as u8)
}

fn rgb(s: &str) -> Option<Color> {
    let (function, body) = s.strip_suffix(')')?.split_once('(')?;
    if !function.eq_ignore_ascii_case("rgb") && !function.eq_ignore_ascii_case("rgba") {
        return None;
    }
    let mut parts = body.split(|c: char| c == ',' || c == '/' || c.is_ascii_whitespace()).filter(|p| !p.is_empty());
    let mut value = Color::rgb(channel(parts.next()?, 1.)?, channel(parts.next()?, 1.)?, channel(parts.next()?, 1.)?);
    if let Some(alpha) = parts.next() {
        value.a = channel(alpha, 255.)?
    }
    parts.next().is_none().then_some(value)
}

fn dimension(s: &str, style: &ParagraphStyle) -> Option<f64> {
    let s = s.trim();
    let end = s.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(s.len());
    let (number, suffix) = s.split_at(end);
    if number.ends_with('.') {
        return None;
    }
    let raw = number.parse::<f64>().ok()?;
    let unit = suffix.trim_start();
    let unit = if unit.is_empty() { "pt" } else { unit };
    length_px(raw, &unit.to_ascii_lowercase(), style.dpi, style.text.size).ok()
}

pub(super) fn sample(span: &Span, style: &ParagraphStyle) -> Chip {
    let attr = |k: &str| span.attrs.get(k).map(|s| s.trim()).filter(|s| !s.is_empty());
    let size = style.text.size;
    let length = |v: &str| dimension(v, style);
    let resolve = |v: &str| Color::from_hex(v).or_else(|| rgb(v)).or_else(|| style.palette.get(v).copied());
    let side = attr("size").and_then(length).filter(|&v| v > 0.).unwrap_or(size * 0.75).max(1.);
    let radius = attr("radius").and_then(length).unwrap_or_default().min(side * 0.5);
    let right = attr("gap").and_then(length).unwrap_or_default();
    let mut border = (0.06 * side).max(0.5);
    let mut ink = None;
    if let Some(shorthand) = attr("border") {
        if shorthand.eq_ignore_ascii_case("none") {
            border = 0.
        } else {
            for field in shorthand.split_whitespace() {
                if let Some(width) = length(field) { border = width } else { ink = Some(field) }
            }
        }
    }
    border = attr("borderWidth").and_then(length).unwrap_or(border).min(side * 0.5);
    let text = &style.text;
    let fallback = if span.marks.bold {
        text.bold_color
    } else if span.marks.italic {
        text.italic_color
    } else {
        text.color
    };
    let stroke = attr("borderColor").or(ink).and_then(resolve).unwrap_or(fallback);
    let background = attr("color").and_then(resolve).unwrap_or(Color::CLEAR);
    Chip {
        kind: InlineBoxKind::Swatch,
        paths: crate::paint::FramePaths::new(Rect::new(0., 0., side, side), radius, border, background, stroke),
        // The default palette square uses a single filled and stroked rect.
        plain_swatch: right == 0.
            && ["size", "radius", "border", "borderColor", "borderWidth"].iter().all(|k| attr(k).is_none()),
        style: "".into(),
        field: None,
        attrs: span.attrs.clone(),
        size,
        label: None,
        width: side,
        ascent: side,
        descent: 0.,
        left: 0.,
        right,
        padding: 0.,
        border,
        radius,
        background,
        stroke,
        gap: 0.,
    }
}
