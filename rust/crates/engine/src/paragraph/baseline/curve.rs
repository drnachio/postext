//! A single directed baseline in document pixels. The same sampler serves
//! frame stories and text on pictures. Its memory and subdivision are bounded
//! independently of the size and eccentricity of the author's curves.
use crate::{PathElement, Point, paint::parse_path_data};

const LIMIT: usize = 32768;
const TOLERANCE: f64 = 0.01;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Curve {
    points: Vec<(f64, Point)>,
    pub length: f64,
}

fn mid(a: Point, b: Point) -> Point {
    Point::new((a.x + b.x) * 0.5, (a.y + b.y) * 0.5)
}

fn valid(p: Point) -> bool {
    p.x.abs() <= 1e7 && p.y.abs() <= 1e7
}

impl Curve {
    pub fn scale(&mut self, scale: f64) {
        for (s, p) in &mut self.points {
            *s *= scale;
            p.x *= scale;
            p.y *= scale;
        }
        self.length *= scale;
    }

    /// Brackets live in the source coordinates, before a stretch or shear.
    pub fn segment(&self, start: f64, end: f64, flip: bool, map: crate::Transform) -> Option<Self> {
        let (lo, hi) = (start.min(end).max(0.), start.max(end).min(self.length));
        if !start.is_finite() || !end.is_finite() || hi - lo < 1e-6 {
            return None;
        }
        let mut points = vec![self.at(lo)];
        points.extend(self.points.iter().filter(|(s, _)| *s > lo && *s < hi).map(|p| p.1));
        points.push(self.at(hi));
        if (start > end) != flip {
            points.reverse();
        }
        let first = map.apply(points[0]);
        if !valid(first) {
            return None;
        }
        let mut path = Self { points: vec![(0., first)], length: 0. };
        for p in points.into_iter().skip(1) {
            path.push(map.apply(p))?;
        }
        (path.length > 1e-6).then_some(path)
    }

    pub fn parse(data: &str) -> Option<Self> {
        use PathElement::*;
        let commands = parse_path_data(data).ok()?;
        let (&Move(start), rest) = commands.split_first()? else { return None };
        if !valid(start) {
            return None;
        }
        let mut path = Self { points: vec![(0., start)], length: 0. };
        let mut a = start;
        for &piece in rest {
            a = match piece {
                // A jump between two subpaths has no tangent.
                Move(_) => return None,
                Line(b) => path.push(b)?,
                Close => path.push(start)?,
                Quad(b, c) => {
                    let control = |p: Point| Point::new((p.x + 2. * b.x) / 3., (p.y + 2. * b.y) / 3.);
                    path.bezier(a, control(a), control(c), c, 0)?
                }
                Cubic(b, c, d) => path.bezier(a, b, c, d, 0)?,
            };
        }
        (path.length > 1e-6).then_some(path)
    }

    fn push(&mut self, p: Point) -> Option<Point> {
        if self.points.len() >= LIMIT || !valid(p) {
            return None;
        }
        let distance = self.points.last()?.1.distance_squared(p).sqrt();
        if self.length + distance > self.length {
            self.length += distance;
            self.points.push((self.length, p));
        }
        Some(p)
    }

    fn bezier(&mut self, a: Point, b: Point, c: Point, d: Point, depth: u8) -> Option<Point> {
        if !valid(b) || !valid(c) || !valid(d) {
            return None;
        }
        // Bound the deviation from linear interpolation in both axes.
        // This also catches collinear control points that double back.
        let error = |a: f64, b: f64, c: f64, d: f64| (3. * b - 2. * a - d).abs().max((3. * c - a - 2. * d).abs());
        if error(a.x, b.x, c.x, d.x).max(error(a.y, b.y, c.y, d.y)) <= 3. * TOLERANCE {
            return self.push(d);
        }
        if depth >= 20 {
            return None;
        }
        let (ab, bc, cd) = (mid(a, b), mid(b, c), mid(c, d));
        let (left, right) = (mid(ab, bc), mid(bc, cd));
        let middle = mid(left, right);
        self.bezier(a, ab, left, middle, depth + 1)?;
        self.bezier(middle, right, cd, d, depth + 1)
    }

    // Extrapolate overflow along the end tangents, so missing room never
    // discards words or stacks all the excess letters at one point.
    fn at(&self, distance: f64) -> Point {
        let i = self.points.partition_point(|(s, _)| *s < distance).clamp(1, self.points.len() - 1);
        let (x, a) = self.points[i - 1];
        let (y, b) = self.points[i];
        let k = (distance - x) / (y - x);
        Point::new(a.x + (b.x - a.x) * k, a.y + (b.y - a.y) * k)
    }

    pub fn seat(&self, distance: f64, width: f64) -> (Point, Point) {
        let at = self.at(distance);
        let half = (width * 0.5).clamp(0.01, 4.);
        let mut v = self.at(distance + half) - self.at(distance - half);
        if v.distance_squared(Point::ZERO) < 1e-16 {
            v = self.at(distance + half) - at;
        }
        let length = v.distance_squared(Point::ZERO).sqrt();
        let direction = if length > 1e-8 { Point::new(v.x / length, v.y / length) } else { Point::new(1., 0.) };
        (at, direction)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arc_lengths_and_oriented_tangents() {
        let curve = Curve::parse("M0 10 a10 10 0 0 1 20 0").unwrap();
        assert!((curve.length - std::f64::consts::PI * 10.).abs() < 0.02);
        let (at, v) = curve.seat(curve.length / 2., 6.);
        assert!(at.distance_squared(Point::new(10., 0.)) < 1e-6 && v.x > 0.99999);
        let straight = Curve::parse("M10 24 l-3 -4").unwrap();
        assert_eq!(straight.length, 5.);
        assert_eq!(straight.at(-5.), Point::new(13., 28.));
        assert_eq!(straight.at(10.), Point::new(4., 16.));
        assert!(Curve::parse("M0 0 Q100 0 2 0").unwrap().length > 90.);
        assert_eq!(Curve::parse("M0 0 h3 v4 z").unwrap().length, 12.);
    }
    #[test]
    fn rejects_disconnected_empty_invalid_and_excessive_geometry() {
        for d in ["", "L0 0", "M0 0z", "M0 0L1 1 M2 2L3 3", "M0 0h1e100", "M0 0C0 1 NaN 4 5 6"] {
            assert!(Curve::parse(d).is_none(), "{d}");
        }
        let huge = "C1000000 0 0 1000000 0 0 ".repeat(100);
        assert!(Curve::parse(&format!("M0 0 {huge}")).is_none());
    }
}
