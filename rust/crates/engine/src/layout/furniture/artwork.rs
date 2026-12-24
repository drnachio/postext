//! Pictures and panels of designs. Images use the same resource expansion,
//! crop coordinates and lazy byte resolver as figures in the main flow.
use crate::{
    Color, Rect, Styles, Transform,
    layout::objects,
    paint::FramePaths,
    style::dim,
    vdt::{Image, RunningBox},
};
use std::sync::Arc;

use objects::crop;

/// Position a resource in a design box without reading or decoding its payload.
/// `upright` maps the box to the sheet where the picture stands when the text
/// around it runs vertically: the box takes the picture's proportions turned.
pub(in crate::layout) fn image(
    v: &serde_json::Value,
    id: &str,
    doc: &crate::Document,
    styles: &Styles,
    size: (Option<f64>, Option<f64>),
    upright: Option<Transform>,
    bounds: impl FnOnce(f64, f64) -> Rect,
) -> Option<Image> {
    let spec = doc.resource(id)?.editorial(doc);
    let bitmap = spec["bitmap"].is_object();
    let data = if spec["kind"] == "video" {
        &spec["video"]["poster"]
    } else if bitmap {
        &spec["bitmap"]
    } else {
        &spec["svg"]
    };
    let dpi = styles.page.dpi;
    let mut img = objects::image(id, &spec, 1., 1., styles, None, objects::ImageSlot::Container).0;
    if img.file.is_none() && img.svg.is_none() {
        return None;
    }
    if let Some(local) = objects::crop_rect(&v["crop"]) {
        img.crop = Some(crop(img.crop, local));
    }
    let scale = if bitmap {
        dpi / crate::project::resolution::layout_resolution(data, &styles.settings["layout"]["bitmapResolution"], dpi)
    } else {
        1.
    };
    let w = objects::value(&data["width"], 1.) * scale * img.crop.map_or(1., |r| r.width);
    let h = objects::value(&data["height"], 1.) * scale * img.crop.map_or(1., |r| r.height);
    let (w, h) = if upright.is_some() { (h, w) } else { (w, h) };
    let (width, height) = match size {
        (Some(x), Some(y)) => (x, y),
        (Some(x), None) => (x, x * h / w),
        (None, Some(y)) => (y * w / h, y),
        (None, None) => (w, h),
    };
    let b = bounds(width, height);
    if !b.is_valid() || width <= 0. || height <= 0. {
        return None;
    }
    if v["fit"] == "cover" && size.0.is_some() && size.1.is_some() {
        // Use the same focus, protected-area fallback and fractional
        // clipping as panel artwork, including the resource's own crop.
        let focus = &v["focus"];
        let cut = crate::comics::Artwork {
            width: objects::value(&data["width"], 1.) * scale,
            height: objects::value(&data["height"], 1.) * scale,
            safe_area: objects::crop_rect(&spec["safeArea"]),
            crop: img.crop,
            focus: focus
                .is_object()
                .then(|| crate::Point::new(focus["x"].as_f64().unwrap_or(0.5), focus["y"].as_f64().unwrap_or(0.5))),
            ..Default::default()
        }
        .place(upright.map_or(b, |map| map.bounds(b)))
        .ok()?;
        img.crop = (cut.source.width < 1. - 1e-6 || cut.source.height < 1. - 1e-6).then_some(cut.source);
        let back = upright.map_or(Some(Transform::IDENTITY), Transform::inverse)?;
        img.bounds = b.intersection(back.bounds(cut.bounds))?;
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

pub(in crate::layout) fn panel(v: &serde_json::Value, styles: &Styles, bounds: Rect, em: f64) -> RunningBox {
    let px = |k: &str| dim(&v[k], styles.page.dpi, em, 0.).max(0.);
    let fill = Color::read(&v["backgroundColor"], Color::CLEAR);
    let stroke = Color::read(&v["borderColor"], Color::CLEAR);
    let border = px("borderWidth").min(bounds.width.min(bounds.height));
    let radius = px("borderRadius").min(bounds.width.min(bounds.height) * 0.5);
    let paths = FramePaths::new(bounds, radius, border, fill, stroke);
    RunningBox { fill, stroke, border, radius, paths }
}
