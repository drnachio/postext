//! Resolve design sizes in the physical coordinate system of the slot.
//! Offsets move the pin before a fill or maximum width is computed.
use super::{Slot, dim};
use crate::{Rect, Styles};
use serde_json::Value;

pub(super) fn reference(placement: &Value, trim: Rect, area: Rect, right: bool, container: Rect) -> Rect {
    match placement["anchor"]["to"].as_str() {
        Some("page" | "trim") => trim,
        Some("contentArea") => area,
        Some("outer") if right => Rect::new(area.right(), area.y, (trim.right() - area.right()).max(0.), area.height),
        Some("outer") => Rect::new(trim.x, area.y, (area.x - trim.x).max(0.), area.height),
        _ => container,
    }
}

fn extent(length: f64, offset: f64, start: bool, end: bool) -> f64 {
    let inset = if start {
        offset
    } else if end {
        -offset
    } else {
        2. * offset.abs()
    };
    (length - inset).max(0.)
}

#[derive(Clone, Copy)]
pub(super) struct Size {
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub room: f64,
    pub depth: f64,
}

impl Slot<'_> {
    pub(super) fn size(&self, styles: &Styles) -> Size {
        let p = &self.definition["placement"];
        let preferred = &p["size"];
        let edge = p["anchor"]["edge"].as_str().unwrap_or("center");
        let em = dim(&self.definition["fontSize"], styles.page.dpi, styles.body.text.size, styles.body.text.size);
        let x = extent(self.container.width, self.x, edge.contains("left"), edge.contains("right"));
        let y = extent(self.container.height, self.y, edge.contains("top"), edge.contains("bottom"));
        let size = |k: &str, full: f64| {
            let v = &preferred[k];
            if v == "fill" {
                Some(full)
            } else if v.is_object() || v.is_number() {
                Some(dim(v, styles.page.dpi, em, 0.).max(0.))
            } else {
                None
            }
        };
        let width = size("width", x);
        let height = size("height", y);
        let room = width.unwrap_or_else(|| x.min(size("maxWidth", x).unwrap_or(x)));
        Size { width, height, room, depth: height.unwrap_or(y) }
    }
}
