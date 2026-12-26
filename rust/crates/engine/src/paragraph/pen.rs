//! How the letters of a line are inked when they are not plain filled
//! shapes: an outline around them, or a row of dots along each stroke for a
//! child to trace. It is paint. The line keeps the widths it was measured at.
use super::Line;
use crate::{Color, FontLibrary, PathElement, Result, style::dim};
use serde_json::Value;
use std::sync::{Arc, OnceLock};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    /// Centred on the edges of the glyphs.
    Outline { width: f64, color: Color, hollow: bool },
    /// Distance between centres, and diameter.
    Dots { spacing: f64, size: f64 },
}

/// The dots of the letters of one colour, each a contour without length.
#[derive(Debug)]
pub(crate) struct Dotted {
    pub color: Color,
    pub path: Vec<PathElement>,
}

/// The pen of one line. The dots are traced when they are first painted.
#[derive(Debug)]
pub(crate) struct LetterPen {
    kind: Kind,
    traced: OnceLock<Vec<Dotted>>,
}
impl PartialEq for LetterPen {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind
    }
}

/// The pen that a style asks for, for the lines of its text.
#[derive(Clone, Copy)]
pub(crate) struct Penned(Kind);
impl Penned {
    /// From `stroke` and `dotted`. Dots win over an outline, and a text set
    /// down the column has none.
    pub fn read(v: &Value, dpi: f64, em: f64, ink: Color, vertical: bool) -> Option<Self> {
        if let Some(dots) = v.get("dotted").filter(|d| d.is_object() && !vertical) {
            let length = |key: &str, own: f64| {
                let v = dim(&dots[key], dpi, em, own);
                if v.is_finite() && v > 0. { v } else { own }
            };
            let size = length("size", 0.05 * em);
            return Some(Self(Kind::Dots { spacing: length("spacing", 0.1 * em).max(size), size }));
        }
        let stroke = v.get("stroke").filter(|s| s.is_object())?;
        let width = dim(&stroke["width"], dpi, em, 0.);
        let color = Color::read(&stroke["color"], ink);
        (width.is_finite() && width > 0.).then_some(Self(Kind::Outline {
            width,
            color,
            hollow: stroke["hollow"] == true,
        }))
    }
    pub fn set(self, line: &mut Arc<Line>) {
        Arc::make_mut(line).pen = Some(Arc::new(LetterPen { kind: self.0, traced: OnceLock::new() }));
    }
}

impl LetterPen {
    /// What the pass that paints the glyphs does with this pen.
    pub fn ink(&self) -> crate::LetterInk {
        match self.kind {
            Kind::Outline { width, color, hollow } => crate::LetterInk::Outline { color, width, hollow },
            Kind::Dots { .. } => crate::LetterInk::Hidden,
        }
    }
    /// The dots of the line, from its aligned origin, and their diameter.
    pub fn dots(&self, line: &Line, fonts: &FontLibrary) -> Result<Option<(&[Dotted], f64)>> {
        let Kind::Dots { spacing, size } = self.kind else { return Ok(None) };
        if self.traced.get().is_none() {
            // Two threads can trace it. Both arrive at the same dots.
            let _ = self.traced.set(crate::paint::dots::trace(line, fonts, spacing)?);
        }
        Ok(self.traced.get().map(|d| (&d[..], size)))
    }
}
