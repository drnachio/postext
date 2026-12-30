//! Lines from one box to others: straight, with square bends or as a tree
//! with a shared bar, and the marks at their ends.
use crate::{
    Color, Point, Rect,
    paint::{Blend, Cap, Ink, Join, PathElement, Pen, Shape, Winding, faded, outline},
    style::{array, dim},
};
use serde_json::Value;
use std::sync::Arc;

const EPS: f64 = 0.01;
/// Part of the arrow that the line enters.
const ARROW_INSET: f64 = 0.6;
const ARROW_WIDTH: f64 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Side {
    Top,
    Bottom,
    Left,
    Right,
}
use Side::{Bottom, Left, Right, Top};

impl Side {
    fn read(v: &Value, start_right: bool) -> Option<Self> {
        Some(match v.as_str()? {
            "top" => Top,
            "bottom" => Bottom,
            "left" => Left,
            "right" => Right,
            "start" if start_right => Right,
            "start" => Left,
            "end" if start_right => Left,
            "end" => Right,
            _ => return None,
        })
    }
    fn vertical(self) -> bool {
        matches!(self, Top | Bottom)
    }
    fn opposite(self) -> Self {
        match self {
            Top => Bottom,
            Bottom => Top,
            Left => Right,
            Right => Left,
        }
    }
    /// The side of `a` that looks at `b`.
    fn facing(a: Rect, b: Rect) -> Self {
        let (down, up) = (b.y - a.bottom(), a.y - b.bottom());
        let (right, left) = (b.x - a.right(), a.x - b.right());
        let (v, h) = (down.max(up), right.max(left));
        if v > 0. || h > 0. {
            return match (v >= h, down >= up, right >= left) {
                (true, true, _) => Bottom,
                (true, false, _) => Top,
                (_, _, true) => Right,
                _ => Left,
            };
        }
        let (dx, dy) = (b.center().x - a.center().x, b.center().y - a.center().y);
        match (dy.abs() >= dx.abs(), dy >= 0., dx >= 0.) {
            (true, true, _) => Bottom,
            (true, false, _) => Top,
            (_, _, true) => Right,
            _ => Left,
        }
    }
}

/// An end of a connector and the box it touches. A point of a picture is a
/// box without a size.
pub(in crate::layout) struct End<'a> {
    pub bounds: Rect,
    pub spec: &'a Value,
}

/// What every line of a connector shares.
struct Lines<'a> {
    e: &'a Value,
    dpi: f64,
    em: f64,
    start_right: bool,
    color: Color,
    width: f64,
    size: f64,
    marks: Vec<(Mark, Point, f64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Dot,
    Arrow,
    Ring,
    Bar,
}

impl Mark {
    fn read(v: &Value) -> Option<Self> {
        Some(match v.as_str()? {
            "dot" => Self::Dot,
            "arrow" => Self::Arrow,
            "ring" => Self::Ring,
            "bar" => Self::Bar,
            _ => return None,
        })
    }
}

/// The points of a line that change it, by their position.
fn bends(points: &[Point]) -> Vec<usize> {
    let mut out: Vec<usize> = vec![];
    for (i, p) in points.iter().enumerate() {
        let same = |&j: &usize| (points[j].x - p.x).abs() < EPS && (points[j].y - p.y).abs() < EPS;
        if !out.last().is_some_and(same) {
            out.push(i);
        }
    }
    for i in (1..out.len().saturating_sub(1)).rev() {
        let [a, b, c] = [i - 1, i, i + 1].map(|k| points[out[k]]);
        let (u, v) = (Point::new(b.x - a.x, b.y - a.y), Point::new(c.x - b.x, c.y - b.y));
        if (u.x * v.y - u.y * v.x).abs() < EPS && u.x * v.x + u.y * v.y > 0. {
            out.remove(i);
        }
    }
    out
}

/// A line through some points, with its bends rounded.
fn polyline(points: &[Point], radius: f64, out: &mut Vec<PathElement>) {
    let points: Vec<_> = bends(points).into_iter().map(|i| points[i]).collect();
    let [first, .., last] = points[..] else { return };
    let long = |a: Point, b: Point| a.distance_squared(b).sqrt();
    out.push(PathElement::Move(first));
    for (i, trio) in points.windows(3).enumerate() {
        let [a, b, c] = [trio[0], trio[1], trio[2]];
        let (before, after) = (long(a, b), long(b, c));
        let room = if i > 0 { before / 2. } else { before };
        let r = radius.min(room).min(if i + 3 < points.len() { after / 2. } else { after }).max(0.);
        if r < EPS {
            out.push(PathElement::Line(b));
            continue;
        }
        let on = |p: Point, length: f64, by: f64| {
            Point::new(b.x + (p.x - b.x) / length * by, b.y + (p.y - b.y) / length * by)
        };
        out.push(PathElement::Line(on(a, before, r)));
        let near = r * (1. - outline::KAPPA);
        out.push(PathElement::Cubic(on(a, before, near), on(c, after, near), on(c, after, r)));
    }
    out.push(PathElement::Line(last));
}

impl Lines<'_> {
    fn gap(&self, end: &End<'_>) -> f64 {
        dim(&end.spec["gap"], self.dpi, self.em, 0.).max(0.)
    }
    fn written(&self, end: &End<'_>) -> Option<Side> {
        Side::read(&end.spec["side"], self.start_right)
    }
    fn side(&self, end: &End<'_>, other: Rect) -> Side {
        self.written(end).unwrap_or_else(|| Side::facing(end.bounds, other))
    }
    /// A point of a picture that no side was written for.
    fn free(&self, end: &End<'_>) -> bool {
        end.bounds.width == 0. && end.bounds.height == 0. && self.written(end).is_none()
    }
    fn point(&self, end: &End<'_>, side: Side) -> Point {
        let r = end.bounds;
        let at = super::geometry::fraction(&end.spec["at"]).unwrap_or(0.5);
        let gap = self.gap(end);
        let across = r.x + if self.start_right { 1. - at } else { at } * r.width;
        match side {
            Top => Point::new(across, r.y - gap),
            Bottom => Point::new(across, r.bottom() + gap),
            Left => Point::new(r.x - gap, r.y + at * r.height),
            Right => Point::new(r.right() + gap, r.y + at * r.height),
        }
    }
    /// How far the line stays from the tip of a mark.
    fn inset(&self, mark: Mark) -> f64 {
        let half = self.width.min(self.size) / 2.;
        let rim = ((self.size / 2.).powi(2) - half * half).max(0.).sqrt();
        match mark {
            Mark::Arrow if self.color.a < 255 => self.size,
            Mark::Arrow => self.size * ARROW_INSET,
            Mark::Ring => rim,
            Mark::Bar => self.width / 2.,
            Mark::Dot if self.color.a < 255 => rim,
            Mark::Dot => 0.,
        }
    }
    /// Mark one end of a line and draw the line back from the mark.
    fn cap(&mut self, points: &mut [Point], last: bool, mark: Option<Mark>) {
        let kept = bends(points);
        let (Some(mark), true) = (mark, kept.len() > 1) else { return };
        let (tip, from) = if last { (kept[kept.len() - 1], kept[kept.len() - 2]) } else { (kept[0], kept[1]) };
        let (at, from) = (points[tip], points[from]);
        let angle = (at.y - from.y).atan2(at.x - from.x);
        self.marks.push((mark, at, angle));
        let back = self.inset(mark).min(at.distance_squared(from).sqrt());
        if back > 0. {
            points[tip] = Point::new(at.x - angle.cos() * back, at.y - angle.sin() * back);
        }
    }

    fn pair(&self, from: &End<'_>, to: &End<'_>, straight: bool, trunk: f64) -> Vec<Point> {
        let mut start = self.side(from, to.bounds);
        let mut end = self.side(to, from.bounds);
        // The line reaches a point on the axis it leaves the other end by.
        let arriving = |p: Point, other: Side, q: Point| match other.vertical() {
            true if q.y <= p.y => Top,
            true => Bottom,
            false if q.x <= p.x => Left,
            false => Right,
        };
        if self.free(to) && !self.free(from) {
            end = arriving(to.bounds.origin(), start, self.point(from, start));
        } else if self.free(from) && !self.free(to) {
            start = arriving(from.bounds.origin(), end, self.point(to, end));
        }
        let (a, b) = (self.point(from, start), self.point(to, end));
        if straight {
            return vec![a, b];
        }
        match (start.vertical(), end.vertical()) {
            (true, true) => {
                let y = a.y + trunk * (b.y - a.y);
                vec![a, Point::new(a.x, y), Point::new(b.x, y), b]
            }
            (false, false) => {
                let x = a.x + trunk * (b.x - a.x);
                vec![a, Point::new(x, a.y), Point::new(x, b.y), b]
            }
            (true, false) => vec![a, Point::new(a.x, b.y), b],
            (false, true) => vec![a, Point::new(b.x, a.y), b],
        }
    }

    /// A trunk from the first end to a bar, and a line from it to each other.
    fn tree(&mut self, from: &End<'_>, to: &[End<'_>], trunk: f64) -> Vec<Vec<Point>> {
        let (head, foot) = (Mark::read(&self.e["startCap"]), Mark::read(&self.e["endCap"]));
        let all = to.iter().map(|e| e.bounds).reduce(Rect::union).unwrap_or_default();
        let side = self.side(from, all);
        let parent = self.point(from, side);
        let away = if matches!(side, Bottom | Right) { 1. } else { -1. };
        let along = |p: Point| if side.vertical() { p.y * away } else { p.x * away };
        let across = |p: Point| if side.vertical() { p.x } else { p.y };
        let mut ends = vec![parent];
        for e in to {
            let side = if self.free(e) { side.opposite() } else { self.side(e, from.bounds) };
            ends.push(self.point(e, side));
        }
        let reach = ends[1..].iter().map(|&k| along(k) - along(parent)).fold(f64::INFINITY, f64::min);
        let bar = along(parent) + trunk * reach;
        let on_bar = |c: f64| if side.vertical() { Point::new(c, bar * away) } else { Point::new(bar * away, c) };
        let mark = |i: usize| if i == 0 { head } else { foot };
        // The two outermost ends hang from the ends of the bar.
        let (mut low, mut high) = (0, 0);
        for (i, &p) in ends.iter().enumerate() {
            if across(p) < across(ends[low]) - EPS {
                low = i;
            }
            if across(p) > across(ends[high]) + EPS {
                high = i;
            }
        }
        let mut lines = vec![];
        if (bar - along(parent)).abs() < EPS || low == high {
            // Along the side of the parent there is no bar.
            let alone = low == high && (bar - along(parent)).abs() >= EPS;
            for &child in &ends[1..] {
                let mut line = if alone {
                    vec![parent, on_bar(across(parent)), child]
                } else {
                    vec![on_bar(across(child)), child]
                };
                self.cap(&mut line, false, head);
                self.cap(&mut line, true, foot);
                lines.push(line);
            }
            return lines;
        }
        let [a, b] = [ends[low], ends[high]];
        let mut main = vec![a, on_bar(across(a)), on_bar(across(b)), b];
        self.cap(&mut main, false, mark(low));
        self.cap(&mut main, true, mark(high));
        lines.push(main);
        for (i, &p) in ends.iter().enumerate() {
            if i != low && i != high && (along(p) - bar).abs() >= EPS {
                let mut drop = vec![on_bar(across(p)), p];
                self.cap(&mut drop, true, mark(i));
                lines.push(drop);
            }
        }
        lines
    }

    fn pen(&self) -> Pen {
        Pen { color: self.color, width: self.width, dash: Arc::default(), cap: Cap::Butt, join: Join::Miter }
    }

    fn mark(&self, (mark, at, angle): (Mark, Point, f64)) -> Shape {
        let (sin, cos) = angle.sin_cos();
        let size = self.size;
        let disc = |r: f64| outline::ellipse(Rect::new(at.x - r, at.y - r, 2. * r, 2. * r));
        // The width of a mark's own line.
        let width = if self.width > 0. { self.width } else { size / 10. };
        match mark {
            Mark::Dot => filled(disc(size / 2.), self.color),
            Mark::Ring => {
                let width = width.min(size);
                drawn(disc(((size - width) / 2.).max(0.)), Pen { width, ..self.pen() })
            }
            Mark::Bar => {
                let half = size / 2.;
                let ends = [half, -half].map(|h| Point::new(at.x - sin * h, at.y + cos * h));
                drawn(vec![PathElement::Move(ends[0]), PathElement::Line(ends[1])], Pen { width, ..self.pen() })
            }
            Mark::Arrow => {
                let base = Point::new(at.x - cos * size, at.y - sin * size);
                let half = size * ARROW_WIDTH / 2.;
                let corner = |h: f64| PathElement::Line(Point::new(base.x - sin * h, base.y + cos * h));
                filled(vec![PathElement::Move(at), corner(half), corner(-half), PathElement::Close], self.color)
            }
        }
    }
}

fn filled(path: Vec<PathElement>, color: Color) -> Shape {
    let fill = Some(Ink::Solid(color));
    Shape { path: path.into(), fill, winding: Winding::NonZero, pen: None, opacity: 1., blend: Blend::Normal }
}
fn drawn(path: Vec<PathElement>, pen: Pen) -> Shape {
    let pen = Some(pen);
    Shape { path: path.into(), fill: None, winding: Winding::NonZero, pen, opacity: 1., blend: Blend::Normal }
}

/// The look of a line drawn through points that are known.
pub(in crate::layout) struct Stroke {
    pub color: Color,
    pub width: f64,
    pub dash: Vec<f64>,
    /// Size of the marks at the ends.
    pub size: f64,
}

/// A line through some points, with the marks named for its ends.
pub(in crate::layout) fn line(points: &mut [Point], look: &Stroke, caps: [&Value; 2]) -> Vec<Shape> {
    let Stroke { color, width, size, .. } = *look;
    let e = &Value::Null;
    let mut lines = Lines { e, dpi: 1., em: 1., start_right: false, color, width, size, marks: vec![] };
    lines.cap(points, false, Mark::read(caps[0]));
    lines.cap(points, true, Mark::read(caps[1]));
    let mut path = vec![];
    polyline(points, 0., &mut path);
    let mut shapes = vec![];
    if !path.is_empty() {
        shapes.push(drawn(path, Pen { dash: look.dash.as_slice().into(), ..lines.pen() }));
    }
    shapes.extend(lines.marks.iter().map(|&m| lines.mark(m)));
    shapes
}

/// The lengths of a pattern, or none when it leaves a line whole.
pub(in crate::layout) fn dashes(written: &Value, dpi: f64, em: f64) -> Vec<f64> {
    let mut dash: Vec<f64> = array(written).iter().map(|d| dim(d, dpi, em, 0.).max(0.)).collect();
    if dash.iter().all(|d| *d == 0.) {
        dash.clear();
    } else if dash.len() % 2 == 1 {
        dash.extend_from_within(..);
    }
    dash
}

/// The line of a connector and its marks, on the sheet.
pub(in crate::layout) fn connector(
    e: &Value,
    from: &End<'_>,
    to: &[End<'_>],
    (dpi, em): (f64, f64),
    start_right: bool,
    color: Color,
) -> (Vec<Shape>, Vec<crate::vdt::ConnectorMark>) {
    let px = |v: &Value, default: f64| dim(v, dpi, em, default).max(0.);
    let width = px(&e["width"], dpi / 96.);
    let color = faded(color, e["opacity"].as_f64().map_or(1., |v| v.clamp(0., 1.)));
    let size = px(&e["capSize"], 3. * width);
    let mut lines = Lines { e, dpi, em, start_right, color, width, size, marks: vec![] };
    let trunk = e["trunk"].as_f64().map_or(0.5, |v| v.clamp(0., 1.));
    let straight = e["routing"] == "straight";
    let drawn_lines = if to.is_empty() {
        vec![]
    } else if e["routing"] == "tree" {
        lines.tree(from, to, trunk)
    } else {
        let (head, foot) = (Mark::read(&e["startCap"]), Mark::read(&e["endCap"]));
        let route = |end: &End<'_>| {
            let mut line = lines.pair(from, end, straight, trunk);
            lines.cap(&mut line, false, head);
            lines.cap(&mut line, true, foot);
            line
        };
        to.iter().map(route).collect()
    };
    let radius = if straight { 0. } else { px(&e["radius"], 0.) };
    let mut path = vec![];
    for line in &drawn_lines {
        polyline(line, radius, &mut path);
    }
    let dash = dashes(&e["dash"], dpi, em);
    let join = if radius > 0. { Join::Round } else { Join::Miter };
    let mut shapes = vec![];
    if !path.is_empty() {
        shapes.push(drawn(path, Pen { dash: dash.into(), join, ..lines.pen() }));
    }
    let mut markers = Vec::with_capacity(lines.marks.len());
    // Lines that leave a box by the same point share its mark.
    let mut seen = std::collections::BTreeSet::new();
    for &(mark, at, angle) in &lines.marks {
        let near = |v: f64, by: f64| (v * by).round() as i64;
        if seen.insert((mark as u8, near(at.x, 100.), near(at.y, 100.), near(angle, 1000.))) {
            let shape = lines.mark((mark, at, angle));
            let kind = match mark {
                Mark::Dot => "dot",
                Mark::Arrow => "arrow",
                Mark::Ring => "ring",
                Mark::Bar => "bar",
            };
            markers.push(crate::vdt::ConnectorMark {
                kind,
                point: at,
                angle,
                size,
                color,
                width: shape.pen.as_ref().map(|p| p.width),
            });
            shapes.push(shape);
        }
    }
    (shapes, markers)
}
