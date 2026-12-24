//! The round corners of a table.
use super::{Table, TableRules};
use crate::{
    Point, Rect, Transform,
    paint::{
        Join, PathElement, Pen, Shape, Winding,
        boxes::{Outline, Radii},
        outline::transformed,
    },
};
use std::sync::Arc;

/// Outline of a table with round corners. The fills of its cells are cut at
/// the line of the frame and its inner rules at the outer edge of that line.
#[derive(Clone, Debug, PartialEq)]
pub struct TableFrame {
    /// Radius of the top left, top right, bottom right and bottom left
    /// corners, zero where a cut table goes on.
    pub radii: [f64; 4],
    /// The middle of the frame's line.
    pub line: Arc<[PathElement]>,
    /// Its outer edge.
    pub edge: Arc<[PathElement]>,
}

impl TableFrame {
    pub(crate) fn new(bounds: Rect, radii: Radii, stroke: f64) -> Option<Self> {
        if !radii.iter().any(|&r| r > 0.) {
            return None;
        }
        let half = stroke / 2.;
        let grown = radii.map(|r| if r > 0. { r + half } else { 0. });
        let path = |r, radii| Outline::new(r, radii, None).path([0.; 4]).into();
        Some(Self { radii, line: path(bounds, radii), edge: path(bounds.expand(half), grown) })
    }
    pub(crate) fn translated(&self, delta: Point) -> Self {
        let to = |path: &[PathElement]| transformed(path, Transform::translation(delta)).into();
        Self { radii: self.radii, line: to(&self.line), edge: to(&self.edge) }
    }
}

impl Table {
    /// The round line that goes about the table, when it has one.
    pub(crate) fn frame_line(&self) -> Option<Shape> {
        let frame = self.frame.as_ref()?;
        let drawn =
            matches!(self.rules, TableRules::Grid | TableRules::Outer) && self.stroke_width > 0. && self.stroke.a != 0;
        drawn.then(|| Shape {
            path: frame.line.clone(),
            fill: None,
            winding: Winding::NonZero,
            pen: Some(Pen {
                color: self.stroke,
                width: self.stroke_width,
                dash: Arc::default(),
                cap: Default::default(),
                join: Join::Miter,
            }),
            opacity: 1.,
            blend: Default::default(),
        })
    }

    /// The radii of the corners of the table that the area `r` reaches.
    pub(crate) fn corner_radii(&self, r: Rect) -> Radii {
        let Some(frame) = &self.frame else { return [0.; 4] };
        let near = |a: f64, b: f64| (a - b).abs() <= 0.75;
        let b = self.bounds;
        let (left, right) = (near(r.x, b.x), near(r.right(), b.right()));
        let (top, foot) = (near(r.y, b.y), near(r.bottom(), b.bottom()));
        let at = [top && left, top && right, foot && right, foot && left];
        [0, 1, 2, 3].map(|i| if at[i] { frame.radii[i] } else { 0. })
    }
}
