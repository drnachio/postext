//! Shapes built from path elements, and the measures that the layout takes
//! from them. The y axis points down.
use super::PathElement::{self, Close, Cubic, Line, Move, Quad};
use crate::{Point, Rect, Transform};

/// Distance from a corner to the control point of a quarter circle.
pub(crate) const KAPPA: f64 = 0.552_284_749_830_793_6;
/// Straight pieces of a flattened curve.
const STEPS: usize = 8;

pub(crate) type Polygons = Vec<Vec<Point>>;

pub(crate) fn transformed(path: &[PathElement], m: Transform) -> Vec<PathElement> {
    let to = |p: &Point| m.apply(*p);
    path.iter()
        .map(|e| match e {
            Move(p) => Move(to(p)),
            Line(p) => Line(to(p)),
            Quad(a, p) => Quad(to(a), to(p)),
            Cubic(a, b, p) => Cubic(to(a), to(b), to(p)),
            Close => Close,
        })
        .collect()
}

/// The box of all the points, control points included.
pub(crate) fn hull(path: &[PathElement]) -> Option<Rect> {
    let mut low = Point::new(f64::INFINITY, f64::INFINITY);
    let mut high = Point::new(f64::NEG_INFINITY, f64::NEG_INFINITY);
    let mut add = |p: &Point| {
        (low.x, low.y) = (low.x.min(p.x), low.y.min(p.y));
        (high.x, high.y) = (high.x.max(p.x), high.y.max(p.y));
    };
    for e in path {
        match e {
            Move(p) | Line(p) => add(p),
            Quad(a, p) => [a, p].into_iter().for_each(&mut add),
            Cubic(a, b, p) => [a, b, p].into_iter().for_each(&mut add),
            Close => (),
        }
    }
    (high.x >= low.x && high.y >= low.y).then(|| Rect::new(low.x, low.y, high.x - low.x, high.y - low.y))
}

pub(crate) fn rectangle(r: Rect) -> Vec<PathElement> {
    let corner = Point::new;
    vec![
        Move(corner(r.x, r.y)),
        Line(corner(r.right(), r.y)),
        Line(corner(r.right(), r.bottom())),
        Line(corner(r.x, r.bottom())),
        Close,
    ]
}

/// A rectangle with a radius for each corner, clockwise from the top left.
pub(crate) fn rounded_corners(r: Rect, radii: [f64; 4]) -> Vec<PathElement> {
    let most = (r.width.min(r.height) / 2.).max(0.);
    let radii = radii.map(|v| v.min(most).max(0.));
    // Each corner with the directions in which its sides come and go.
    let corners = [
        (Point::new(r.x, r.y), (0., 1.), (1., 0.)),
        (Point::new(r.right(), r.y), (-1., 0.), (0., 1.)),
        (Point::new(r.right(), r.bottom()), (0., -1.), (-1., 0.)),
        (Point::new(r.x, r.bottom()), (1., 0.), (0., -1.)),
    ];
    let along = |p: Point, d: (f64, f64), by: f64| Point::new(p.x + d.0 * by, p.y + d.1 * by);
    let mut out = vec![Move(along(corners[0].0, corners[0].2, radii[0]))];
    for k in [1, 2, 3, 0] {
        let ((p, from, to), radius) = (corners[k], radii[k]);
        out.push(Line(along(p, from, radius)));
        if radius > 0. {
            let near = radius * (1. - KAPPA);
            out.push(Cubic(along(p, from, near), along(p, to, near), along(p, to, radius)));
        }
    }
    out.push(Close);
    out
}

/// The ellipse that fills a box.
pub(crate) fn ellipse(r: Rect) -> Vec<PathElement> {
    let (rx, ry) = (r.width / 2., r.height / 2.);
    let at = |x: f64, y: f64| Point::new(r.x + rx + x * rx, r.y + ry + y * ry);
    let mut out = vec![Move(at(1., 0.))];
    let (mut x, mut y) = (1., 0.);
    for _ in 0..4 {
        let (u, v) = (-y, x);
        out.push(Cubic(at(x + u * KAPPA, y + v * KAPPA), at(u + x * KAPPA, v + y * KAPPA), at(u, v)));
        (x, y) = (u, v);
    }
    out.push(Close);
    out
}

/// One polygon for each contour, with its curves cut into straight pieces.
pub(crate) fn polygons(path: &[PathElement]) -> Polygons {
    let mut out = Polygons::new();
    let mut open: Vec<Point> = vec![];
    let mut at = Point::default();
    let mut close = |open: &mut Vec<Point>| {
        let done = std::mem::take(open);
        if done.len() > 2 {
            out.push(done);
        }
    };
    let mut start = at;
    for e in path {
        let from = at;
        let mut curve = |p: &dyn Fn(f64, f64) -> (f64, f64)| {
            for i in 1..=STEPS {
                let t = i as f64 / STEPS as f64;
                let (x, y) = p(t, 1. - t);
                open.push(Point::new(x, y));
            }
        };
        match e {
            Move(p) => {
                close(&mut open);
                open.push(*p);
                (at, start) = (*p, *p);
            }
            Line(p) => {
                open.push(*p);
                at = *p;
            }
            Quad(a, p) => {
                let mix = |t: f64, u: f64, [p0, p1, p2]: [f64; 3]| u * u * p0 + 2. * u * t * p1 + t * t * p2;
                curve(&|t, u| (mix(t, u, [from.x, a.x, p.x]), mix(t, u, [from.y, a.y, p.y])));
                at = *p;
            }
            Cubic(a, b, p) => {
                let mix = |t: f64, u: f64, [p0, p1, p2, p3]: [f64; 4]| {
                    u * u * u * p0 + 3. * u * u * t * p1 + 3. * u * t * t * p2 + t * t * t * p3
                };
                curve(&|t, u| (mix(t, u, [from.x, a.x, b.x, p.x]), mix(t, u, [from.y, a.y, b.y, p.y])));
                at = *p;
            }
            Close => at = start,
        }
    }
    close(&mut open);
    out
}

fn sides(polygon: &[Point]) -> impl Iterator<Item = (Point, Point)> + '_ {
    polygon.iter().zip(polygon.iter().cycle().skip(1)).map(|(a, b)| (*a, *b))
}

/// The leftmost and rightmost points of the sides between two heights.
pub(crate) fn extent(polygons: &[Vec<Point>], (top, bottom): (f64, f64)) -> Option<[f64; 2]> {
    let mut found = [f64::INFINITY, f64::NEG_INFINITY];
    for (a, b) in polygons.iter().flat_map(|p| sides(p)) {
        let (low, high) = (a.y.min(b.y), a.y.max(b.y));
        if high < top || low > bottom {
            continue;
        }
        let at = |y: f64| if high == low { a.x } else { a.x + (b.x - a.x) * (y - a.y) / (b.y - a.y) };
        let ends = if high == low { [a.x, b.x] } else { [at(low.max(top)), at(high.min(bottom))] };
        for x in ends {
            found = [found[0].min(x), found[1].max(x)];
        }
    }
    (found[1] >= found[0]).then_some(found)
}

fn inside(p: Point, polygon: &[Point]) -> bool {
    sides(polygon).fold(false, |within, (b, a)| {
        let crossed = (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
        within != crossed
    })
}

/// Whether a side runs through a rectangle.
fn crosses(r: Rect, a: Point, b: Point) -> bool {
    let (mut from, mut to) = (0_f64, 1_f64);
    for (at, step, low, high) in [(a.x, b.x - a.x, r.x, r.right()), (a.y, b.y - a.y, r.y, r.bottom())] {
        if step == 0. {
            if at < low || at > high {
                return false;
            }
            continue;
        }
        let ends = [(low - at) / step, (high - at) / step];
        from = from.max(ends[0].min(ends[1]));
        to = to.min(ends[0].max(ends[1]));
    }
    from <= to
}

/// Distance from a rectangle to the polygons, 0 where they meet.
pub(crate) fn distance(r: Rect, polygons: &[Vec<Point>]) -> f64 {
    let corners =
        [(r.x, r.y), (r.right(), r.y), (r.right(), r.bottom()), (r.x, r.bottom())].map(|(x, y)| Point { x, y });
    let mut best = f64::INFINITY;
    for polygon in polygons {
        if corners.iter().any(|c| inside(*c, polygon)) {
            return 0.;
        }
        for (a, b) in sides(polygon) {
            if crosses(r, a, b) {
                return 0.;
            }
            let near = Point::new(a.x.clamp(r.x, r.right()), a.y.clamp(r.y, r.bottom()));
            best = best.min((a.x - near.x).hypot(a.y - near.y));
            for c in corners {
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let length = dx * dx + dy * dy;
                let t = if length == 0. { 0. } else { (((c.x - a.x) * dx + (c.y - a.y) * dy) / length).clamp(0., 1.) };
                best = best.min((c.x - a.x - t * dx).hypot(c.y - a.y - t * dy));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shapes_fill_their_box() {
        let r = Rect::new(10., 20., 60., 40.);
        for path in [rectangle(r), rounded_corners(r, [5., 0., 100., 5.]), ellipse(r)] {
            let found = hull(&path).unwrap();
            for (a, b) in [(found.x, r.x), (found.y, r.y), (found.right(), r.right()), (found.bottom(), r.bottom())] {
                assert!((a - b).abs() < 1e-9, "{found:?}");
            }
            assert_eq!(polygons(&path).len(), 1);
        }
    }

    #[test]
    fn a_band_meets_the_widest_part_of_a_circle() {
        let circle = polygons(&ellipse(Rect::new(0., 0., 100., 100.)));
        assert_eq!(extent(&circle, (45., 55.)).map(|e| e.map(f64::round)), Some([0., 100.]));
        let [left, right] = extent(&circle, (0., 10.)).unwrap();
        assert!((left - 20.).abs() < 1. && (right - 80.).abs() < 1., "{left} {right}");
        assert_eq!(extent(&circle, (101., 110.)), None);
    }

    #[test]
    fn text_is_measured_from_the_edge_of_a_hole() {
        let circle = polygons(&ellipse(Rect::new(0., 0., 100., 100.)));
        assert_eq!(distance(Rect::new(40., 40., 5., 5.), &circle), 0.);
        assert_eq!(distance(Rect::new(-20., -20., 200., 200.), &circle), 0.);
        assert!((distance(Rect::new(110., 45., 20., 10.), &circle) - 10.).abs() < 0.2);
    }
}
