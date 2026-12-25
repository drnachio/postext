//! A poster supplies the visible aspect, independent of bitmap print resolution.
//! Never send the playback file or its dimensions to the image decoder.
use super::{Image, Rect, Value, crop_rect, text, value};
use std::sync::Arc;

impl Image {
    pub(crate) fn video_poster(id: &str, spec: &Value, width: f64) -> (Image, f64) {
        let movie = &spec["video"];
        let still = &movie["poster"];
        let crop = if still.is_object() { crop_rect(&spec["crop"]) } else { None };
        let dimension = |key: &str| {
            let v = &still[key];
            value(if v.is_null() { &movie[key] } else { v }, 0.)
        };
        let w = dimension("width") * crop.map_or(1., |r| r.width);
        let h = dimension("height") * crop.map_or(1., |r| r.height);
        let height = width * if w > 0. && h > 0. { h / w } else { 9. / 16. };
        let pixels = (value(&still["width"], 0.), value(&still["height"], 0.));
        let image = Image {
            id: id.into(),
            file: still["fileId"].as_str().filter(|s| !s.is_empty()).map(Arc::from),
            svg: None,
            bounds: Rect::new(0., 0., width, height),
            alt: text(spec.get("alt").unwrap_or(&spec["altText"])).into(),
            decorative: spec["decorative"] == true,
            crop,
            video: None,
            diagram: None,
            slices: None,
            labels: None,
            tint: None,
            intrinsic: (pixels.0 > 0. && pixels.1 > 0.).then(|| (pixels.0.round() as u32, pixels.1.round() as u32)),
        };
        (image, height)
    }
}
