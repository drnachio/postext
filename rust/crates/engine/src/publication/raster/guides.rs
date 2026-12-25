//! Guides over a proof of a cover.
use super::{Bitmap, sk};
use crate::cover::{Guide, GuideShape};
use crate::{Error, Rect, Result};

impl Bitmap {
    /// Draw guides in millimetres, at `k` pixels each, from the corner of
    /// an opaque picture.
    pub(crate) fn guides(&mut self, guides: &[(Guide, GuideShape)], k: f64) -> Result<()> {
        let mut pixels =
            sk::PixmapMut::from_bytes(&mut self.rgba, self.width, self.height).ok_or(Error::Limit("raster buffer"))?;
        let width = (k * 0.25).max(1.);
        let (right, bottom) = (pixels.width() as f32, pixels.height() as f32);
        for (guide, shape) in guides {
            let [r8, g8, b8] = guide.color();
            let mut paint = sk::Paint::default();
            paint.set_color_rgba8(r8, g8, b8, 255);
            // The edge of the bleed is the edge of the picture: whole pixels.
            if *guide == Guide::Bleed {
                let line = width.round() as f32;
                let sides = [
                    (0., 0., right, line),
                    (0., bottom - line, right, line),
                    (0., 0., line, bottom),
                    (right - line, 0., line, bottom),
                ];
                for (x, y, w, h) in sides {
                    if let Some(side) = sk::Rect::from_xywh(x, y, w, h) {
                        pixels.fill_rect(side, &paint, sk::Transform::identity(), None);
                    }
                }
                continue;
            }
            let mut path = sk::PathBuilder::new();
            match *shape {
                GuideShape::Line(a, b) => {
                    path.move_to((a.x * k) as f32, (a.y * k) as f32);
                    path.line_to((b.x * k) as f32, (b.y * k) as f32);
                }
                GuideShape::Box(area) => {
                    let r = Rect::new(area.x * k, area.y * k, area.width * k, area.height * k);
                    let Some(r) = sk::Rect::from_xywh(r.x as f32, r.y as f32, r.width as f32, r.height as f32) else {
                        continue;
                    };
                    path.push_rect(r);
                    if *guide == Guide::Barcode {
                        let mut ground = paint.clone();
                        ground.set_color_rgba8(r8, g8, b8, 0x55);
                        pixels.fill_rect(r, &ground, sk::Transform::identity(), None);
                    }
                }
            }
            let Some(path) = path.finish() else { continue };
            let gap = (k * 1.5) as f32;
            let dash = if *guide == Guide::Safe { sk::StrokeDash::new(vec![gap, gap], 0.) } else { None };
            let stroke = sk::Stroke { width: width as f32, dash, ..Default::default() };
            pixels.stroke_path(&path, &paint, &stroke, sk::Transform::identity(), None);
        }
        Ok(())
    }
}
