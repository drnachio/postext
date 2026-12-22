//! Common primitives for unrounded ink geometry. Only the SVG writer
//! projects the values to hundredths of a pixel.
use super::super::{
    polygon::{at, corners, edges, length},
    svg::Hundredths as N,
};
use crate::{
    PathElement::{self, *},
    Point, Rect,
};
use std::fmt::Write;

pub(super) fn scale(v: Point, k: f64) -> Point {
    Point::new(v.x * k, v.y * k)
}
pub(super) fn unit(v: Point) -> Point {
    let len = length(v);
    if len == 0. { v } else { Point::new(v.x / len, v.y / len) }
}
pub(super) fn perp(v: Point) -> Point {
    Point::new(v.y, -v.x)
}
pub(super) fn dot(v: Point, u: Point) -> f64 {
    v.x * u.x + v.y * u.y
}
pub(super) fn cross(v: Point, u: Point) -> f64 {
    v.x * u.y - v.y * u.x
}
pub(super) fn finite(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}

pub(super) fn valid_path(path: &[PathElement]) -> bool {
    path.iter().all(|op| match *op {
        Move(p) | Line(p) => finite(p),
        Quad(a, b) => finite(a) && finite(b),
        Cubic(a, b, c) => finite(a) && finite(b) && finite(c),
        Close => true,
    })
}

pub(super) fn translate(op: PathElement, by: Point) -> PathElement {
    match op {
        Move(p) => Move(p + by),
        Line(p) => Line(p + by),
        Quad(a, b) => Quad(a + by, b + by),
        Cubic(a, b, c) => Cubic(a + by, b + by, c + by),
        Close => Close,
    }
}

/// Write one compact SVG path using the lettering exchange precision.
/// The native control points retain their full precision.
pub fn path_data(path: &[PathElement]) -> String {
    // Reserve by point, including both controls of a cubic. Sixteen
    // bytes cover a pair of signed three-digit positions with hundredths
    // and their two separators. Larger coordinates grow normally.
    let bytes = path
        .iter()
        .map(|op| match op {
            Move(_) | Line(_) => 16,
            Quad(..) => 32,
            Cubic(..) => 48,
            Close => 1,
        })
        .sum();
    let mut out = String::with_capacity(bytes);
    append_path(&mut out, path);
    out
}

/// Append SVG path data, allowing a caller to reuse its output buffer.
pub fn append_path(out: &mut String, path: &[PathElement]) {
    for &op in path {
        let point = |out: &mut String, prefix, p: Point| {
            out.push(prefix);
            let _ = write!(out, "{} {}", N(p.x), N(p.y));
        };
        match op {
            Move(p) => point(out, 'M', p),
            Line(p) => point(out, 'L', p),
            Quad(a, b) => {
                point(out, 'Q', a);
                point(out, ' ', b);
            }
            Cubic(a, b, c) => {
                point(out, 'C', a);
                point(out, ' ', b);
                point(out, ' ', c);
            }
            Close => out.push('Z'),
        }
    }
}

pub(super) fn polygon(points: &[Point]) -> Vec<PathElement> {
    let Some((&p, rest)) = points.split_first() else { return vec![] };
    let mut path = Vec::with_capacity(points.len() + 1);
    path.push(Move(p));
    path.extend(rest.iter().copied().map(Line));
    path.push(Close);
    path
}

fn segment(before: Point, start: Point, end: Point, after: Point) -> PathElement {
    let sixth = |p: Point| Point::new(p.x / 6., p.y / 6.);
    Cubic(start + sixth(end - before), end - sixth(after - start), end)
}

pub(super) fn smooth(path: &mut Vec<PathElement>, p: &[Point]) {
    for i in 0..p.len().saturating_sub(1) {
        path.push(segment(p[i.saturating_sub(1)], p[i], p[i + 1], p[(i + 2).min(p.len() - 1)]));
    }
}

pub(super) fn closed(p: &[Point]) -> Vec<PathElement> {
    let n = p.len();
    if n < 3 {
        return polygon(p);
    }
    let mut path = Vec::with_capacity(n + 2);
    path.push(Move(p[0]));
    for i in 0..n {
        path.push(segment(p[(i + n - 1) % n], p[i], p[(i + 1) % n], p[(i + 2) % n]));
    }
    path.push(Close);
    path
}

// Retain the decimal constant used by the lettering format. The frame
// renderer uses a more precise value for its own rounded rectangles.
const KAPPA: f64 = 0.5522847498;

pub(super) fn circle(path: &mut Vec<PathElement>, c: Point, r: f64) {
    let k = KAPPA * r;
    let p = |x, y| c + Point::new(x, y);
    path.extend([
        Move(p(r, 0.)),
        Cubic(p(r, k), p(k, r), p(0., r)),
        Cubic(p(-k, r), p(-r, k), p(-r, 0.)),
        Cubic(p(-r, -k), p(-k, -r), p(0., -r)),
        Cubic(p(k, -r), p(r, -k), p(r, 0.)),
        Close,
    ]);
}

pub(super) fn rounded(rect: Rect, radius: f64) -> Vec<PathElement> {
    let r = radius.min(rect.width / 2.).min(rect.height / 2.);
    if r <= 0.01 {
        return polygon(&corners(rect));
    }
    let k = KAPPA * r;
    let (x, y, w, h) = (rect.x, rect.y, rect.right(), rect.bottom());
    let p = Point::new;
    vec![
        Move(p(x + r, y)),
        Line(p(w - r, y)),
        Cubic(p(w - r + k, y), p(w, y + r - k), p(w, y + r)),
        Line(p(w, h - r)),
        Cubic(p(w, h - r + k), p(w - r + k, h), p(w - r, h)),
        Line(p(x + r, h)),
        Cubic(p(x + r - k, h), p(x, h - r + k), p(x, h - r)),
        Line(p(x, y + r)),
        Cubic(p(x, y + r - k), p(x + r - k, y), p(x + r, y)),
        Close,
    ]
}

/// Point and outward unit normal used by tail and placement calculations.
/// A degenerate tangent has a zero normal.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Boundary {
    /// Point on the contour.
    pub point: Point,
    /// Outward normal at the point.
    pub normal: Point,
}

// All decorative bodies use a 96-vertex clearance contour. Keep the
// cumulative arc lengths on the stack, including the closing edge.
pub(super) const N_CORE: usize = 96;
pub(super) struct Perimeter<'a> {
    core: &'a [Point; N_CORE],
    distances: [f64; N_CORE + 1],
    clockwise: bool,
}
impl<'a> Perimeter<'a> {
    pub fn new(core: &'a [Point; N_CORE]) -> Self {
        let mut distances = [0.; N_CORE + 1];
        let mut area = 0.;
        for (i, (a, b)) in edges(core).enumerate() {
            distances[i + 1] = distances[i] + length(a - b);
            area += cross(a, b);
        }
        Self { core, distances, clockwise: area / 2. > 0. }
    }
    pub fn length(&self) -> f64 {
        self.distances[N_CORE]
    }
    pub fn samples(&self, count: usize, phase: f64) -> impl ExactSizeIterator<Item = Boundary> + '_ {
        let total = self.length();
        let mut seg = 0;
        (0..count).map(move |j| {
            let s = ((j as f64 + phase) / count as f64) * total;
            // Keep both reductions, including the rounding on the addition.
            let s = ((s % total) + total) % total;
            while seg > 0 && self.distances[seg] > s {
                seg -= 1
            }
            while seg < N_CORE - 1 && self.distances[seg + 1] < s {
                seg += 1
            }
            let a = self.core[seg];
            let b = self.core[(seg + 1) % N_CORE];
            let t = (s - self.distances[seg]) / (self.distances[seg + 1] - self.distances[seg]).max(1e-9);
            let n = perp(unit(b - a));
            Boundary { point: at(a, b, t), normal: if self.clockwise { n } else { scale(n, -1.) } }
        })
    }
}

/// The first positive ray crossing of a closed polygon.
pub(super) fn ray_exit(origin: Point, dir: Point, poly: &[Point]) -> Option<f64> {
    ray_exit_edges(origin, dir, edges(poly))
}

pub(super) fn ray_exit_edges(origin: Point, dir: Point, segments: impl Iterator<Item = (Point, Point)>) -> Option<f64> {
    let mut best = f64::INFINITY;
    for (a, b) in segments {
        let e = b - a;
        let den = cross(dir, e);
        if den.abs() < 1e-12 {
            continue;
        }
        let t = cross(a - origin, e) / den;
        if t > 1e-9 && t < best && (-1e-9..=1. + 1e-9).contains(&(cross(a - origin, dir) / den)) {
            best = t
        }
    }
    best.is_finite().then_some(best)
}
