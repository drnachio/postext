//! Fractional source geometry shared by running pictures and comic panels.
use crate::Rect;
use serde_json::Value;

pub(crate) fn crop(parent: Option<Rect>, child: Rect) -> Rect {
    let r = parent.unwrap_or(Rect::new(0., 0., 1., 1.));
    Rect::new(r.x + child.x * r.width, r.y + child.y * r.height, child.width * r.width, child.height * r.height)
}
pub(crate) fn crop_rect(spec: &Value) -> Option<Rect> {
    normalize(rect(spec)?)
}

pub(crate) fn rect(spec: &Value) -> Option<Rect> {
    Some(Rect::new(spec["x"].as_f64()?, spec["y"].as_f64()?, spec["width"].as_f64()?, spec["height"].as_f64()?))
}

// Keep only meaningful restrictions. The full image has no crop.
pub(crate) fn normalize(Rect { x, y, width, height }: Rect) -> Option<Rect> {
    if ![x, y, width, height].into_iter().all(f64::is_finite) {
        return None;
    }
    let right = (x + width).clamp(0., 1.);
    let bottom = (y + height).clamp(0., 1.);
    let x = x.clamp(0., 1.);
    let y = y.clamp(0., 1.);
    let w = right - x;
    let h = bottom - y;
    (w >= 0.02 && h >= 0.02 && (w < 1. - 1e-6 || h < 1. - 1e-6)).then(|| Rect::new(x, y, w, h))
}

pub(crate) fn within(area: Rect, outer: Rect) -> Option<Rect> {
    normalize(Rect::new(
        (area.x - outer.x) / outer.width,
        (area.y - outer.y) / outer.height,
        area.width / outer.width,
        area.height / outer.height,
    ))
}

pub(crate) fn full_picture(placed: Rect, source: Rect) -> Rect {
    let w = placed.width / source.width;
    let h = placed.height / source.height;
    Rect::new(placed.x - source.x * w, placed.y - source.y * h, w, h)
}
