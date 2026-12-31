//! Convex cell clipping. Interior edges are offset along their unit
//! normal so a slanted gutter keeps a constant physical width.
use crate::{Point, Rect};

const EPS: f64 = 1e-9;

pub(crate) fn corners(r: Rect) -> [Point; 4] {
    [r.origin(), Point::new(r.right(), r.y), Point::new(r.right(), r.bottom()), Point::new(r.x, r.bottom())]
}

/// Normalize before squaring to keep divider cuts and stroke samples
/// independent of the platform's implementation of hypot.
pub(super) fn length(d: Point) -> f64 {
    let scale = d.x.abs().max(d.y.abs());
    if scale == 0. {
        return 0.;
    }
    let ratio = d.x.abs().min(d.y.abs()) / scale;
    (1. + ratio * ratio).sqrt() * scale
}

pub(super) fn edges(p: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    p.iter().copied().zip(p.iter().cycle().copied().skip(1))
}
fn cross(a: Point, b: Point, q: Point) -> f64 {
    (b.x - a.x) * (q.y - a.y) - (b.y - a.y) * (q.x - a.x)
}
pub(super) fn at(a: Point, b: Point, t: f64) -> Point {
    Point::new(a.x + t * (b.x - a.x), a.y + t * (b.y - a.y))
}

/// Test whether all edges of a convex polygon place a point on the
/// same side, including points on an edge. As in the original low-level
/// predicate, the empty set of constraints is true. Use
/// [`super::Cell::contains`] for hit testing a physical panel.
pub fn point_in_polygon(poly: &[Point], point: Point) -> bool {
    if let &[a, b, c, d] = poly {
        let side = |p, q| sign_mask(cross(p, q, point));
        return side(a, b) | side(b, c) | side(c, d) | side(d, a) != 3;
    }
    same_side(edges(poly), point)
}

/// Encode non-neutral positive and negative cross products separately.
/// Interior points never see both bits set, independent of winding.
pub(super) fn sign_mask(d: f64) -> u64 {
    if d.abs() < EPS { 0 } else { 1u64 << (d.to_bits() >> 63) }
}

pub(super) fn same_side(segments: impl Iterator<Item = (Point, Point)>, point: Point) -> bool {
    let mut sign = None;
    for (a, b) in segments {
        let distance = cross(a, b, point);
        if distance.abs() < EPS {
            continue;
        }
        let side = distance.is_sign_positive();
        if *sign.get_or_insert(side) != side {
            return false;
        }
    }
    true
}

/// Tight axis-aligned bounds of the supplied points. The empty
/// polygon has a zero rectangle at the origin.
pub fn polygon_bounds(poly: &[Point]) -> Rect {
    let Some(&first) = poly.first() else { return Rect::default() };
    let (mut lo, mut hi) = (first, first);
    for p in &poly[1..] {
        lo.x = lo.x.min(p.x);
        lo.y = lo.y.min(p.y);
        hi.x = hi.x.max(p.x);
        hi.y = hi.y.max(p.y);
    }
    Rect::new(lo.x, lo.y, hi.x - lo.x, hi.y - lo.y)
}

pub(super) fn contains(polygon: &[Point], bounds: Rect, p: Point) -> bool {
    polygon.len() >= 3 && bounds.width > 0. && bounds.height > 0. && bounds.contains(p) && point_in_polygon(polygon, p)
}

fn close(a: Point, b: Point) -> bool {
    (a.x - b.x).abs() < 1e-6 && (a.y - b.y).abs() < 1e-6
}

/// The common ink of two convex quadrilaterals, in square page units.
/// The clipping sides may have either winding.
pub(crate) fn shared_area(subject: &[Point; 4], clip: &[Point; 4]) -> f64 {
    let sign = cross(clip[0], clip[1], clip[2]).signum();
    let mut poly = Vec::with_capacity(8);
    poly.extend_from_slice(subject);
    let mut buffer = Vec::with_capacity(8);
    for (a, b) in edges(clip) {
        let normal = Point::new(sign * (b.y - a.y), sign * (a.x - b.x));
        let limit = a.x * normal.x + a.y * normal.y;
        HalfPlane { normal, limit }.clip(&mut poly, &mut buffer);
        if poly.len() < 3 {
            return 0.;
        }
    }
    // A fan about a vertex avoids subtracting two page-sized areas.
    poly[1..].windows(2).map(|p| cross(poly[0], p[0], p[1])).sum::<f64>().abs() * 0.5
}

#[derive(Clone, Copy)]
pub(super) struct HalfPlane {
    pub normal: Point,
    pub limit: f64,
}
impl HalfPlane {
    fn distance(self, point: Point) -> f64 {
        self.normal.x * point.x + self.normal.y * point.y - self.limit
    }

    pub fn clip(self, poly: &mut Vec<Point>, buffer: &mut Vec<Point>) {
        buffer.clear();
        let mut add = |p: Point| {
            if buffer.last().is_none_or(|&prior| !close(prior, p)) {
                buffer.push(p);
            }
        };
        for (a, b) in edges(poly) {
            let x = self.distance(a);
            let y = self.distance(b);
            if x <= EPS {
                add(a);
            }
            if (x < -EPS && y > EPS) || (x > EPS && y < -EPS) {
                add(at(a, b, x / (x - y)));
            }
        }
        if buffer.len() > 1 && close(buffer[0], buffer[buffer.len() - 1]) {
            buffer.pop();
        }
        std::mem::swap(buffer, poly);
    }
}

pub(super) fn clip_segment(poly: &[Point], start: Point, end: Point) -> [Point; 2] {
    let mut lo: f64 = 0.;
    let mut hi: f64 = 1.;
    let area: f64 = edges(poly).map(|(a, b)| a.x * b.y - b.x * a.y).sum();
    let sign = if area >= 0. { 1. } else { -1. };
    for (a, b) in edges(poly) {
        let x = sign * cross(a, b, start);
        let y = sign * cross(a, b, end);
        if x < 0. && y < 0. {
            return [start, start];
        }
        if x < 0. {
            lo = lo.max(x / (x - y));
        } else if y < 0. {
            hi = hi.min(x / (x - y));
        }
    }
    [at(start, end, lo), at(start, end, lo.max(hi))]
}

/// Join two clipped pieces by their outer convex boundary. A collinear
/// vertex at the spine would otherwise introduce a visible corner in
/// the reconstructed border.
pub(super) fn hull(mut points: Vec<Point>) -> Vec<Point> {
    if points.len() < 3 {
        return points;
    }
    points.sort_unstable_by(|a, b| {
        a.x.partial_cmp(&b.x)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.y.partial_cmp(&b.y).unwrap_or(std::cmp::Ordering::Equal))
    });
    let mut result = Vec::with_capacity(points.len() + 2);
    fn append<'a>(result: &mut Vec<Point>, chain: impl Iterator<Item = &'a Point>) {
        let start = result.len();
        for &p in chain {
            while result.len() >= start + 2 {
                let i = result.len();
                if cross(result[i - 2], result[i - 1], p) > EPS {
                    break;
                }
                result.pop();
            }
            result.push(p);
        }
        result.pop();
    }
    append(&mut result, points.iter());
    append(&mut result, points.iter().rev());
    result
}
