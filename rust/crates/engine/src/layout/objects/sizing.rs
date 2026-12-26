//! Scale the picture body independently from its caption and note.
//! The optional page limit and the frame ladder share the same origins.
use super::{Display, Frame, Object};
use crate::{Document, Point};
use std::sync::Arc;

const EPS: f64 = 0.01;

impl Display {
    pub(in crate::layout) fn picture_height(&self) -> Option<f64> {
        if matches!(self.frame, Some(Frame::Turn { .. } | Frame::Upright { .. })) {
            return None;
        }
        let Object::Image(img) = self.object.as_deref()? else { return None };
        Some(img.bounds.height)
    }

    pub(super) fn fit_picture_to_page(&mut self, doc: &Document, width: f64, mirror: bool, room: f64) {
        let Some(height) = self.picture_height() else { return };
        let available = room - (self.depth - height);
        if available > 0. && height > available + EPS {
            self.reduce_picture(doc, width, mirror, available / height);
        }
    }

    pub(in crate::layout) fn reduce_picture(&mut self, doc: &Document, measure: f64, mirror: bool, scale: f64) {
        let Some(Object::Image(img)) = self.object.as_mut().map(Arc::make_mut) else { return };
        let width = if let Some(Frame::Narrow { width, .. }) = self.frame { width } else { measure };
        let align = doc.resource(&img.id).and_then(|r| r.placement(doc, "align").as_str());
        let edge = match align {
            Some("center") => 0.5,
            None if matches!(self.frame, Some(Frame::Plate(_))) => 0.5,
            Some("right" | "end") => 1.,
            _ => 0.,
        };
        let edge = if mirror { 1. - edge } else { edge };
        let old = img.bounds;
        img.bounds.width *= scale;
        img.bounds.x = (width - img.bounds.width) * edge;
        img.bounds.height *= scale;
        if let Some(video) = &mut img.video {
            Arc::make_mut(video).fit(img.bounds);
        }
        let dy = img.bounds.height - old.height;
        self.shift_below(old, dy);
    }

    /// Keep the legend at its original type size when scaling a picture.
    pub(super) fn shift_below(&mut self, old: crate::Rect, dy: f64) {
        self.depth += dy;
        if let Some(bg) = self.caption_background.as_mut()
            && bg.0.y >= old.bottom() - EPS
        {
            Arc::make_mut(bg).0.y += dy;
        }
        // Keep all glyph, source and cluster data shared. Only the lines
        // below the resized picture acquire new physical origins.
        if self.lines.iter().any(|l| l.bounds.y >= old.bottom() - EPS) {
            for line in Arc::make_mut(&mut self.lines) {
                if line.bounds.y >= old.bottom() - EPS {
                    line.bounds = line.bounds.translate(Point::new(0., dy));
                }
            }
        }
    }

    /// Leave white over the figure and its words.
    pub(in crate::layout) fn shift(&mut self, dy: f64) {
        let by = Point::new(0., dy);
        self.depth += dy;
        if let Some(object) = &mut self.object {
            *object = Arc::new(super::translated(object, by));
        }
        if let Some(bg) = self.caption_background.as_mut() {
            Arc::make_mut(bg).0.y += dy;
        }
        for line in Arc::make_mut(&mut self.lines) {
            line.bounds = line.bounds.translate(by);
        }
    }
}
