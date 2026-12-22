//! Author and safe crops are nested. Keep the safe rectangle in
//! coordinates relative to the authored picture until placement.
use super::{Image, crop, crop_rect};
use crate::Rect;
use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) struct Safe {
    area: Rect,
    aspect: f64,
    original: Option<Rect>,
}

impl Safe {
    pub fn new(image: &Image, spec: &Value) -> Option<Self> {
        let area = crop_rect(&spec["safeArea"])?;
        let (w, h) = image.intrinsic?;
        if w == 0 || h == 0 {
            return None;
        }
        let original = image.crop;
        let outer = original.unwrap_or(Rect::new(0., 0., 1., 1.));
        let local = Rect::new(
            (area.x - outer.x) / outer.width,
            (area.y - outer.y) / outer.height,
            area.width / outer.width,
            area.height / outer.height,
        );
        Some(Self {
            area: super::normalized_crop(local)?,
            original,
            aspect: f64::from(h) * outer.height / (f64::from(w) * outer.width),
        })
    }

    pub fn min_height(self, width: f64) -> f64 {
        width * self.aspect * self.area.height
    }

    pub fn source(self, body: Rect) -> Option<Rect> {
        let natural = body.width * self.aspect;
        if body.width <= 0. || body.height <= 0. || (body.height - natural).abs() < 0.01 {
            return self.original;
        }
        let cut = |start: f64, size: f64, visible: f64| {
            let margins = 1. - size;
            if margins <= 1e-9 { 0. } else { (start * (1. - visible) / margins).clamp(0., (1. - visible).max(0.)) }
        };
        let local = if body.height > natural {
            let w = self.area.width.max(natural / body.height);
            Rect::new(cut(self.area.x, self.area.width, w), 0., w, 1.)
        } else {
            let h = self.area.height.max(body.height / natural);
            Rect::new(0., cut(self.area.y, self.area.height, h), 1., h)
        };
        Some(crop(self.original, local))
    }
}
