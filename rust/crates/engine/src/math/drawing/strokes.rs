//! Rules, frames and enclosures as filled outlines, in thousandths of an em.
use super::fixed;
use crate::{Point, paint::PathElement};
use PathElement::*;
use std::f64::consts::{PI, TAU};

type Path = Vec<PathElement>;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Dash {
    Solid,
    Dashed,
    Dotted,
}
impl Dash {
    pub fn named(name: &str) -> Self {
        match name {
            "dashed" => Self::Dashed,
            "dotted" => Self::Dotted,
            _ => Self::Solid,
        }
    }
}
fn at(x: f64, y: f64) -> Point {
    Point::new(fixed(x, 1000.), fixed(y, 1000.))
}
fn polygon(out: &mut Path, points: impl IntoIterator<Item = Point>) {
    for (i, p) in points.into_iter().enumerate() {
        let p = at(p.x, p.y);
        out.push(if i == 0 { Move(p) } else { Line(p) })
    }
    out.push(Close)
}
fn quad(out: &mut Path, a: Point, b: Point, width: f64, extra: f64) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    let (ux, uy) = if len > 0. { (dx / len, dy / len) } else { (1., 0.) };
    let (nx, ny) = (-uy * width / 2., ux * width / 2.);
    let a = Point::new(a.x - ux * extra, a.y - uy * extra);
    let b = Point::new(b.x + ux * extra, b.y + uy * extra);
    let n = Point::new(nx, ny);
    polygon(out, [a + n, b + n, b - n, a - n])
}
fn ellipse(out: &mut Path, c: Point, rx: f64, ry: f64, back: bool) {
    const K: f64 = 0.5522847498;
    let ry = if back { -ry } else { ry };
    let (kx, ky) = (rx * K, ry * K);
    let p = |x: f64, y: f64| at(c.x + x, c.y + y);
    out.extend([
        Move(p(rx, 0.)),
        Cubic(p(rx, ky), p(kx, ry), p(0., ry)),
        Cubic(p(-kx, ry), p(-rx, ky), p(-rx, 0.)),
        Cubic(p(-rx, -ky), p(-kx, -ry), p(0., -ry)),
        Cubic(p(kx, -ry), p(rx, -ky), p(rx, 0.)),
        Close,
    ])
}
/// The ring of a stroked ellipse.
pub(super) fn ring(c: Point, rx: f64, ry: f64, width: f64) -> Path {
    let mut out = vec![];
    let o = width / 2.;
    if rx < 0. || ry < 0. {
        return out;
    }
    ellipse(&mut out, c, rx + o, ry + o, false);
    if rx > o && ry > o {
        ellipse(&mut out, c, rx - o, ry - o, true)
    }
    out
}
pub(super) fn segment(a: Point, b: Point, width: f64, dash: Dash) -> Path {
    let step = 2. * width;
    match dash {
        Dash::Solid if a != b => {
            let mut out = vec![];
            quad(&mut out, a, b, width, 0.);
            out
        }
        Dash::Solid => vec![],
        Dash::Dashed => broken(a, b, width, [step, step], 0.),
        Dash::Dotted => broken(a, b, width, [0., step], 0.),
    }
}
/// One side of a border, its dashes spread to end where it does.
pub(super) fn side(a: Point, b: Point, width: f64, dash: Dash) -> Path {
    let len = (b.x - a.x).hypot(b.y - a.y);
    let pattern = if dash == Dash::Dotted {
        [1., fixed(len / (len / (2. * width)).ceil() - 2., 10.)]
    } else {
        let m = len / (4. * ((len - width) / (4. * width)).ceil() + 1.);
        [fixed(m, 10.), fixed(3. * m, 10.)]
    };
    broken(a, b, width, pattern, width / 2.)
}
fn broken(a: Point, b: Point, width: f64, [on, off]: [f64; 2], extra: f64) -> Path {
    let mut out = vec![];
    let len = (b.x - a.x).hypot(b.y - a.y);
    let (ux, uy) = if len > 0. { ((b.x - a.x) / len, (b.y - a.y) / len) } else { (1., 0.) };
    let at = |s: f64| Point::new(a.x + ux * s, a.y + uy * s);
    let mut s = 0.;
    // A dash finer than the pen would never end.
    while s <= len && off > 0. && out.len() < 60_000 {
        if on == 0. {
            ellipse(&mut out, at(s), width / 2., width / 2., false)
        } else {
            quad(&mut out, at(s), at(len.min(s + on)), width, extra)
        }
        s += on;
        s += off
    }
    out
}
/// The outline of a stroked rectangle, given by its corner and its sides.
pub(super) fn frame([x, y, w, h]: [f64; 4], width: f64, dash: Dash) -> Path {
    let mut out = vec![];
    if w < 0. || h < 0. {
        return out;
    }
    let p = Point::new;
    if dash != Dash::Solid {
        let corners = [p(x, y), p(x + w, y), p(x + w, y + h), p(x, y + h)];
        for i in 0..4 {
            out.extend(segment(corners[i], corners[(i + 1) % 4], width, dash))
        }
        return out;
    }
    let o = width / 2.;
    polygon(&mut out, [p(x - o, y - o), p(x + w + o, y - o), p(x + w + o, y + h + o), p(x - o, y + h + o)]);
    if w > width && h > width {
        polygon(&mut out, [p(x + o, y + o), p(x + o, y + h - o), p(x + w - o, y + h - o), p(x + w - o, y + o)])
    }
    out
}
/// Points of an arc of an ellipse, without the first one.
pub(super) fn arc(a: Point, mut rx: f64, mut ry: f64, sweep: bool, b: Point) -> Vec<Point> {
    if rx == 0. || ry == 0. || a == b {
        return vec![b];
    }
    let (dx, dy) = ((a.x - b.x) / 2., (a.y - b.y) / 2.);
    let far = dx * dx / (rx * rx) + dy * dy / (ry * ry);
    if far > 1. {
        rx *= far.sqrt();
        ry *= far.sqrt()
    }
    let part = rx * rx * dy * dy + ry * ry * dx * dx;
    let mut k = ((rx * rx * ry * ry - part) / part).max(0.).sqrt();
    if !sweep {
        k = -k
    }
    let (cx, cy) = (k * rx * dy / ry, -k * ry * dx / rx);
    let centre = Point::new(cx + (a.x + b.x) / 2., cy + (a.y + b.y) / 2.);
    let turn = |u: Point, v: Point| (u.x * v.y - u.y * v.x).atan2(u.x * v.x + u.y * v.y);
    let first = Point::new((dx - cx) / rx, (dy - cy) / ry);
    let last = Point::new((-dx - cx) / rx, (-dy - cy) / ry);
    let from = turn(Point::new(1., 0.), first);
    let mut angle = turn(first, last);
    if !sweep && angle > 0. {
        angle -= TAU
    } else if sweep && angle < 0. {
        angle += TAU
    }
    let n = (angle.abs() / (PI / 16.)).ceil().max(2.);
    let mut out = vec![];
    for i in 1..n as usize {
        let t = from + angle * i as f64 / n;
        out.push(Point::new(rx * t.cos() + centre.x, ry * t.sin() + centre.y))
    }
    out.push(b);
    out
}
fn dot(c: Point, r: f64) -> Vec<Point> {
    (0..24).map(|i| TAU * f64::from(i) / 24.).map(|t| Point::new(c.x + r * t.cos(), c.y + r * t.sin())).collect()
}
fn area(points: &[Point]) -> f64 {
    let next = points.iter().cycle().skip(1);
    points.iter().zip(next).map(|(p, q)| p.x * q.y - q.x * p.y).sum::<f64>() / 2.
}
/// The area of a stroked line of several points. Without round joins the
/// corners are mitred.
pub(super) fn line(points: &[Point], closed: bool, width: f64, round_joins: bool, round_caps: bool) -> Path {
    let mut pts = points.to_vec();
    pts.dedup();
    if closed && pts.len() > 2 && pts.first() == pts.last() {
        pts.pop();
    }
    let half = width / 2.;
    let mut all: Vec<Vec<Point>> = vec![];
    let count = pts.len();
    if count > 1 {
        let n = if closed { count } else { count - 1 };
        let along: Vec<Point> = (0..n)
            .map(|i| {
                let (p, q) = (pts[i], pts[(i + 1) % count]);
                let len = (q.x - p.x).hypot(q.y - p.y);
                Point::new((q.x - p.x) / len, (q.y - p.y) / len)
            })
            .collect();
        for (i, u) in along.iter().enumerate() {
            let (p, q) = (pts[i], pts[(i + 1) % count]);
            let side = Point::new(-u.y * half, u.x * half);
            all.push(vec![p + side, q + side, q - side, p - side])
        }
        for i in usize::from(!closed)..n {
            let (v, a, b) = (pts[i], along[(i + n - 1) % n], along[i]);
            let cross = a.x * b.y - a.y * b.x;
            if cross.abs() < 1e-9 && a.x * b.x + a.y * b.y > 0. {
                continue;
            }
            if round_joins {
                all.push(dot(v, half));
                continue;
            }
            let s = if cross > 0. { -1. } else { 1. };
            let (n1, n2) = (Point::new(-a.y * s, a.x * s), Point::new(-b.y * s, b.x * s));
            let to = |n: Point, k: f64| Point::new(v.x + n.x * k, v.y + n.y * k);
            let m = n1 + n2;
            let square = m.x * m.x + m.y * m.y;
            let mut corner = vec![v, to(n1, half)];
            if square > 1e-12 && 2. / square.sqrt() <= 4. {
                corner.push(to(m, width / square))
            }
            corner.push(to(n2, half));
            all.push(corner)
        }
    }
    if !closed && round_caps && count > 0 {
        all.push(dot(pts[0], half));
        all.push(dot(pts[count - 1], half))
    }
    let mut out = vec![];
    for mut p in all {
        let size = area(&p);
        if size.abs() > 1e-9 {
            if size < 0. {
                p.reverse()
            }
            polygon(&mut out, p)
        }
    }
    out
}
