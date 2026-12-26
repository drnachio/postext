//! Outlines of the lines, dots and bands, traced along the line and then
//! turned to the axes of the page.
use super::{LineForm, LineMark, LineMarkKind};
use crate::{Color, PathElement, Point, Rect};

/// Draws at a distance along the line and across it, positive downwards. In
/// vertical text downwards is the left of the page.
pub(super) struct Pencil {
    vertical: bool,
    base: f64,
    path: Vec<PathElement>,
    bounds: Option<Rect>,
    pub form: LineForm,
}

impl Pencil {
    pub fn new(vertical: bool, base: f64) -> Self {
        Self { vertical, base, path: vec![], bounds: None, form: LineForm::Bar }
    }

    fn at(&self, x: f64, y: f64) -> Point {
        if self.vertical { Point::new(self.base - y, x) } else { Point::new(x, self.base + y) }
    }
    fn covers(&mut self, box_: Rect) {
        let (a, b) = (self.at(box_.x, box_.y), self.at(box_.right(), box_.bottom()));
        let r = Rect::new(a.x.min(b.x), a.y.min(b.y), (a.x - b.x).abs(), (a.y - b.y).abs());
        self.bounds = Some(self.bounds.map_or(r, |all| all.union(r)));
    }
    /// Gives the drawing an extent of its own.
    pub fn fits(&mut self, box_: Rect) {
        self.bounds = None;
        self.covers(box_);
    }
    fn go(&mut self, x: f64, y: f64) {
        let p = self.at(x, y);
        self.path.push(PathElement::Move(p));
    }
    fn line(&mut self, x: f64, y: f64) {
        let p = self.at(x, y);
        self.path.push(PathElement::Line(p));
    }
    fn curve(&mut self, cx: f64, cy: f64, x: f64, y: f64) {
        let (c, p) = (self.at(cx, cy), self.at(x, y));
        self.path.push(PathElement::Quad(c, p));
    }
    fn close(&mut self) {
        self.path.push(PathElement::Close);
    }

    pub fn fill(self, kind: LineMarkKind, color: Color) -> LineMark {
        LineMark {
            kind,
            path: self.path.into(),
            stroke: None,
            color,
            bounds: self.bounds.unwrap_or_default(),
            linked: false,
            form: self.form,
        }
    }
    /// An open path with a pen. Those that close include it in their size.
    pub fn stroke(self, kind: LineMarkKind, color: Color, width: f64) -> LineMark {
        let bounds = self.bounds.unwrap_or_default();
        let bounds = match self.path.last() {
            Some(PathElement::Close) | None => bounds,
            _ if self.vertical => Rect::new(bounds.x - width / 2., bounds.y, bounds.width + width, bounds.height),
            _ => Rect::new(bounds.x, bounds.y - width / 2., bounds.width, bounds.height + width),
        };
        LineMark { kind, path: self.path.into(), stroke: Some(width), color, bounds, linked: false, form: self.form }
    }

    /// A straight line whose middle is at `y`.
    pub fn bar(&mut self, x: f64, y: f64, length: f64, thickness: f64) {
        let (top, bottom) = (y - thickness / 2., y + thickness / 2.);
        self.go(x, top);
        self.line(x + length, top);
        self.line(x + length, bottom);
        self.line(x, bottom);
        self.close();
        self.covers(Rect::new(x, top, length, thickness));
    }

    /// Two lines around `y`, whose middles are `gap` apart.
    pub fn double(&mut self, x: f64, y: f64, length: f64, gap: f64, thickness: f64) {
        self.bar(x, y - gap / 2., length, thickness);
        self.bar(x, y + gap / 2., length, thickness);
        self.form = LineForm::Double { gap, thickness };
    }

    /// Dashes that start and end the line, with equal gaps.
    pub fn dashed(&mut self, x: f64, y: f64, length: f64, thickness: f64) {
        self.form = LineForm::Dashed { thickness };
        let dash = (thickness * 3.).max(0.1);
        let gap = thickness * 2.;
        if length <= dash {
            return self.bar(x, y, length, thickness);
        }
        let count = ((length - dash) / (dash + gap)).round().max(1.);
        let pitch = (length - dash) / count;
        for i in 0..=count as usize {
            self.bar(x + i as f64 * pitch, y, dash, thickness);
        }
    }

    /// Dots from one end to the other, about `pitch` apart.
    pub fn dotted(&mut self, x: f64, y: f64, length: f64, size: f64, pitch: f64) {
        let span = (length - size).max(0.);
        let count = if span > 0. { (span / pitch).round().max(1.) } else { 0. };
        for i in 0..=count as usize {
            let along = if count > 0. { span * i as f64 / count } else { 0. };
            self.circle(x + size / 2. + along, y, size / 2.);
        }
        // The row keeps its measure even when a dot is wider than it.
        self.fits(Rect::new(x, y - size / 2., length, size));
        self.form = LineForm::Dotted { size, gap: span / count.max(1.) };
    }

    pub fn circle(&mut self, x: f64, y: f64, radius: f64) {
        let center = self.at(x, y);
        crate::paint::circle(&mut self.path, center, radius);
        self.covers(Rect::new(x - radius, y - radius, 2. * radius, 2. * radius));
    }

    pub fn wave(&mut self, x: f64, y: f64, length: f64, height: f64, period: f64) {
        self.form = LineForm::Wave { height, period };
        let steps = ((length / period) * 12.).ceil().max(2.) as usize;
        for i in 0..=steps {
            let along = length * i as f64 / steps as f64;
            let across = height / 2. * (std::f64::consts::TAU * along / period).sin();
            if i == 0 { self.go(x, y + across) } else { self.line(x + along, y + across) }
        }
        self.covers(Rect::new(x, y - height / 2., length, height));
    }

    /// A lens that leans to the left, the same way up in every direction of
    /// writing.
    pub fn sesame(&mut self, x: f64, y: f64, size: f64) {
        let center = self.at(x, y);
        let (sin, cos) = (-std::f64::consts::FRAC_PI_6).sin_cos();
        let turn = |x: f64, y: f64| Point::new(center.x + x * cos - y * sin, center.y + x * sin + y * cos);
        let (tip, side) = (size / 2., size * 0.6);
        self.path.extend([
            PathElement::Move(turn(0., -tip)),
            PathElement::Quad(turn(side, 0.), turn(0., tip)),
            PathElement::Quad(turn(-side, 0.), turn(0., -tip)),
            PathElement::Close,
        ]);
        self.covers(Rect::new(x - tip, y - tip, size, size));
    }

    /// The band of a highlighter. `corners` are the radii of its two ends.
    /// A rough one has uneven edges that follow `seed`, and slanted ends.
    pub fn band(&mut self, r: Rect, corners: [f64; 2], rough: f64, seed: u32) {
        if rough > 0. {
            self.uneven(r, rough, seed)
        } else {
            self.even(r, corners)
        }
        self.covers(r);
    }

    fn even(&mut self, r: Rect, corners: [f64; 2]) {
        let [a, b] = corners.map(|c| c.min(r.width / 2.).min(r.height / 2.).max(0.));
        let (x, y, right, bottom) = (r.x, r.y, r.right(), r.bottom());
        self.go(x + a, y);
        self.line(right - b, y);
        if b > 0. {
            self.curve(right, y, right, y + b);
            self.line(right, bottom - b);
            self.curve(right, bottom, right - b, bottom);
        } else {
            self.line(right, bottom);
        }
        self.line(x + a, bottom);
        if a > 0. {
            self.curve(x, bottom, x, bottom - a);
            self.line(x, y + a);
            self.curve(x, y, x + a, y);
        }
        self.close();
    }

    fn uneven(&mut self, r: Rect, rough: f64, seed: u32) {
        let mut chance = Chance(if seed == 0 { 1 } else { seed });
        let h = r.height;
        let wobble = h * 0.1 * rough;
        let drift = (chance.next() - 0.5) * h * 0.16 * rough;
        let slant = h * 0.3 * rough;
        let n = (r.width / (h * 0.6).max(2.)).ceil().max(2.) as usize;
        let mut top = Vec::with_capacity(n + 1);
        let mut bottom = Vec::with_capacity(n + 1);
        for i in 0..=n {
            let t = i as f64 / n as f64;
            let along = drift * (t - 0.5);
            let x = r.x + r.width * t;
            top.push((x, r.y + along + (chance.next() - 0.5) * 2. * wobble));
            bottom.push((x, r.bottom() + along + (chance.next() - 0.5) * 2. * wobble));
        }
        // The slanted tip starts later at the top and ends later there.
        top[0].0 += slant;
        top[n].0 += slant * 0.25;
        bottom[n].0 -= slant * 0.5;
        bottom.reverse();
        self.go(top[0].0, top[0].1);
        self.edge(&top);
        self.line(bottom[0].0, bottom[0].1);
        self.edge(&bottom);
        self.close();
    }

    /// Curves through each point to the middle of the next side.
    fn edge(&mut self, points: &[(f64, f64)]) {
        for pair in points[1..].windows(2) {
            let ((x, y), (u, v)) = (pair[0], pair[1]);
            self.curve(x, y, (x + u) / 2., (y + v) / 2.);
        }
        if let Some(&(x, y)) = points.last() {
            self.line(x, y);
        }
    }
}

/// Small repeatable generator (mulberry32).
struct Chance(u32);
impl Chance {
    fn next(&mut self) -> f64 {
        self.0 = self.0.wrapping_add(0x6d2b_79f5);
        let mut t = self.0;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.
    }
}
