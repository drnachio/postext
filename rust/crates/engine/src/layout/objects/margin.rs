//! A description set in the column of floats beside its figure or table.
//! Both settings are measured once. The placer chooses one, because the
//! room beside the figure depends on what already stands there.
use super::{Display, translated};
use crate::{
    Color, Composer, Point, Rect, Result,
    vdt::{Object, PlacedLine},
};
use std::sync::Arc;

type Background = Option<Arc<(Rect, Color)>>;

#[derive(Clone)]
struct Setting {
    object: Option<Arc<Object>>,
    lines: Arc<[PlacedLine]>,
    background: Background,
    depth: f64,
}

impl Setting {
    fn apply(&self, display: &mut Display) {
        display.object = self.object.clone();
        display.lines = self.lines.clone();
        display.caption_background = self.background.clone();
        display.depth = self.depth;
    }
}

pub(in crate::layout) struct Margin {
    /// The description under the body, in the measure of the text.
    under: Setting,
    /// The body alone.
    alone: Setting,
    /// The description from the head of its own band.
    lines: Vec<PlacedLine>,
    background: Background,
    /// Depth of the caption and the note.
    pub height: f64,
}

/// Where a description starts, from the corner of its figure.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::layout) struct Corner {
    pub x: f64,
    pub y: f64,
}

impl Margin {
    /// Keep `display` as measured and prepare the body without its words.
    /// `own` are the lines of the cells of a table.
    pub(super) fn new(
        worker: &mut Composer,
        display: &Display,
        legend: &super::legend::Legend,
        measure: f64,
        (object, own, depth): (Object, Vec<PlacedLine>, f64),
    ) -> Result<Option<Arc<Self>>> {
        let measured = legend.measure(worker, measure)?;
        let mut lines = vec![];
        let mut height = 0.;
        let slot = super::legend::Slot { x: 0., width: measure, beside: true };
        let background = legend.place(&measured, slot, None, &mut height, &mut lines);
        if height <= 0. {
            return Ok(None);
        }
        Ok(Some(Arc::new(Self {
            under: Setting {
                object: display.object.clone(),
                lines: display.lines.clone(),
                background: display.caption_background.clone(),
                depth: display.depth,
            },
            alone: Setting {
                object: Some(Arc::new(object)),
                lines: own.into(),
                background: None,
                depth: depth.max(0.01),
            },
            lines,
            background,
            height,
        })))
    }

    /// Distance from the head of the body to the description, which ends
    /// with the body at the foot of a column and starts with it elsewhere.
    pub fn top(&self, foot: bool) -> f64 {
        if foot { (self.alone.depth - self.height).max(0.) } else { 0. }
    }

    /// Set the description beside the body, or under it.
    pub fn set(self: &Arc<Self>, display: &mut Display, at: Option<Corner>) {
        let Some(at) = at else { return self.under.apply(display) };
        self.alone.apply(display);
        let by = Point::new(at.x, at.y);
        display.lines = self
            .alone
            .lines
            .iter()
            .cloned()
            .chain(self.lines.iter().cloned().map(|mut line| {
                line.bounds = line.bounds.translate(by);
                line
            }))
            .collect();
        display.caption_background = self.background.as_ref().map(|b| Arc::new((b.0.translate(by), b.1)));
    }
}

/// A picture narrower than its frame stands at the left edge.
pub(super) fn at_head(object: &Object) -> Object {
    match object {
        Object::Image(image) => translated(object, Point::new(-image.bounds.x, -image.bounds.y)),
        _ => object.clone(),
    }
}
