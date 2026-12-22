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
        let mut picture = self.picture(cap, measured.depths.total(0.));
        // A body-width legend can wrap again after a resize. The original
        // builder follows the width down for at most three retries.
        if self.body {
            for _ in 0..3 {
                if picture.width >= slot.width - 0.5 {
                    break;
                }
                slot = Slot { x: picture.x, width: picture.width, beside: false };
                measured = legend.measure(worker, slot.width)?;
                picture = self.picture(cap, measured.depths.total(0.));
            }
        }
        Ok((picture, slot, measured))
    }

    pub fn set_picture(self, img: &mut Image, body: Rect) {
        img.bounds = body;
        if let Some(video) = &mut img.video {
            Arc::make_mut(video).fit(body);
        }
        if let Some(safe) = self.safe {
            img.crop = safe.source(body);
        }
    }
}

// Only ordinary pictures with a local fit or a protected crop retain this.
// A body-width legend needs its own text and fonts during a local trial.
// All other paths reuse the existing measured lines.
use super::Display;
use crate::{FontLibrary, Languages, vdt::Object};
use std::sync::Arc;

struct Variable {
    legend: Legend,
    fonts: FontLibrary,
    languages: Languages,
}

pub(in crate::layout) struct PictureFit {
    sizing: Measure,
    side_depth: f64,
    depths: super::legend::Depths,
    variable: Option<Box<Variable>>,
}

impl Measure {
    pub fn retain(
        self,
        legend: Legend,
        measured: &Measured,
        worker: &mut Composer,
        display: &Display,
    ) -> Option<Arc<PictureFit>> {
        if self.safe.is_none() && (self.page.is_none() || display.floating.is_some()) {
            return None;
        }
        let side_depth = if self.beside.is_some() {
            let bottom = display.caption_background.as_deref().map_or(0., |b| b.0.bottom());
            display.lines.iter().map(|l| l.bounds.bottom()).fold(bottom, f64::max)
        } else {
            0.
        };
        let variable = (display.floating.is_none() && self.page.is_some() && self.body).then(|| {
            Box::new(Variable { legend, fonts: worker.fonts().clone(), languages: worker.languages().clone() })
        });
        Some(Arc::new(PictureFit { sizing: self, side_depth, depths: measured.depths, variable }))
    }
}

impl PictureFit {
    pub(in crate::layout) fn flexible(&self) -> bool {
        self.sizing.safe.is_some()
    }

    /// The caller offers spare rows after placement. Grow at the
    /// resolved width and derive the crop from the authored window,
    /// never from a previous trial's narrower source.
    pub(in crate::layout) fn grow(&self, original: &Display, spare: f64, pitch: f64) -> Option<(Display, f64)> {
        let safe = self.sizing.safe?;
        let Object::Image(img) = original.object.as_deref()? else { return None };
        let body = img.bounds;
        let mut limit = safe.max_height(body.width);
        if let Some(page) = self.sizing.page {
            let other = if self.sizing.beside.is_some() { 0. } else { original.depth - body.height };
            limit = limit.min(page - other);
        }
        let room = limit - body.height;
        if pitch <= 0. || room < pitch - EPS || spare < pitch - EPS {
            return None;
        }
        let rows = ((room / pitch + EPS).floor()).min(((spare + EPS) / pitch).floor());
        if rows < 1. {
            return None;
        }
        let delta = rows * pitch;
        let changed = self.resized(original, Rect { height: (body.height + delta).min(limit), ..body });
        Some((changed, delta))
    }

    /// Keep a safe area visible at full width first. The ordinary inline
    /// lever then has three attempts and a half-width floor. Every attempt
    /// starts with the original object, even on a second balance pass.
    pub(in crate::layout) fn trial(&self, original: &Display, room: f64) -> Result<Option<Display>> {
        let Some(Object::Image(img)) = original.object.as_deref() else { return Ok(None) };
        let original_body = img.bounds;
        let sizing = self.sizing;
        let mut rest = original.depth - original_body.height;
        let available = room - rest;
        if available <= 0. || original_body.height <= 0. || room + EPS < self.side_depth {
            return Ok(None);
        }
        if let Some(safe) = sizing.safe {
            let min = safe.min_height(original_body.width);
            if available + EPS >= min {
                let body = Rect { height: available.max(min), ..original_body };
                return Ok(Some(self.resized(original, body)));
            }
        }
        if sizing.page.is_none() {
            return Ok(None);
        }
        let mut worker =
            self.variable.as_deref().map(|v| Composer::with_languages(v.fonts.clone(), v.languages.clone()));
        let mut body = original_body;
        for _ in 0..3 {
            let scale = (room - rest) / body.height;
            if scale <= 0. {
                break;
            }
            let width = body.width * scale.min(0.99);
            if width < original_body.width * 0.5 {
                break;
            }
            let candidate = if let (Some(variable), Some(worker)) = (self.variable.as_deref(), worker.as_mut()) {
                let (picture, slot, measured) = sizing.measure(worker, &variable.legend, width)?;
                body = picture;
                let mut changed = original.clone();
                let mut lines = vec![];
                let mut image = img.clone();
                sizing.set_picture(&mut image, picture);
                let mut object = Object::Image(image);
                changed.depth = picture.height;
                changed.caption_background =
                    variable.legend.place(&measured, slot, Some(&mut object), &mut changed.depth, &mut lines);
                changed.lines = lines.into();
                changed.object = Some(Arc::new(object));
                changed
            } else {
                body = Rect { y: original_body.y, ..sizing.picture(width, rest) };
                self.resized(original, body)
            };
            if candidate.depth <= room + EPS {
                return Ok(Some(candidate));
            }
            rest = candidate.depth - body.height;
        }
        Ok(None)
    }

    fn resized(&self, original: &Display, body: Rect) -> Display {
        let mut next = original.clone();
        let Some(Object::Image(img)) = next.object.as_mut().map(Arc::make_mut) else {
            return next;
        };
        let old = img.bounds;
        self.sizing.set_picture(img, body);
        if self.sizing.beside.is_some() {
            next.depth = body.height.max(self.side_depth);
        } else {
            next.shift_below(old, body.height - old.height);
            next.depth = self.depths.total(body.height);
        }
        next
    }
}
