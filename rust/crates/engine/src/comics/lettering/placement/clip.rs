//! The lettering contract preserves coincident intersections. Panel
//! dividers instead merge nearby vertices and use a tolerance.
use super::super::geometry::{cross, dot, finite, scale, unit};
use crate::{
    Error, Point, Rect, Result,
    comics::polygon::{at, edges, length},
};

fn half(poly: &mut Vec<Point>, buffer: &mut Vec<Point>, origin: Point, normal: Point) -> Result<()> {
    buffer.clear();
    let side = |p: Point| dot(p - origin, normal);
    for (a, b) in edges(poly) {
        let start = side(a);
        let end = side(b);
        if !start.is_finite() || !end.is_finite() {
            return Err(Error::Layout("non-finite clipping distance".into()));
        }
        if start >= 0. {
            buffer.push(a)
        }
        if (start >= 0.) != (end >= 0.) {
            let p = at(a, b, start / (start - end));
            if !finite(p) {
                return Err(Error::Layout("non-finite panel vertex".into()));
            }
            buffer.push(p)
        }
    }
    std::mem::swap(poly, buffer);
    Ok(())
}

pub(super) fn live(polygon: &[Point], limit: Option<Rect>, buffer: &mut Vec<Point>) -> Result<Vec<Point>> {
    let mut out = polygon.to_vec();
    if let Some(r) = limit {
        half(&mut out, buffer, r.origin(), Point::new(1., 0.))?;
        half(&mut out, buffer, Point::new(r.right(), r.y), Point::new(-1., 0.))?;
        half(&mut out, buffer, r.origin(), Point::new(0., 1.))?;
        half(&mut out, buffer, Point::new(r.x, r.bottom()), Point::new(0., -1.))?;
        if out.len() < 3 {
            out.clear();
            out.extend_from_slice(polygon)
        }
    }
    Ok(out)
}

// An empty inset borrows the live polygon via Scene's accessors.
pub(super) fn inset(poly: &[Point], distance: f64, buffer: &mut Vec<Point>) -> Result<Vec<Point>> {
    if distance <= 0. {
        return Ok(Vec::new());
    }
    let clockwise = edges(poly).map(|(a, b)| cross(a, b)).sum::<f64>() / 2. > 0.;
    let mut out = poly.to_vec();
    let mut work = 0usize;
    for (a, b) in edges(poly) {
        work += out.len();
        if work > 4_194_304 {
            return Err(Error::Limit("lettering inset intersections"));
        }
        let v = unit(b - a);
        let n = if clockwise { Point::new(-v.y, v.x) } else { Point::new(v.y, -v.x) };
        half(&mut out, buffer, a + scale(n, distance), n)?;
        if out.is_empty() {
            break;
        }
    }
    if out.len() < 3 {
        out.clear()
    }
    Ok(out)
}

pub(super) fn closest(p: Point, a: Point, b: Point) -> Point {
    let ab = b - a;
    let len = dot(ab, ab);
    let t = (dot(p - a, ab) / if len > 0. { len } else { 1. }).clamp(0., 1.);
    a + scale(ab, t)
}

pub(super) fn nearest(p: Point, poly: &[Point]) -> (Point, f64) {
    let mut best = (p, f64::INFINITY);
    for (a, b) in edges(poly) {
        let q = closest(p, a, b);
        let d = length(p - q);
        if d < best.1 {
            best = (q, d)
        }
    }
    best
}
