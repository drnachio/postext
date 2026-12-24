//! Fit inside a grid band first. Extend an edge plate only after its
//! physical page and the mirrored text margins are known.
use super::legend::{Legend, Measured, Slot};
use super::{Display, Image, Object, crop_rect, value};
use crate::{Color, Composer, Document, Fragment, PageStyle, PlateArea, Rect, Resource, Result};
use std::sync::Arc;

/// Words as wide as the picture of the plate, for `captionMeasure: 'body'`.
/// At another width they can take another height, so the width is followed
/// down a few times. They keep the side that the figure names, as below any
/// other picture, although a plate without a side stands in the middle.
pub(super) fn narrowed(
    worker: &mut Composer,
    legend: &Legend,
    body: Rect,
    (width, band): (f64, f64),
    edge: f64,
    first: Measured,
) -> Result<(Slot, Measured)> {
    let (mut slot, mut words) = (Slot::full(width), first);
    for _ in 0..3 {
        let room = (band - words.depths.total(0.)).max(1.);
        let picture = body.width * (width / body.width).min(room / body.height);
        if picture.is_nan() || picture >= slot.width - 0.5 {
            break;
        }
        slot = Slot { x: (width - picture) * edge, width: picture, beside: false };
        words = legend.measure(worker, picture)?;
    }
    Ok((slot, words))
}

impl Display {
    pub(super) fn fit_plate(&mut self, doc: &Document, width: f64, band: f64, mirror: bool) {
        let Some(Object::Image(img)) = self.object.as_deref() else { return };
        let body = img.bounds;
        let room = (band - (self.depth - body.height)).max(1.);
        if body.width > 0. && body.height > 0. {
            self.reduce_picture(doc, width, mirror, (width / body.width).min(room / body.height));
        }
        // A wide landscape image still owns its entire band. An overlong
        // caption retains its real depth so the overflow remains visible.
        self.depth = self.depth.max(band);
        if mirror {
            // The caption is measured in flow coordinates. Its glyphs
            // keep their own bidi order inside the mirrored origin.
            for line in Arc::make_mut(&mut self.lines) {
                line.bounds.x = width - line.bounds.right();
            }
        }
    }
}

impl Image {
    /// Recover the ratio to the originally fitted image from the two
    /// fractional sources without loading the asset or copying the VDT.
    pub(crate) fn plate_scale(&self, resource: &Resource, width: f64, styles: &crate::Styles) -> f64 {
        let dpi = styles.page.dpi;
        let spec = resource.metadata();
        let file = spec["file"].as_str();
        let movie = spec["kind"] == "video" || file.and_then(crate::project::video_format).is_some();
        let authored = if movie && !spec["video"]["poster"].is_object() && self.file.is_none() {
            // A posterless movie can have an edge fit but no authored picture crop.
            1.
        } else {
            crop_rect(&spec["crop"]).map_or(1., |r| r.width)
        };
        let bitmap = &spec["bitmap"];
        let initial = if !movie
            && (bitmap.is_object()
                || (spec["kind"] != "svg"
                    && file
                        .is_some_and(|s| !s.rsplit_once('.').is_some_and(|(_, ext)| ext.eq_ignore_ascii_case("svg")))))
        {
            let media = if bitmap.is_object() { bitmap } else { spec };
            let Some((w, _)) = self.intrinsic.filter(|(w, h)| *w > 0 && *h > 0) else {
                return self.destination().width * authored / width;
            };
            let w = value(&media["width"], f64::from(w));
            let dpi0 = crate::project::resolution::layout_resolution(
                media,
                &styles.settings["layout"]["bitmapResolution"],
                dpi,
            );
            (w * authored * (dpi / dpi0)).min(width)
        } else {
            width
        };
        self.destination().width * authored / initial
    }
}

impl Fragment {
    pub(in crate::layout) fn spread_plate(&mut self, area: PlateArea, page: &PageStyle, index: usize) {
        let edge = match area {
            PlateArea::Content => return,
            PlateArea::Trim => page.trim(),
            PlateArea::Bleed => page.bleed(),
        };
        let Some(Object::Image(img)) = self.object.as_mut().map(Arc::make_mut) else { return };
        let b = img.bounds;
        if b.width <= 0. || b.height <= 0. {
            return;
        }
        let k = (edge.width / b.width).max(edge.height / b.height);
        let w = edge.width / (b.width * k);
        let h = edge.height / (b.height * k);
        img.crop = Some(super::crop(img.crop, Rect::new((1. - w) / 2., (1. - h) / 2., w, h)));
        img.bounds = edge;
        if let Some(video) = &mut img.video {
            Arc::make_mut(video).fit(img.bounds);
        }

        if self.lines.is_empty() {
            return;
        }
        let content = page.content_area(index);
        let foot = content.bottom();
        let last = self.lines.iter().map(|l| l.bounds.bottom()).fold(f64::NEG_INFINITY, f64::max);
        let dy = (foot - last).max(0.);
        if dy > 0. {
            for line in Arc::make_mut(&mut self.lines) {
                line.bounds.y += dy;
            }
        }
        if let Some(bg) = &mut self.caption_background {
            Arc::make_mut(bg).0.y += dy;
        } else {
            let pad = 2. * page.dpi / 25.4;
            let top = self.lines.iter().map(|l| l.bounds.y).fold(f64::INFINITY, f64::min) - pad;
            let band = Rect::new(content.x - pad, top, content.width + 2. * pad, foot + pad - top);
            let paper = if page.background.a == 0 { Color::WHITE } else { page.background };
            self.caption_background = Some(Arc::new((band, paper)));
        }
    }
}
