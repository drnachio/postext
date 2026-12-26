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

/// How far a floating picture may be reduced to the room of its slot.
#[derive(Clone, Copy)]
pub(in crate::layout) struct Shrink {
    /// It may share any slot. Otherwise only a page of its own reduces it.
    pub any: bool,
    least: f64,
}

impl Shrink {
    pub fn new(placement: Placement<'_>, layout: &Value) -> Option<Self> {
        let shared = &layout["floatShrink"];
        let mode = [placement.get("shrink"), &shared["mode"]]
            .into_iter()
            .find_map(|v| v.as_str().filter(|m| matches!(*m, "never" | "page" | "slot")))?;
        let least = [placement.get("minScale"), &shared["minScale"]]
            .into_iter()
            .find_map(|v| v.as_f64().filter(|n| *n > 0. && *n <= 1.));
        (mode != "never").then(|| Self { any: mode == "slot", least: least.unwrap_or(0.7) })
    }
}

#[derive(Clone, Copy)]
pub(super) struct Measure {
    width: f64,
    edge: f64,
    body: bool,
    beside: Option<Slot>,
    safe: Option<Safe>,
    page: Option<f64>,
    /// It may be set smaller to stay in what is left of a column.
    pub inline: bool,
    natural: Rect,
    maximum: f64,
    /// The tallest picture that a slot holds, and its least scale.
    limit: Option<(f64, f64)>,
}

impl Measure {
    pub fn new(
        image: &Image,
        spec: &Value,
        placement: Placement<'_>,
        (width, sheet): (f64, &crate::PageStyle),
        page: Option<f64>,
        inside: Option<f64>,
    ) -> Self {
        let align = placement.get("align").as_str();
        // Its sides are those of the flow, which a page read from the right
        // reverses.
        let last = matches!(align, Some("right" | "end")) != sheet.mirrored_flow;
        let beside = inside.and_then(|body| {
            let text = width - body - sheet.gutter;
            let x = if last { 0. } else { body + sheet.gutter };
            (text >= width * 0.2).then_some(Slot { x, width: text, beside: true })
        });
        let edge = match align {
            Some("center") if beside.is_none() => 0.5,
            _ if last => 1.,
            _ => 0.,
        };
        let maximum = if beside.is_some() { inside.unwrap_or(width) } else { width };
        // A drawing set in its own size may stand out of its column.
        let maximum = if image.diagram.is_some() { maximum.max(image.bounds.width) } else { maximum };
        Self {
            width,
            edge,
            beside,
            maximum,
            safe: Safe::new(image, spec),
            page,
            inline: page.is_some(),
            body: beside.is_none() && placement.get("captionMeasure") == "body",
            natural: image.bounds,
            limit: None,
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
        if let Some((cap, least)) = self.limit.filter(|l| height > l.0 + EPS) {
            // The parts outside the safe area go first.
            if let Some(safe) = self.safe {
                height = cap.max(safe.min_height(width));
            }
            if height > cap + EPS {
                let scale = least.max(cap / height);
                width *= scale;
                height *= scale;
            }
        }
        Rect::new((self.width - width).max(0.) * self.edge, 0., width, height)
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
    shrink: Option<Shrink>,
}

impl Measure {
    pub fn retain(
        self,
        legend: Legend,
        measured: &Measured,
        worker: &mut Composer,
        display: &Display,
        shrink: Option<Shrink>,
    ) -> Option<Arc<PictureFit>> {
        let shrink = shrink.filter(|_| display.floating.is_some());
        if shrink.is_none() && self.safe.is_none() && (!self.inline || display.floating.is_some()) {
            return None;
        }
        let side_depth = if self.beside.is_some() {
            let bottom = display.caption_background.as_deref().map_or(0., |b| b.0.bottom());
            display.lines.iter().map(|l| l.bounds.bottom()).fold(bottom, f64::max)
        } else {
            0.
        };
        let variable = (self.body && (shrink.is_some() || display.floating.is_none() && self.inline)).then(|| {
            Box::new(Variable { legend, fonts: worker.fonts().clone(), languages: worker.languages().clone() })
        });
        Some(Arc::new(PictureFit { sizing: self, side_depth, depths: measured.depths, variable, shrink }))
    }
}

impl PictureFit {
    pub(in crate::layout) fn flexible(&self) -> bool {
        self.sizing.safe.is_some()
    }

    pub(in crate::layout) fn shrink(&self) -> Option<Shrink> {
        self.shrink
    }

    /// Reduce a floating picture until `excess` finds nothing left over.
    /// Its words can take another height at another width, so the cap is
    /// refined a few times. The second value tells whether it fits.
    pub(in crate::layout) fn shrunk(
        &self,
        original: &Display,
        excess: impl Fn(&Display) -> f64,
    ) -> Result<Option<(Display, bool)>> {
        let Some(shrink) = self.shrink else { return Ok(None) };
        let mut worker =
            self.variable.as_deref().map(|v| Composer::with_languages(v.fonts.clone(), v.languages.clone()));
        let mut found: Option<Display> = None;
        let mut cap = f64::INFINITY;
        for _ in 0..4 {
            let now = found.as_ref().unwrap_or(original);
            let Some(Object::Image(img)) = now.object.as_deref() else { return Ok(None) };
            let over = excess(now);
            let next = (img.bounds.height - over).max(0.);
            if over <= EPS || next >= cap - EPS {
                break;
            }
            cap = next;
            let sizing = Measure { limit: Some((cap, shrink.least)), ..self.sizing };
            let (candidate, body) = self.set_at(original, sizing, sizing.width, 0., worker.as_mut())?;
            let least = body.height > cap + EPS;
            found = Some(candidate);
            if least {
                break;
            }
        }
        Ok(found.map(|mut d| {
            let fits = excess(&d) <= EPS;
            // Nothing makes it grow again past the room it was given.
            d.picture_fit = None;
            let width = |d: &Display| match d.object.as_deref() {
                Some(Object::Image(img)) => img.bounds.width,
                _ => 0.,
            };
            d.adjust.scale = Some(width(&d) / width(original)).filter(|k| *k < 1. - 1e-6);
            d.adjust.whole = Some(Arc::new(original.clone()));
            (d, fits)
        }))
    }

    fn set_at(
        &self,
        original: &Display,
        sizing: Measure,
        width: f64,
        rest: f64,
        worker: Option<&mut Composer>,
    ) -> Result<(Display, Rect)> {
        let Some(Object::Image(img)) = original.object.as_deref() else { unreachable!("a picture") };
        let (Some(variable), Some(worker)) = (self.variable.as_deref(), worker) else {
            let body = Rect { y: img.bounds.y, ..sizing.picture(width, rest) };
            return Ok((self.resized(original, body), body));
        };
        let (picture, slot, measured) = sizing.measure(worker, &variable.legend, width)?;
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
        Ok((changed, picture))
    }

    /// The heights between which the safe area lets a picture be cropped.
    fn range(&self, original: &Display) -> Option<(Rect, f64, f64)> {
        let safe = self.sizing.safe?;
        let Object::Image(img) = original.object.as_deref()? else { return None };
        let body = img.bounds;
        let least = safe.min_height(body.width);
        let mut most = safe.max_height(body.width);
        if let Some(page) = self.sizing.page {
            let other = if self.sizing.beside.is_some() { 0. } else { original.depth - body.height };
            most = most.min(page - other).max(least);
        }
        Some((body, least, most))
    }

    /// What a crop can take from its height.
    pub(in crate::layout) fn slack(&self, original: &Display) -> Option<f64> {
        let (body, least, _) = self.range(original)?;
        Some(body.height - least).filter(|v| *v > 0.5)
    }

    /// The picture as wide as it is, taller or shorter by `delta` as far
    /// as its safe area allows.
    pub(in crate::layout) fn cropped(&self, original: &Display, delta: f64, row: bool) -> Option<Display> {
        let (body, least, most) = self.range(original)?;
        let delta = delta.clamp((least - body.height).min(0.), (most - body.height).max(0.));
        if delta.abs() < 0.5 {
            return None;
        }
        let mut d = self.resized(original, Rect { height: body.height + delta, ..body });
        d.adjust.crop = Some((delta.abs() / body.height, row));
        d.adjust.whole = Some(Arc::new(original.clone()));
        Some(d)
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
        let mut changed = self.resized(original, Rect { height: (body.height + delta).min(limit), ..body });
        // What a crop took comes back first. The picture stays as it is now.
        if let (Some((_, row)), Some(whole)) = (changed.adjust.crop, changed.adjust.whole.take())
            && let (Some(now), Some(was)) = (changed.picture_height(), whole.picture_height())
        {
            changed.adjust.crop = (now < was - 0.5 || row && now > was + 0.5).then(|| ((now - was).abs() / was, row));
        }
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
            let (candidate, picture) = self.set_at(original, sizing, width, rest, worker.as_mut())?;
            body = picture;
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
