//! What a box draws besides its text and frame: its icon, the marker
//! beside it and the band of its design.
use super::{HeadingContent, HeadingElement, Image, PlacedLine, RunningBox};
use crate::{Point, Rect, paint::FramePaths};
use std::sync::Arc;

/// Drawings of a [super::Callout] in paint order. None of them is part of
/// the reading order. A design that prints the text of the box itself is
/// read by [Self::printed].
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CalloutArt {
    /// Icon, marker, rule and design elements. Text ranges index [Self::lines].
    pub elements: Arc<[HeadingElement]>,
    /// Lines of the text elements.
    pub lines: Arc<[PlacedLine]>,
    /// Paragraphs of the box that its design prints, one a line. They have
    /// no fragments of their own.
    pub printed: Arc<str>,
}

impl CalloutArt {
    /// Every picture drawn on the box.
    pub fn images(&self) -> impl Iterator<Item = &Image> {
        self.elements.iter().filter_map(|e| match &e.content {
            HeadingContent::Image(img) => Some(img.as_ref()),
            _ => None,
        })
    }

    /// Union of all drawings with the frame of the box.
    pub fn paint_bounds(&self, frame: Rect) -> Rect {
        let marks = self.elements.iter().map(|e| e.bounds);
        marks.chain(self.lines.iter().map(PlacedLine::paint_bounds)).fold(frame, Rect::union)
    }
}

impl RunningBox {
    fn moved(&self, bounds: Rect) -> Self {
        let paths = FramePaths::new(bounds, self.radius, self.border, self.fill, self.stroke);
        Self { paths, ..self.clone() }
    }
}

/// Move drawings from where they were measured to their place on a sheet.
pub(crate) fn place(
    from: &[HeadingElement],
    lines: &[PlacedLine],
    by: Point,
    out: &mut (Vec<HeadingElement>, Vec<PlacedLine>),
) {
    let first = out.1.len();
    out.1.extend(lines.iter().map(|l| l.relocated(l.bounds.translate(by))));
    out.0.extend(from.iter().map(|e| {
        let mut e = e.clone();
        e.bounds = e.bounds.translate(by);
        if let Some(effect) = &mut e.effect {
            *effect = Arc::new(effect.transformed(crate::Transform::translation(by)));
        }
        match &mut e.content {
            HeadingContent::Text { lines, panel, .. } => {
                *lines = lines.start + first..lines.end + first;
                *panel = panel.as_deref().map(|p| Arc::new(p.moved(e.bounds)));
            }
            HeadingContent::Box(panel) => *panel = Arc::new(panel.moved(e.bounds)),
            HeadingContent::Image(img) => {
                let img = Arc::make_mut(img);
                img.bounds = img.bounds.translate(by);
            }
            HeadingContent::Drawing(shapes) => {
                let by = crate::Transform::translation(by);
                *shapes = shapes.iter().map(|s| s.transformed(by)).collect();
            }
            HeadingContent::Rule(_) => (),
        }
        e
    }));
}
