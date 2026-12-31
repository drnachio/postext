//! Fit the labels in a drawing returned by a notation host.
use super::{EngravedSystem, flatten, text::Faces};
use crate::FontLibrary;
use std::sync::Arc;

/// Resolve the geometry and type of one engraved system at a time.
///
/// The host owns the notation toolkit. This renderer accepts Verovio's
/// drawing of a single system, resolves its local outlines and measures
/// the words in the fonts of the application or document. Keep it across
/// the systems of a score to reuse font and shaping caches.
pub struct ScoreRenderer<'a> {
    faces: Faces<'a>,
}

/// A score system after positioning the outlines and fitting its labels.
pub struct DrawnSystem {
    drawing: flatten::System,
    width: f64,
    family: Arc<str>,
    left: f64,
}

impl<'a> ScoreRenderer<'a> {
    /// Use the same faces as the text that surrounds the score.
    pub fn new(fonts: &'a FontLibrary) -> Self {
        Self { faces: Faces::new(fonts) }
    }

    /// Read one system at the given width in layout pixels. Only bar
    /// numbers already present in the drawing can be shown. An unreadable
    /// drawing or a nonpositive or nonfinite width returns `None`.
    pub fn draw(&mut self, svg: &str, width: f64, family: &str, numbered: bool) -> Option<DrawnSystem> {
        if width <= 0. || !width.is_finite() {
            return None;
        }
        let mut drawing = flatten::read(svg, width, numbered)?;
        drawing.set(&mut self.faces, family);
        let left = drawing.left(&mut self.faces, family);
        Some(DrawnSystem { drawing, width, family: family.into(), left })
    }
}

impl DrawnSystem {
    /// Leftmost extent in layout pixels, capped at zero. A negative
    /// value lets the host indent the staves to include a brace or label.
    pub fn left(&self) -> f64 {
        self.left
    }

    /// Painted items in `ScoreSystem.items` order for hosts that draw
    /// individual paths and words. Retains the unrounded label positions.
    pub fn items(&self) -> serde_json::Value {
        self.drawing.items()
    }

    /// Finish the standalone, current-colour SVG for the document.
    pub fn into_system(self) -> EngravedSystem {
        EngravedSystem {
            width: self.width,
            height: self.drawing.height,
            svg: self.drawing.svg(self.width, &self.family).into(),
        }
    }
}
