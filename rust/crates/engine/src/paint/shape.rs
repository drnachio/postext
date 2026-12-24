//! Vector drawings of a design: paths with solid or graded ink, and the
//! way an element is mixed with what lies under it.
use super::{Blend, PathElement, Winding, outline};
use crate::{Color, Point, Rect, Transform};
use std::sync::Arc;

/// Colour at a point of a gradient.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GradientStop {
    /// Position from 0 to 1, never before the previous stop.
    pub offset: f64,
    /// Ink there.
    pub color: Color,
}

/// Where a gradient runs, in the coordinates of the drawing.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub enum GradientLine {
    /// Along a line, and constant across it.
    Linear(Point, Point),
    /// From a focal point out to a circle.
    Radial {
        /// Centre of the circle that ends the gradient.
        center: Point,
        /// Point where the gradient starts.
        focal: Point,
        /// Radius of the circle.
        radius: f64,
    },
}

/// Ink that changes from place to place. It goes on with the first and the
/// last colour past its ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Gradient {
    /// Its geometry.
    pub line: GradientLine,
    /// At least two stops.
    pub stops: Arc<[GradientStop]>,
}

impl Gradient {
    /// The same gradient on a drawing that has been moved or turned.
    pub fn transformed(&self, t: Transform) -> Self {
        let line = match self.line {
            GradientLine::Linear(a, b) => GradientLine::Linear(t.apply(a), t.apply(b)),
            GradientLine::Radial { center, focal, radius } => {
                let edge = t.apply(center + Point::new(radius, 0.));
                let center = t.apply(center);
                GradientLine::Radial { center, focal: t.apply(focal), radius: edge.distance_squared(center).sqrt() }
            }
        };
        Self { line, stops: self.stops.clone() }
    }
    /// Every stop with the same alpha has it returned.
    pub fn alpha(&self) -> Option<u8> {
        let first = self.stops.first()?.color.a;
        self.stops.iter().all(|s| s.color.a == first).then_some(first)
    }
}

/// Ink of the inside of a shape.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Ink {
    /// One colour.
    Solid(Color),
    /// Several colours that run into each other.
    Gradient(Arc<Gradient>),
}

impl Ink {
    /// The colour that stands for the ink where a gradient cannot be drawn:
    /// its first.
    pub fn color(&self) -> Color {
        match self {
            Self::Solid(color) => *color,
            Self::Gradient(g) => g.stops[0].color,
        }
    }
    /// Without any visible colour.
    pub fn is_clear(&self) -> bool {
        match self {
            Self::Solid(color) => color.a == 0,
            Self::Gradient(g) => g.alpha() == Some(0),
        }
    }
    /// The same ink, letting more of the page through.
    pub(crate) fn faded(self, by: f64) -> Self {
        if by >= 1. {
            return self;
        }
        match self {
            Self::Solid(color) => Self::Solid(faded(color, by)),
            Self::Gradient(g) => {
                let stops = g.stops.iter().map(|s| GradientStop { color: faded(s.color, by), ..*s }).collect();
                Self::Gradient(Arc::new(Gradient { stops, ..*g }))
            }
        }
    }
    pub(crate) fn transformed(&self, t: Transform) -> Self {
        match self {
            Self::Solid(color) => Self::Solid(*color),
            Self::Gradient(g) => Self::Gradient(Arc::new(g.transformed(t))),
        }
    }
}

/// End of an open line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Cap {
    /// Cut at the last point.
    #[default]
    Butt,
    /// Half a circle.
    Round,
    /// Half a square.
    Square,
}
/// Corner between two segments.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    /// A point.
    #[default]
    Miter,
    /// Part of a circle.
    Round,
    /// A cut corner.
    Bevel,
}

/// A line centred on a path.
#[derive(Clone, Debug, PartialEq)]
pub struct Pen {
    /// Its ink.
    pub color: Color,
    /// Full width.
    pub width: f64,
    /// Lengths painted and left out in turn, always an even number of them.
    /// Empty in a continuous line.
    pub dash: Arc<[f64]>,
    /// Its ends.
    pub cap: Cap,
    /// Its corners.
    pub join: Join,
}

/// A path filled and then outlined.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    /// Contours in the coordinates of the drawing.
    pub path: Arc<[PathElement]>,
    /// Ink of the inside.
    pub fill: Option<Ink>,
    /// What counts as the inside.
    pub winding: Winding,
    /// The outline.
    pub pen: Option<Pen>,
    /// Opacity of the shape as a whole.
    pub opacity: f64,
    /// How it is mixed with what lies under it.
    pub blend: Blend,
}

impl Shape {
    pub(crate) fn filled(path: Vec<PathElement>, ink: Ink, winding: Winding) -> Self {
        Self { path: path.into(), fill: Some(ink), winding, pen: None, opacity: 1., blend: Blend::Normal }
    }
    /// The area of its points, control points included, and of its line.
    pub fn bounds(&self) -> Option<Rect> {
        let half = self.pen.as_ref().map_or(0., |p| p.width / 2.);
        outline::hull(&self.path).map(|r| r.expand(half))
    }
    pub(crate) fn transformed(&self, t: Transform) -> Self {
        Self {
            path: outline::transformed(&self.path, t).into(),
            fill: self.fill.as_ref().map(|ink| ink.transformed(t)),
            ..self.clone()
        }
    }
    /// Its outline, when it leaves ink.
    pub fn line(&self) -> Option<&Pen> {
        self.pen.as_ref().filter(|p| p.width > 0. && p.color.a != 0)
    }
}

/// How the whole of an element is put on the page.
#[derive(Clone, Debug, PartialEq)]
pub struct Effect {
    /// Opacity of the element.
    pub opacity: f64,
    /// How it is mixed with what lies under it.
    pub blend: Blend,
    /// Degrees clockwise round the centre of the element.
    pub turn: f64,
    /// The part of the page where it is seen.
    pub clip: Option<(Arc<[PathElement]>, Winding)>,
    /// The element is as opaque as this gradient is in each place.
    pub mask: Option<Gradient>,
}

impl Default for Effect {
    fn default() -> Self {
        Self { opacity: 1., blend: Blend::Normal, turn: 0., clip: None, mask: None }
    }
}

impl Effect {
    pub(crate) fn transformed(&self, t: Transform) -> Self {
        Self {
            clip: self.clip.as_ref().map(|(path, rule)| (outline::transformed(path, t).into(), *rule)),
            mask: self.mask.as_ref().map(|g| g.transformed(t)),
            ..self.clone()
        }
    }
    /// The turn of an element with these bounds.
    pub fn rotation(&self, bounds: Rect) -> Transform {
        Transform::rotation(self.turn.to_radians(), bounds.center())
    }
    /// Only the turn is left to apply.
    pub fn is_flat(&self) -> bool {
        self.opacity == 1. && self.blend == Blend::Normal && self.clip.is_none() && self.mask.is_none()
    }
}

pub(crate) fn faded(color: Color, by: f64) -> Color {
    Color { a: (f64::from(color.a) * by).round() as u8, ..color }
}

/// The shapes of an element for a file format without groups: turned, and
/// with every opacity in the inks. `bounds` is the box of the element.
pub(crate) fn settled(shapes: &[Shape], effect: Option<&Effect>, bounds: Rect) -> Vec<Shape> {
    let opacity = effect.map_or(1., |e| e.opacity);
    let turn = effect.filter(|e| e.turn != 0.).map(|e| e.rotation(bounds));
    let settle = |shape: &Shape| {
        let mut shape = turn.map_or_else(|| shape.clone(), |t| shape.transformed(t));
        let by = opacity * std::mem::replace(&mut shape.opacity, 1.);
        shape.fill = shape.fill.map(|ink| ink.faded(by));
        if let Some(pen) = &mut shape.pen {
            pen.color = faded(pen.color, by);
        }
        shape
    };
    shapes.iter().map(settle).collect()
}

/// The area of a drawing.
pub(crate) fn area(shapes: &[Shape]) -> Rect {
    shapes.iter().filter_map(Shape::bounds).reduce(Rect::union).unwrap_or_default()
}
