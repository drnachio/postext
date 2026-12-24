//! Lines and ends of edges: routes with rounded corners, curves and
//! straight legs, and the arrows, triangles, diamonds, circles, crosses and
//! crow's feet that they end in.
use crate::{
    drawing::{Drawing, Ink, Pt, d, ellipse, hypot, polygon, pt},
    model::Tip,
    style::ArrowHead,
};

fn sub(a: Pt, b: Pt) -> Pt {
    pt(a.x - b.x, a.y - b.y)
}
fn add(a: Pt, b: Pt) -> Pt {
    pt(a.x + b.x, a.y + b.y)
}
fn mul(a: Pt, k: f64) -> Pt {
    pt(a.x * k, a.y * k)
}
fn dot(a: Pt, b: Pt) -> f64 {
    a.x * b.x + a.y * b.y
}
/// The direction of a vector. That of no length stays as it is.
pub(super) fn unit(a: Pt) -> Pt {
    let length = hypot(a.x, a.y);
    if length == 0. { a } else { pt(a.x / length, a.y / length) }
}
pub(super) fn toward(from: Pt, to: Pt) -> Pt {
    unit(sub(to, from))
}

/// How far an end pulls its line back from the node.
pub(super) fn pull(tip: Tip, size: f64, head: ArrowHead) -> f64 {
    match tip {
        Tip::Arrow if head == ArrowHead::Line => 0.,
        Tip::Arrow => size * 0.85,
        Tip::Triangle => size,
        Tip::Diamond | Tip::OpenDiamond => size * 1.6,
        Tip::Circle => size * 0.6,
        _ => 0.,
    }
}

/// How far an end reaches along its line, for the words beside it.
pub(super) fn reach(tip: Tip, size: f64) -> f64 {
    size * match tip {
        Tip::ZeroMany => 1.9,
        Tip::ZeroOne => 1.45,
        Tip::OneMany => 1.35,
        Tip::Diamond | Tip::OpenDiamond => 1.6,
        _ => 1.,
    }
}

/// Straight legs with their corners rounded by `r`.
pub(super) fn rounded(points: &[Pt], r: f64) -> String {
    let (Some(first), Some(last)) = (points.first(), points.last()) else { return String::new() };
    let mut out = d!("M{} {}", first.x, first.y);
    for leg in points.windows(3) {
        let (a, b, c) = (leg[0], leg[1], leg[2]);
        let before = hypot(b.x - a.x, b.y - a.y);
        let after = hypot(c.x - b.x, c.y - b.y);
        let r = r.min(before / 2.).min(after / 2.);
        if r < 0.5 {
            out += &d!("L{} {}", b.x, b.y);
            continue;
        }
        let from = add(b, mul(toward(b, a), r));
        let to = add(b, mul(toward(b, c), r));
        out += &d!("L{} {}Q{} {} {} {}", from.x, from.y, b.x, b.y, to.x, to.y);
    }
    out + &d!("L{} {}", last.x, last.y)
}

/// A curve through the points with its handles along the ranks, which run
/// in `dir`. An edge that leaves or enters across them does so along `start`
/// or `end`.
pub(super) fn spline(points: &[Pt], dir: Pt, start: Pt, end: Pt) -> String {
    let Some(first) = points.first() else { return String::new() };
    let across = |d: Pt| Some(d).filter(|d| dot(*d, dir).abs() < 0.5);
    let (start, end) = (across(start), across(end));
    let mut out = d!("M{} {}", first.x, first.y);
    let last = points.len() - 1;
    for (i, leg) in points.windows(2).enumerate() {
        let (a, b) = (leg[0], leg[1]);
        let along = dot(sub(b, a), dir);
        let handle = (along.abs() / 2.).max(2.) * if along >= 0. { 1. } else { -1. };
        let handle = |across: Option<Pt>| match across {
            Some(h) => mul(h, (dot(sub(b, a), h).abs() * 0.6).max(2.)),
            None => mul(dir, handle),
        };
        let c1 = add(a, handle(start.filter(|_| i == 0)));
        let c2 = sub(b, handle(end.filter(|_| i + 1 == last)));
        out += &d!("C{} {} {} {} {} {}", c1.x, c1.y, c2.x, c2.y, b.x, b.y);
    }
    out
}

/// Pull the point `end` of a route towards its neighbour `next`.
pub(super) fn shorten(points: &mut [Pt], end: usize, next: usize, by: f64) {
    if by <= 0. {
        return;
    }
    let (Some(&p), Some(&q)) = (points.get(end), points.get(next)) else { return };
    let by = by.min(hypot(p.x - q.x, p.y - q.y) * 0.9);
    points[end] = add(p, mul(toward(p, q), by));
}

/// How the ends of an edge are drawn.
#[derive(Clone, Copy)]
pub(super) struct Ends<'a> {
    pub color: &'a str,
    pub width: f64,
    /// Fills the open ends.
    pub paper: &'a str,
    pub size: f64,
    pub head: ArrowHead,
}

/// Draw an end with its point at `tip`, `dir` being the way into it.
pub(super) fn draw_end(dr: &mut Drawing, end: Tip, tip: Pt, dir: Pt, p: &Ends<'_>) {
    let u = unit(dir);
    let n = pt(-u.y, u.x);
    let s = p.size;
    let at = |back: f64, side: f64| add(add(tip, mul(u, -back)), mul(n, side));
    let line = Ink { stroke: Some(p.color), width: Some(p.width), cap: Some("round"), ..Ink::default() };
    let stroke = Ink { join: Some("round"), ..line.clone() };
    let paper = Ink { fill: Some(p.paper), ..stroke.clone() };
    let chevron = |side: f64| {
        let (a, b) = (at(s, s * side), at(s, -s * side));
        d!("M{} {}L{} {}L{} {}", a.x, a.y, tip.x, tip.y, b.x, b.y)
    };
    let wing = |back: f64, side: f64| polygon(&[tip, at(back, s * side), at(back, -s * side)]);
    let bar = |back: f64| {
        let (a, b) = (at(back, s * 0.45), at(back, -s * 0.45));
        d!("M{} {}L{} {}", a.x, a.y, b.x, b.y)
    };
    let foot = || {
        let (q, a, b) = (at(s, 0.), at(0., s * 0.5), at(0., -s * 0.5));
        d!("M{} {}L{} {}L{} {}M{} {}L{} {}", a.x, a.y, q.x, q.y, b.x, b.y, tip.x, tip.y, q.x, q.y)
    };
    let ring = |back: f64, r: f64| {
        let c = at(back, 0.);
        ellipse(c.x, c.y, r, r)
    };
    let hollow = Ink { fill: Some(p.paper), stroke: Some(p.color), width: Some(p.width), ..Ink::default() };
    match end {
        Tip::None => {}
        Tip::Arrow => match p.head {
            ArrowHead::Line => dr.path(chevron(0.42), stroke),
            ArrowHead::Open => dr.path(wing(s, 0.4), paper),
            ArrowHead::Filled => dr.path(
                polygon(&[tip, at(s, s * 0.4), at(s * 0.85, 0.), at(s, -s * 0.4)]),
                Ink { fill: Some(p.color), width: Some(p.width * 0.5), cap: None, ..stroke },
            ),
        },
        Tip::OpenArrow => dr.path(chevron(0.45), stroke),
        Tip::Triangle => dr.path(wing(s, 0.55), paper),
        Tip::Diamond | Tip::OpenDiamond => {
            let corners = [tip, at(s * 0.8, s * 0.42), at(s * 1.6, 0.), at(s * 0.8, -s * 0.42)];
            let fill = if end == Tip::Diamond { p.color } else { p.paper };
            dr.path(polygon(&corners), Ink { fill: Some(fill), ..stroke });
        }
        Tip::Circle => dr.path(ring(s * 0.3, s * 0.3), Ink { fill: Some(p.color), ..hollow }),
        Tip::Cross => {
            let (c, r) = (at(s * 0.45, 0.), s * 0.3);
            let mut path = d!("M{} {}L{} {}", c.x - r, c.y - r, c.x + r, c.y + r);
            path += &d!("M{} {}L{} {}", c.x + r, c.y - r, c.x - r, c.y + r);
            dr.path(path, stroke);
        }
        Tip::One => dr.path(bar(s * 0.45) + &bar(s * 0.85), line),
        Tip::ZeroOne => {
            dr.path(bar(s * 0.45), line);
            dr.path(ring(s * 1.15, s * 0.28), hollow);
        }
        Tip::Many => dr.path(foot(), line),
        Tip::OneMany => dr.path(foot() + &bar(s * 1.3), line),
        Tip::ZeroMany => {
            dr.path(foot(), line);
            dr.path(ring(s * 1.6, s * 0.28), hollow);
        }
    }
}
