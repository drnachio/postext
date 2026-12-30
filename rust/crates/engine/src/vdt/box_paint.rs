//! The ink of a box, whatever it belongs to.
use crate::{
    Color, PathElement, Point, Rect, Transform,
    paint::{
        FramePaths, Ink, Shape,
        boxes::{Borders, Outline, Radii},
    },
};
use std::sync::Arc;

/// Background and border of a box. The border is drawn inside its edges.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxPaint {
    /// Background ink, possibly transparent. The first colour of a gradient.
    pub fill: Color,
    /// Outline ink. The first one when the sides differ.
    pub stroke: Color,
    /// Inside border thickness in layout units. The widest of the sides.
    pub border: f64,
    /// Radius clamped to half the smaller side. The largest of the corners.
    pub radius: f64,
    /// What is drawn when a rectangle with one radius, one border and one
    /// background is not enough. Empty otherwise.
    pub shapes: Arc<[Shape]>,
    /// The shapes only add a gradient to that rectangle.
    pub(crate) even: bool,
    pub(crate) paths: FramePaths,
    /// What its settings ask for, on the axes of the page.
    pub(crate) form: Option<Arc<Form>>,
}

/// The settings of a box before they become ink.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Form {
    /// Distinguish an authored zero opacity from an absent background.
    pub explicit_clear: bool,
    pub fill: Color,
    pub radii: Radii,
    pub borders: Borders,
    /// How many of its first shapes are backgrounds.
    pub grounds: usize,
    /// A tab is part of its outline.
    pub joined: bool,
    /// The box whose corners cut it, from its own corner.
    pub clip: Option<Rect>,
}

use crate::paint::{Cap, Join, Pen, Winding, outline};

impl BoxPaint {
    /// A rectangle with the same radius and border all round. A border that
    /// leaves no room fills it.
    pub(crate) fn even(bounds: Rect, fill: Color, (stroke, border): (Color, f64), radius: f64) -> Self {
        let least = bounds.width.min(bounds.height);
        let border = if stroke.a == 0 { 0. } else { border };
        let (fill, border) = if border > 0. && border >= least { (stroke, 0.) } else { (fill, border) };
        let radius = radius.min(least * 0.5).max(0.);
        let paths = FramePaths::new(bounds, radius, border, fill, stroke);
        let mut paint = Self { fill, stroke, border, radius, shapes: Arc::default(), even: true, paths, form: None };
        // The middle of a border thicker than twice the radius has no round
        // corner, but its outer edge does.
        if radius > 0. && radius <= border * 0.5 {
            let ink = (fill.a != 0).then_some(Ink::Solid(fill));
            paint.shapes = Outline::new(bounds, [radius; 4], None).shapes(|_| ink, [paint.line(); 4]).into();
        }
        paint
    }
    /// A square box without a border.
    pub(crate) fn solid(fill: Color) -> Self {
        let (shapes, paths) = Default::default();
        Self { fill, stroke: Color::CLEAR, border: 0., radius: 0., shapes, even: true, paths, form: None }
    }
    /// The border, when it leaves ink on every side alike.
    pub fn line(&self) -> Option<(Color, f64)> {
        (self.stroke.a != 0 && self.border > 0.).then_some((self.stroke, self.border))
    }
    /// Whether it is a rounded rectangle with the same border all round,
    /// apart from its gradient.
    pub fn uniform(&self) -> bool {
        self.even
    }
    /// The outer edge as a path. It is empty for a plain rectangle.
    pub fn contour(&self, bounds: Rect) -> Arc<[PathElement]> {
        match self.shapes.first() {
            Some(shape) => shape.path.clone(),
            None => crate::paint::rounded(bounds, self.radius, 0.),
        }
    }
    /// The shapes, when no rounded rectangle has the same outline and border.
    pub(crate) fn outline(&self) -> Option<&[Shape]> {
        (!self.even).then_some(&self.shapes)
    }
    /// Everything it paints as shapes: the background, and the border inside
    /// the bounds.
    pub(crate) fn drawn(&self, bounds: Rect) -> Vec<Shape> {
        if let Some(shapes) = self.outline() {
            return shapes.to_vec();
        }
        let mut out = vec![];
        if self.fill.a > 0 {
            let path = outline::rounded_corners(bounds, [self.radius; 4]);
            out.push(Shape::filled(path, Ink::Solid(self.fill), Winding::NonZero));
        }
        if let Some((color, width)) = self.line() {
            let inner = bounds.expand(-width / 2.);
            let path = outline::rounded_corners(inner, [(self.radius - width / 2.).max(0.); 4]);
            let pen = Pen { color, width, dash: Arc::default(), cap: Cap::Butt, join: Join::Miter };
            let shape = Shape::filled(path, Ink::Solid(color), Winding::NonZero);
            out.push(Shape { fill: None, pen: Some(pen), ..shape });
        }
        out
    }
    /// Its ink on the bounds that the box has after a move.
    pub(crate) fn moved(&self, bounds: Rect, by: Point) -> Self {
        let paths = FramePaths::new(bounds, self.radius, self.border, self.fill, self.stroke);
        let by = Transform::translation(by);
        Self { paths, shapes: self.shapes.iter().map(|s| s.transformed(by)).collect(), ..self.clone() }
    }
}
