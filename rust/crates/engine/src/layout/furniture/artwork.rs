//! Non-text running elements. Images use the same resource expansion,
//! crop coordinates and lazy byte resolver as figures in the main flow.
use super::{Design, Slot, geometry::Size};
use crate::{
    Color, Rect, Styles,
    layout::objects,
    paint::FramePaths,
    style::dim,
    vdt::{Decoration, Image, RunningBox, RunningElement, RunningKind},
};
use std::sync::Arc;

use objects::crop;

impl Slot<'_> {
    fn image(&self, id: &str, plan: &Design<'_>, size: Size) -> Option<Image> {
        let v = self.definition;
        let spec = plan.doc.resource(id)?.editorial(plan.doc);
        let bitmap = spec["bitmap"].is_object();
        let data = if spec["kind"] == "video" {
            &spec["video"]["poster"]
        } else if bitmap {
            &spec["bitmap"]
        } else {
            &spec["svg"]
        };
        let dpi = plan.styles.page.dpi;
        let mut img = objects::image(id, &spec, 1., 1., plan.styles, None, objects::ImageSlot::Container).0;
        if img.file.is_none() && img.svg.is_none() {
            return None;
        }
        if let Some(local) = objects::crop_rect(&v["crop"]) {
            img.crop = Some(crop(img.crop, local));
        }
        let scale = if bitmap {
            dpi / crate::project::resolution::layout_resolution(
                data,
                &plan.styles.settings["layout"]["bitmapResolution"],
                dpi,
            )
        } else {
            1.
        };
        let w = objects::value(&data["width"], 1.) * scale * img.crop.map_or(1., |r| r.width);
        let h = objects::value(&data["height"], 1.) * scale * img.crop.map_or(1., |r| r.height);
        let (width, height) = match (size.width, size.height) {
            (Some(x), Some(y)) => (x, y),
            (Some(x), None) => (x, x * h / w),
            (None, Some(y)) => (y * w / h, y),
            (None, None) => (w, h),
        };
        let b = self.bounds(width, height);
        if !b.is_valid() || width <= 0. || height <= 0. {
            return None;
        }
        if v["fit"] == "cover" {
            let fill = (width / w).max(height / h);
            let visible_x = width / (w * fill);
            let visible_y = height / (h * fill);
            let align = |axis: &str, extent: f64| {
                let center = v["focus"][axis].as_f64().unwrap_or(0.5);
                (center - extent * 0.5).clamp(0., (1. - extent).max(0.))
            };
            if visible_x < 1. - 1e-6 || visible_y < 1. - 1e-6 {
                img.crop =
                    Some(crop(img.crop, Rect::new(align("x", visible_x), align("y", visible_y), visible_x, visible_y)));
            }
            img.bounds = b;
        } else {
            let fit = (width / w).min(height / h);
            let (dw, dh) = (w * fit, h * fit);
            img.bounds = Rect::new(b.x + (width - dw) * 0.5, b.y + (height - dh) * 0.5, dw, dh);
        }
        img.decorative |= v["decorative"] == true;
        if img.decorative {
            img.alt = Arc::default();
        }
        img.bounds.is_valid().then_some(img)
    }

    fn panel(&self, styles: &Styles, bounds: Rect) -> RunningBox {
        let v = &self.definition["style"];
        let px = |k: &str| dim(&v[k], styles.page.dpi, styles.body.text.size, 0.).max(0.);
        let fill = Color::read(&v["backgroundColor"], Color::CLEAR);
        let stroke = Color::read(&v["borderColor"], Color::CLEAR);
        let border = px("borderWidth").min(bounds.width.min(bounds.height));
        let radius = px("borderRadius").min(bounds.width.min(bounds.height) * 0.5);
        let paths = FramePaths::new(bounds, radius, border, fill, stroke);
        RunningBox { fill, stroke, border, radius, paths }
    }

    pub(super) fn artwork(
        &self,
        plan: &Design<'_>,
        size: Size,
        index: usize,
        id: &str,
    ) -> Option<(RunningElement, Decoration)> {
        let v = self.definition;
        let range = index..index + 1;
        match v["kind"].as_str()? {
            "image" => {
                let img = self.image(id, plan, size)?;
                Some((self.element(RunningKind::Image, img.bounds, range), Decoration::Image(img)))
            }
            "box" => {
                let b = self.bounds(size.room, size.depth);
                if !b.is_valid() {
                    return None;
                }
                let panel = self.panel(plan.styles, b);
                let mut e = self.element(RunningKind::Box, b, range);
                let fill = Decoration::Fill(b, panel.fill);
                e.panel = Some(Arc::new(panel));
                Some((e, fill))
            }
            "rule" => {
                let dpi = plan.styles.page.dpi;
                let stroke = dim(&v["thickness"], dpi, plan.styles.body.text.size, dpi / 144.);
                let vertical = v["direction"] == "vertical";
                let b = if vertical {
                    self.bounds(size.width.unwrap_or(stroke), size.depth)
                } else {
                    self.bounds(size.room, size.height.unwrap_or(stroke))
                };
                if !b.is_valid() || stroke <= 0. {
                    return None;
                }
                // Rule ink starts at the same origin as its design box.
                // The two may have different depths.
                let ink = if vertical { Rect { width: stroke, ..b } } else { Rect { height: stroke, ..b } };
                Some((
                    self.element(RunningKind::Rule, b, range),
                    Decoration::Fill(ink, Color::read(&v["color"], Color::BLACK)),
                ))
            }
            _ => None,
        }
    }
}
