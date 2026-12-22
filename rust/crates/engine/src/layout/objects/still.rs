//! Measure ordinary illustrations independently of their final frame.
//! The caller decides when a trial fits the remaining flow space.
use super::{
    Image,
    legend::{Legend, Measured, Slot},
    safe::Safe,
};
use crate::{Composer, Rect, Result, project::Placement};
use serde_json::Value;

const EPS: f64 = 0.01;

#[derive(Clone, Copy)]
pub(super) struct Measure {
    width: f64,
    edge: f64,
    body: bool,
    beside: Option<Slot>,
    safe: Option<Safe>,
    page: Option<f64>,
    natural: Rect,
    maximum: f64,
}

impl Measure {
    pub fn new(
        image: &Image,
        spec: &Value,
        placement: Placement<'_>,
        width: f64,
        gutter: f64,
        page: Option<f64>,
        inside: Option<f64>,
    ) -> Self {
        let align = placement.get("align").as_str();
        let beside = inside.and_then(|body| {
            let text = width - body - gutter;
            (text >= width * 0.2).then_some(Slot {
                x: if matches!(align, Some("right" | "end")) { 0. } else { body + gutter },
                width: text,
                beside: true,
            })
        });
        let edge = match align {
            Some("right" | "end") => 1.,
            Some("center") if beside.is_none() => 0.5,
            _ => 0.,
        };
        let maximum = if beside.is_some() { inside.unwrap_or(width) } else { width };
        Self {
            width,
            edge,
            beside,
            maximum,
            safe: Safe::new(image, spec),
            page,
            body: beside.is_none() && placement.get("captionMeasure") == "body",
            natural: image.bounds,
        }
    }

    fn picture(self, cap: f64, legend: f64) -> Rect {
        let mut width = cap.min(self.maximum).min(self.natural.width);
        let mut height = if width == self.natural.width {
            self.natural.height
        } else {
            width * (self.natural.height / self.natural.width)
        };
        let room = self.page.map(|h| if self.beside.is_some() { h } else { h - legend });
        if let Some(room) = room.filter(|r| *r > 0. && height > *r + EPS) {
            if let Some(safe) = self.safe {
                height = room.max(safe.min_height(width));
            }
            if height > room + EPS {
                width *= room / height;
                height = room;
            }
        }
        Rect::new((self.width - width) * self.edge, 0., width, height)
    }

    pub fn measure(self, worker: &mut Composer, legend: &Legend, cap: f64) -> Result<(Rect, Slot, Measured)> {
        let mut slot = self.beside.unwrap_or(Slot::full(self.width));
        let mut measured = legend.measure(worker, slot.width)?;
        let mut picture = self.picture(cap, measured.depth);
        // A body-width legend can wrap again after a resize. The original
        // builder follows the width down for at most three retries.
        if self.body {
            for _ in 0..3 {
                if picture.width >= slot.width - 0.5 {
                    break;
                }
                slot = Slot { x: picture.x, width: picture.width, beside: false };
                measured = legend.measure(worker, slot.width)?;
                picture = self.picture(cap, measured.depth);
            }
        }
        Ok((picture, slot, measured))
    }

    pub fn set_picture(self, img: &mut Image, body: Rect) {
        img.bounds = body;
        if let Some(safe) = self.safe {
            img.crop = safe.source(body);
        }
    }
}
