//! Pictures and panels of designs. Images use the same resource expansion,
//! crop coordinates and lazy byte resolver as figures in the main flow.
use crate::{
    Rect, Styles, Transform,
    layout::objects,
    vdt::{Cut, Filling, Image},
};
use std::sync::Arc;

use objects::crop;

/// A design may name a non-decorative image with its caption. Read the
/// caption once, when placing the image, so native and web readers agree.
fn caption(raw: &str, config: &serde_json::Value) -> Arc<str> {
    fn append(out: &mut String, raw: &str, config: &serde_json::Value, depth: usize) {
        use crate::Inline;
        for (span, words) in crate::Parser::snippet(raw, config).runs() {
            match &span.role {
                Inline::Object(kind, label) if matches!(kind.as_ref(), "chip" | "conum") && depth < 8 => {
                    append(out, label, config, depth + 1);
                }
                Inline::Footnote(_) | Inline::Object(..) => (),
                Inline::Reference(_) => out.push_str(span.attrs.get("text").map_or("", String::as_str)),
                Inline::Math(tex) => {
                    out.push('$');
                    out.push_str(tex);
                    out.push('$');
                }
                _ => out.push_str(words),
            }
        }
    }
    let mut text = String::new();
    append(&mut text, raw, config, 0);
    let mut name = String::with_capacity(text.len());
    let mut space = false;
    for c in text.chars() {
        if matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{fffc}' | '\u{2063}' | '\u{2064}') {
            continue;
        }
        if c != '\u{3000}' && c.is_whitespace() {
            space = !name.is_empty();
            continue;
        }
        if std::mem::take(&mut space) {
            name.push(' ');
        }
        name.push(c);
    }
    name.trim().into()
}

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
    if !img.decorative && v["decorative"] != true && img.alt.trim().is_empty() {
        let own = objects::text(&spec["caption"]).trim();
        if !own.is_empty() {
            img.alt = caption(own, doc.config());
        }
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
    let slice = &v["slice"];
    if v["fit"] == "slice" && slice.is_object() && size.0.is_some() && size.1.is_some() {
        img.bounds = b;
        // An upright picture is cut as the sheet shows it.
        let (shown, natural) = match upright {
            Some(map) => (map.bounds(b), (h, w)),
            None => (b, (w, h)),
        };
        let insets = ["top", "right", "bottom", "left"].map(|k| crate::style::dim(&slice[k], dpi, dpi, 0.));
        let edges = if slice["edges"] == "repeat" { Filling::Repeat } else { Filling::Stretch };
        let center = match slice["center"].as_str() {
            Some("repeat") => Filling::Repeat,
            Some("none") => Filling::Empty,
            _ => Filling::Stretch,
        };
        let cut = Cut { natural, insets, edges, center };
        img.decorative |= v["decorative"] == true;
        if img.decorative {
            img.alt = Arc::default();
        }
        let slices = cut.slices(&Image { bounds: shown, ..img.clone() });
        img.slices = Some(Arc::new(slices));
        return Some(img);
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
