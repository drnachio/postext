//! Authoring geometry in typographic points. The y axis points down.
//! Transforms map inner frames to outer frames in document order.
mod locate;
mod masters;
use super::xml::Element;
use crate::{Point, Transform};
pub use locate::*;
pub use masters::MasterItem;
use serde::Serialize;
/// Original edges. Preserve the authored right and bottom coordinates without rounding through a width and height.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Bounds {
    /// Left edge.
    pub left: f64,
    /// Top edge.
    pub top: f64,
    /// Right edge.
    pub right: f64,
    /// Bottom edge.
    pub bottom: f64,
}

/// Rotation, scaling and shear of a source matrix.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Components {
    /// Clockwise angle in degrees.
    pub rotation: f64,
    /// Scale along the first axis.
    pub scale_x: f64,
    /// Scale along the second axis.
    pub scale_y: f64,
    /// The matrix reverses orientation.
    pub flipped: bool,
    /// Shear angle in degrees.
    pub shear: f64,
}

/// Bézier anchor with its incoming and outgoing handles.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct PathPoint {
    /// Point on the path.
    pub anchor: Point,
    /// Incoming control point.
    pub left: Point,
    /// Outgoing control point.
    pub right: Point,
}

/// One open or closed path in its object's own coordinate space.
#[derive(Clone, Debug, PartialEq, Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Path {
    /// Path has no implicit closing segment.
    pub open: bool,
    /// Authored path anchors and handles.
    pub points: Vec<PathPoint>,
}

impl Bounds {
    /// Build bounds from top, left, bottom, right as in GeometricBounds.
    pub fn from_edges([top, left, bottom, right]: [f64; 4]) -> Self {
        Self { left, top, right, bottom }
    }
    /// Difference of the horizontal edges.
    pub fn width(self) -> f64 {
        self.right - self.left
    }
    /// Difference of the vertical edges.
    pub fn height(self) -> f64 {
        self.bottom - self.top
    }
    /// Midpoint of this box.
    pub fn center(self) -> Point {
        Point::new((self.left + self.right) / 2., (self.top + self.bottom) / 2.)
    }
    /// Axis-aligned extent of a sequence of points.
    pub fn of(points: impl IntoIterator<Item = Point>) -> Option<Self> {
        let mut points = points.into_iter();
        let p = points.next()?;
        Some(points.fold(Self { left: p.x, right: p.x, top: p.y, bottom: p.y }, |b, p| Self {
            left: b.left.min(p.x),
            right: b.right.max(p.x),
            top: b.top.min(p.y),
            bottom: b.bottom.max(p.y),
        }))
    }
    /// Smallest axis-aligned box containing both inputs.
    pub fn union(self, b: Self) -> Self {
        Self {
            left: self.left.min(b.left),
            right: self.right.max(b.right),
            top: self.top.min(b.top),
            bottom: self.bottom.max(b.bottom),
        }
    }
    /// Area of intersection in square points.
    pub fn overlap(self, b: Self) -> f64 {
        let w = self.right.min(b.right) - self.left.max(b.left);
        let h = self.bottom.min(b.bottom) - self.top.max(b.top);
        if w > 0. && h > 0. { w * h } else { 0. }
    }
    /// Axis-aligned envelope of all four transformed corners.
    pub fn transformed(self, m: Transform) -> Self {
        Self::of(
            [
                Point::new(self.left, self.top),
                Point::new(self.right, self.top),
                Point::new(self.right, self.bottom),
                Point::new(self.left, self.bottom),
            ]
            .map(|p| m.apply(p)),
        )
        .unwrap()
    }
}
/// InDesign's inverse with a near-singular threshold and identity fallback.
/// Keep the original operation order for translations in rotated frames.
pub fn inverse(m: Transform) -> Transform {
    let [a, b, c, d, e, f] = m.0;
    let det = a * d - b * c;
    if !det.is_finite() || det.abs() < 1e-12 {
        return Transform::IDENTITY;
    }
    let [a, b, c, d] = [d / det, -b / det, -c / det, a / det];
    Transform([a, b, c, d, -(a * e + c * f), -(b * e + d * f)])
}
/// Read the non-translational components in page coordinates.
pub fn decompose(m: Transform) -> Components {
    let [a, b, c, d, _, _] = m.0;
    let det = a * d - b * c;
    let sx = a.hypot(b);
    let angle = |y: f64, x: f64| {
        let deg = y.atan2(x) * 180. / std::f64::consts::PI;
        if deg.abs() < 1e-9 { 0. } else { deg }
    };
    Components {
        rotation: angle(b, a),
        scale_x: sx,
        scale_y: if sx == 0. { c.hypot(d) } else { det.abs() / sx },
        flipped: det < 0.,
        shear: if sx == 0. { 0. } else { angle(a * c + b * d, sx * sx) },
    }
}
/// Bounds of the anchors as used by the authoring resolver. Bézier
/// handles are preserved separately and may fall outside these bounds.
pub fn path_extent(paths: &[Path], m: Transform) -> Option<Bounds> {
    Bounds::of(paths.iter().flat_map(|p| &p.points).map(|p| m.apply(p.anchor)))
}
/// Recognize a single closed, straight, axis-aligned rectangle.
pub fn rectangle(paths: &[Path]) -> Option<Bounds> {
    let [p] = paths else { return None };
    if p.open || p.points.len() != 4 {
        return None;
    }
    let b = path_extent(paths, Transform::IDENTITY)?;
    const EPS: f64 = 1e-6;
    (b.width() > 0.
        && b.height() > 0.
        && p.points.iter().all(|q| {
            let Point { x, y } = q.anchor;
            (q.left.x - x).abs() + (q.left.y - y).abs() + (q.right.x - x).abs() + (q.right.y - y).abs() < EPS
                && ((x - b.left).abs() < EPS || (x - b.right).abs() < EPS)
                && ((y - b.top).abs() < EPS || (y - b.bottom).abs() < EPS)
        }))
    .then_some(b)
}

impl Element {
    pub(super) fn values<const N: usize>(&self, key: &str) -> Option<[f64; N]> {
        let mut iter = self.attr(key)?.split_whitespace();
        let mut values = [0.; N];
        for v in &mut values {
            *v = iter.next()?.parse::<f64>().ok().filter(|n| n.is_finite())?
        }
        iter.next().is_none().then_some(values)
    }
    pub(super) fn matrix(&self, key: &str) -> Transform {
        self.values(key).map(Transform).unwrap_or_default()
    }
    fn point(&self, key: &str) -> Option<Point> {
        let mut iter = self.attr(key)?.split_whitespace();
        let mut num = || iter.next()?.parse::<f64>().ok().filter(|n| n.is_finite());
        Some(Point::new(num()?, num()?))
    }
    pub(super) fn paths(&self) -> Vec<Path> {
        let geometry = if self.local() == "PathGeometry" { Some(self) } else { self.property("PathGeometry") };
        let Some(g) = geometry else { return Vec::new() };
        g.named("GeometryPathType")
            .filter_map(|path| {
                let points: Vec<_> = path
                    .child("PathPointArray")?
                    .named("PathPointType")
                    .filter_map(|p| {
                        let anchor = p.point("Anchor")?;
                        Some(PathPoint {
                            anchor,
                            left: p.point("LeftDirection").unwrap_or(anchor),
                            right: p.point("RightDirection").unwrap_or(anchor),
                        })
                    })
                    .collect();
                (!points.is_empty()).then_some(Path { open: path.boolean("PathOpen") == Some(true), points })
            })
            .collect()
    }
}
