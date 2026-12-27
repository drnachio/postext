//! Boxes, strikes and arrows around a formula.
use super::*;
use std::f64::consts::{FRAC_PI_2, PI};
use strokes::{Dash, frame, line, ring, segment};

/// What a style attribute draws around a box. Sides are in the order top,
/// right, bottom, left.
#[derive(Default)]
pub(super) struct Edge {
    pub back: Option<[u8; 3]>,
    padding: [f64; 4],
    width: [f64; 4],
    dash: Option<Dash>,
    fill: Option<[u8; 3]>,
}
impl Edge {
    pub fn read(css: &str, length: impl Fn(&str) -> f64) -> Self {
        let mut out = Self::default();
        for (key, value) in css.split(';').filter_map(|s| s.split_once(':')) {
            let (key, value) = (key.trim(), value.trim());
            let (name, side) = match key.split_once('-') {
                Some((name, side)) => match ["top", "right", "bottom", "left"].iter().position(|s| *s == side) {
                    Some(i) => (name, i..i + 1),
                    None => (key, 0..4),
                },
                None => (key, 0..4),
            };
            match name {
                "background" | "background-color" => out.back = color::read(value),
                "padding" => out.padding[side].fill(length(value).max(0.)),
                "border" => {
                    let mut width = 0.;
                    for word in value.split_whitespace() {
                        if word.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
                            width = length(word).max(0.)
                        } else if matches!(word, "solid" | "dashed" | "dotted") {
                            out.dash = Some(Dash::named(word))
                        } else if let Some(c) = color::read(word) {
                            out.fill = Some(c)
                        }
                    }
                    let none = value.split_whitespace().any(|w| w == "none");
                    out.width[side].fill(if none { 0. } else { width })
                }
                _ => {}
            }
        }
        out
    }
    pub fn room(&self) -> [f64; 4] {
        std::array::from_fn(|i| self.padding[i] + self.width[i])
    }
    pub fn draw(&self, b: &Boxed, fill: MathFill) -> Vec<Ink> {
        const FUZZ: f64 = 0.005;
        let fill = self.fill.map_or(fill, MathFill::Rgb);
        let dash = self.dash.unwrap_or(Dash::Solid);
        let [w, h, d] = [b.w, b.h, b.d].map(|v| v + FUZZ);
        let [top, right, bottom, left] = self.width;
        let outer = [(-FUZZ, h), (w, h), (w, -d), (-FUZZ, -d)];
        let inner = [(left - FUZZ, h - top), (w - right, h - top), (w - right, bottom - d), (left - FUZZ, bottom - d)];
        let at = |(x, y): (f64, f64)| Point::new(pos(x - b.dx), pos(y));
        let mut out = Boxed::default();
        for (i, (from, to)) in [(0, 1), (2, 1), (3, 2), (3, 0)].into_iter().enumerate() {
            if self.width[i] == 0. {
                continue;
            }
            let path = if dash == Dash::Solid {
                let [p, q, r, s] = [outer[from], outer[to], inner[to], inner[from]].map(at);
                let mut path = vec![PathElement::Move(p)];
                path.extend([q, r, s].map(PathElement::Line));
                path.push(PathElement::Close);
                path
            } else {
                let mid = |i: usize| ((outer[i].0 + inner[i].0) / 2., (outer[i].1 + inner[i].1) / 2.);
                strokes::side(at(mid(from)), at(mid(to)), pos(self.width[i]), dash)
            };
            out.mark(Shape::Path(path.into()), fill)
        }
        out.ink
    }
}
fn known(name: &str) -> bool {
    matches!(
        name,
        "top"
            | "right"
            | "bottom"
            | "left"
            | "actuarial"
            | "madruwb"
            | "updiagonalstrike"
            | "downdiagonalstrike"
            | "horizontalstrike"
            | "verticalstrike"
            | "box"
            | "roundedbox"
            | "circle"
            | "phasorangle"
            | "longdiv"
            | "radical"
    ) || arrow(name).is_some()
}
// Angle, both ends, upright, and the slope of a diagonal.
fn arrow(name: &str) -> Option<(f64, bool, bool, f64)> {
    Some(match name.strip_suffix("arrow")? {
        "up" => (-FRAC_PI_2, false, true, 0.),
        "down" => (FRAC_PI_2, false, true, 0.),
        "right" => (0., false, false, 0.),
        "left" => (PI, false, false, 0.),
        "updown" => (FRAC_PI_2, true, true, 0.),
        "leftright" => (0., true, false, 0.),
        "updiagonal" | "northeast" => (0., false, false, -1.),
        "southeast" => (0., false, false, 1.),
        "northwest" => (PI, false, false, 1.),
        "southwest" => (PI, false, false, -1.),
        "northeastsouthwest" => (0., true, false, -1.),
        "northwestsoutheast" => (0., true, false, 1.),
        _ => return None,
    })
}
fn covers(name: &str) -> &'static [&'static str] {
    match name {
        "actuarial" => &["top", "right"],
        "madruwb" => &["bottom", "right"],
        "box" => &["left", "right", "top", "bottom"],
        "phasorangle" => &["bottom"],
        "uparrow" => &["verticalstrike"],
        "rightarrow" | "leftarrow" => &["horizontalstrike"],
        "updownarrow" => &["verticalstrike", "uparrow", "downarrow"],
        "leftrightarrow" => &["horizontalstrike", "leftarrow", "rightarrow"],
        "updiagonalarrow" => &["updiagonalstrike", "northeastarrow"],
        "northeastarrow" => &["updiagonalstrike", "updiagonalarrow"],
        "southeastarrow" | "northwestarrow" => &["downdiagonalstrike"],
        "southwestarrow" => &["updiagonalstrike"],
        "northeastsouthwestarrow" => &["updiagonalstrike", "northeastarrow", "updiagonalarrow", "southwestarrow"],
        "northwestsoutheastarrow" => &["downdiagonalstrike", "northwestarrow", "southeastarrow"],
        _ => &[],
    }
}
struct Pen {
    thick: f64,
    pad: f64,
    head: [f64; 3],
}
impl Style<'_> {
    pub(super) fn enclosed(self, n: &Node) -> Result<Boxed> {
        let size = |key, usual| n.attribute(key).map_or(usual, |v| self.length(v, usual));
        let mut head = [4., 2., 1.];
        for (slot, v) in head.iter_mut().zip(n.attribute("data-arrowhead").unwrap_or("").split_whitespace()) {
            *slot = v.parse().ok().filter(|v: &f64| v.abs() < 1e4).unwrap_or(*slot)
        }
        let pen = Pen { thick: size("data-thickness", 0.067), pad: size("data-padding", 0.2), head };
        let mut names: Vec<&str> = vec![];
        for name in n.attribute("notation").unwrap_or("longdiv").split_whitespace() {
            if known(name) && !names.contains(&name) {
                names.push(name)
            }
        }
        for name in names.clone() {
            if names.contains(&name) {
                names.retain(|k| !covers(name).contains(k))
            }
        }
        let body = self.row(&n.children, None)?;
        let own = [body.w, body.h, body.d];
        let mut room = [0_f64; 4];
        for name in names.iter().filter(|n| **n != "radical") {
            for (slot, v) in room.iter_mut().zip(pen.room(name, own)) {
                *slot = slot.max(v)
            }
        }
        let mut out = Boxed::empty();
        let body = if names.contains(&"radical") {
            let root = self.radical(body, None, n.tex.is(Tex::DISPLAY))?;
            let more = [root.h - own[1], 0., root.d - own[2], root.w - own[0]];
            for (slot, v) in room.iter_mut().zip(more) {
                *slot = slot.max(v)
            }
            out.draw(root, room[3] - more[3], 0.);
            None
        } else {
            Some(body)
        };
        let [top, right, bottom, left] = room;
        (out.w, out.h, out.d) = (left + own[0] + right, own[1] + top, own[2] + bottom);
        if let Some(body) = body {
            out.draw(body, left, 0.)
        }
        for name in names {
            let box_size = [out.w, out.h, out.d];
            for path in pen.draw(name, box_size, own, room) {
                if !path.is_empty() {
                    out.mark(Shape::Path(path.into()), self.fill)
                }
            }
        }
        Ok(out)
    }
}
type Path = Vec<PathElement>;
impl Pen {
    /// Space a notation needs above, right, below and left.
    fn room(&self, name: &str, [w, h, d]: [f64; 3]) -> [f64; 4] {
        let (p, t) = (self.pad, self.thick);
        let [hx, hy, hd] = self.head;
        let one = p + t;
        let point = p.max(t * (hx + hd + 1.));
        if arrow(name).is_some_and(|a| a.3 != 0.) {
            let (x, y) = self.diagonal(w, h + d);
            let a = (h + d + 2. * y).atan2(w + 2. * x);
            let (b, reach) = (hy.atan2(hx + hd), (hx + hd).hypot(hy));
            let up = y + if b > a { t * reach * (b - a).sin() } else { 0. };
            let side = x + if b > FRAC_PI_2 - a { t * reach * (b + a - FRAC_PI_2).sin() } else { 0. };
            return [up, side, up, side];
        }
        let high = (t * hy - (h + d) / 2.).max(0.);
        let broad = (t * hy - w / 2.).max(0.);
        match name {
            "top" => [one, 0., 0., 0.],
            "right" => [0., one, 0., 0.],
            "bottom" => [0., 0., one, 0.],
            "left" => [0., 0., 0., one],
            "actuarial" => [one, one, 0., 0.],
            "madruwb" => [0., one, one, 0.],
            "horizontalstrike" => [0., p, 0., p],
            "verticalstrike" => [p, 0., p, 0.],
            "phasorangle" => [p, p / 2., p / 2. + t, 1.5 * p + t],
            "longdiv" => [one, p, p, 2. * p + t / 2.],
            "uparrow" => [point, broad, p, broad],
            "downarrow" => [p, broad, point, broad],
            "updownarrow" => [point, broad, point, broad],
            "rightarrow" => [high, point, high, p],
            "leftarrow" => [high, p, high, point],
            "leftrightarrow" => [high, point, high, point],
            _ => [one; 4],
        }
    }
    fn diagonal(&self, w: f64, h: f64) -> (f64, f64) {
        let r = self.thick * (self.head[0] + self.head[2].max(1.));
        let across = h.hypot(w);
        if across == 0. {
            return (self.pad, self.pad);
        }
        (self.pad.max(r * w / across), self.pad.max(r * h / across))
    }
    fn draw(&self, name: &str, size: [f64; 3], own: [f64; 3], room: [f64; 4]) -> Vec<Path> {
        let [w, h, d] = size;
        let t = self.thick / 2.;
        let thick = pos(self.thick);
        let at = |x: f64, y: f64| Point::new(pos(x), pos(y));
        let rule = |a: Point, b: Point| segment(a, b, thick, Dash::Solid);
        let off = |a: f64, b: f64| if ((a - b) / 2.).abs() > 0.001 { (a - b) / 2. } else { 0. };
        let side = |name: &str| match name {
            "top" => rule(at(0., h - t), at(w, h - t)),
            "right" => rule(at(w - t, -d), at(w - t, h)),
            "bottom" => rule(at(0., t - d), at(w, t - d)),
            _ => rule(at(t, -d), at(t, h)),
        };
        let edges = [w - self.thick, h + d - self.thick];
        if let Some((angle, double, upright, slope)) = arrow(name) {
            let (long, turn, shift) = if slope != 0. {
                let (x, y) = (room[3] + own[0] + room[1], room[0] + own[1] + own[2] + room[2]);
                (x.hypot(y), slope * (y.atan2(x) - angle), (0., 0.))
            } else if upright {
                (h + d, angle, (-off(room[1], room[3]), 0.))
            } else {
                (w, angle, (0., off(room[2], room[0])))
            };
            return vec![self.arrow(size, long, turn, double, shift)];
        }
        match name {
            "top" | "right" | "bottom" | "left" => vec![side(name)],
            "actuarial" => vec![side("top"), side("right")],
            "madruwb" => vec![side("bottom"), side("right")],
            "updiagonalstrike" => vec![rule(at(t, t - d), at(w - t, h - t))],
            "downdiagonalstrike" => vec![rule(at(t, h - t), at(w - t, t - d))],
            "horizontalstrike" => {
                let y = (h - d) / 2. - off(room[2], room[0]);
                vec![rule(at(0., y), at(w, y))]
            }
            "verticalstrike" => {
                let x = w / 2. - off(room[1], room[3]);
                vec![rule(at(x, h), at(x, -d))]
            }
            "box" => vec![frame([pos(t), pos(t - d), pos(edges[0]), pos(edges[1])], thick, Dash::Solid)],
            "roundedbox" => {
                let [x, y, w, h] = [pos(t), pos(t - d), pos(edges[0]), pos(edges[1])];
                let r = pos(self.thick + self.pad);
                vec![line(&round([x, y, w, h], r), true, thick, false, false)]
            }
            "circle" => vec![ring(at(w / 2., (h - d) / 2.), pos(edges[0] / 2.), pos(edges[1] / 2.), thick)],
            "phasorangle" => {
                let cos = (h + d).atan2(1.75 * self.pad).cos();
                let points = [at(w, t - d), at(t + cos * t, t - d), at(cos * (h + d) + t, h - t)];
                vec![line(&points, false, thick, false, true)]
            }
            "longdiv" => {
                let from = at(t, t - d);
                let to = Point::new(from.x, from.y + pos(h + d - 2. * t));
                let mut points = vec![from];
                points.extend(strokes::arc(from, pos(self.pad - t / 2.), pos((h + d) / 2. - 4. * t), true, to));
                points.push(at(w - t, h - t));
                vec![line(&points, false, thick, true, true)]
            }
            _ => vec![],
        }
    }
    fn arrow(&self, [w, h, d]: [f64; 3], long: f64, angle: f64, double: bool, shift: (f64, f64)) -> Path {
        let more = (long - w) / 2.;
        let m = (h - d) / 2.;
        let half = self.thick / 2.;
        let [x, y, dx] = self.head.map(|v| v * self.thick);
        // Every step is rounded by itself, as it is written.
        let mut pen = Point::new(pos(w + more), pos(m));
        let mut points = vec![pen];
        let mut to = |x: f64, y: f64, by: bool| {
            pen = if by { Point::new(pen.x + pos(x), pen.y + pos(y)) } else { Point::new(pos(x), pos(y)) };
            points.push(pen)
        };
        to(-(x + dx), y, true);
        to(dx, half - y, true);
        if double {
            to(x - more, m + half, false);
            to(dx, y - half, true);
            to(-(x + dx), -y, true);
            to(x + dx, -y, true);
            to(-dx, y - half, true);
        } else {
            to(-more, m + half, false);
            to(0., -self.thick, true);
        }
        to(w + more - x, m - half, false);
        to(-dx, half - y, true);
        let turn = fixed(-angle * 180. / PI, 1000.);
        let (sin, cos) = turn.to_radians().sin_cos();
        let centre = Point::new(pos(w / 2.), pos(m));
        let move_by = Point::new(pos(shift.0), pos(shift.1));
        let place = |p: Point| {
            let p = Point::new(p.x - centre.x, p.y - centre.y);
            Point::new(p.x * cos - p.y * sin, p.x * sin + p.y * cos) + centre + move_by
        };
        let mut out: Path = points
            .into_iter()
            .enumerate()
            .map(|(i, p)| if i == 0 { PathElement::Move(place(p)) } else { PathElement::Line(place(p)) })
            .collect();
        out.push(PathElement::Close);
        out
    }
}
fn round([x, y, w, h]: [f64; 4], r: f64) -> Vec<Point> {
    let (rx, ry) = (r.min(w / 2.), r.min(h / 2.));
    let p = Point::new;
    let mut out = vec![p(x + rx, y)];
    for (a, b) in [
        (p(x + w - rx, y), p(x + w, y + ry)),
        (p(x + w, y + h - ry), p(x + w - rx, y + h)),
        (p(x + rx, y + h), p(x, y + h - ry)),
        (p(x, y + ry), p(x + rx, y)),
    ] {
        out.push(a);
        out.extend(strokes::arc(a, rx, ry, true, b))
    }
    out
}
