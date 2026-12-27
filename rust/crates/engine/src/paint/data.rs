//! Interpret authored SVG outlines in design coordinates. Kept separate
//! from the optional image decoder so CPU and headless hosts can use
//! geometry without loading fonts, a renderer or a document.
use super::PathElement::{self, *};
use crate::Point;
use std::f64::consts::{FRAC_PI_2, TAU};

/// One malformed coordinate or command in SVG path data.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PathError {
    /// Byte offset of the invalid input or of the end of the string.
    pub at: usize,
    /// Description of the failed constraint.
    pub reason: &'static str,
}
impl std::fmt::Display for PathError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} at byte {}", self.reason, self.at)
    }
}
impl std::error::Error for PathError {}
struct Scan<'a> {
    s: &'a str,
    i: usize,
}
impl Scan<'_> {
    fn error(&self, reason: &'static str) -> PathError {
        PathError { at: self.i, reason }
    }
    fn peek(&self) -> u8 {
        self.s.as_bytes().get(self.i).copied().unwrap_or(0)
    }
    fn space(&mut self) {
        while self.peek().is_ascii_whitespace() {
            self.i += 1
        }
    }
    fn skip(&mut self) {
        self.space();
        if self.peek() == b',' {
            self.i += 1;
            self.space()
        }
    }
    fn sign(&mut self) {
        if matches!(self.peek(), b'-' | b'+') {
            self.i += 1
        }
    }
    fn digits(&mut self) -> usize {
        let i = self.i;
        while self.peek().is_ascii_digit() {
            self.i += 1
        }
        self.i - i
    }
    fn number(&mut self) -> Result<f64, PathError> {
        let i = self.i;
        self.sign();
        let mut n = self.digits();
        if self.peek() == b'.' {
            self.i += 1;
            n += self.digits()
        }
        let invalid = PathError { at: i, reason: "Expected a finite coordinate" };
        if n == 0 {
            return Err(invalid);
        }
        if matches!(self.peek(), b'e' | b'E') {
            let start = self.i;
            self.i += 1;
            self.sign();
            if self.digits() == 0 {
                self.i = start
            }
        }
        let v = self.s[i..self.i].parse::<f64>().map_err(|_| invalid)?;
        if !v.is_finite() {
            return Err(invalid);
        }
        self.skip();
        Ok(v)
    }
    fn flag(&mut self) -> Result<bool, PathError> {
        let flag @ (b'0' | b'1') = self.peek() else { return Err(self.error("Arc flag must be 0 or 1")) };
        self.i += 1;
        self.skip();
        Ok(flag == b'1')
    }
    fn xy(&mut self, base: Point) -> Result<Point, PathError> {
        let p = Point::new(self.number()? + base.x, self.number()? + base.y);
        if !finite(p) {
            return Err(self.error("Coordinate overflow"));
        }
        Ok(p)
    }
}
fn finite(p: Point) -> bool {
    p.x.is_finite() && p.y.is_finite()
}
fn reflect(c: Option<Point>, p: Point) -> Point {
    c.map_or(p, |q| Point::new(2. * p.x - q.x, 2. * p.y - q.y))
}
/// Convert SVG path data to absolute, backend-independent contours.
/// Supports relative and repeated commands, smooth controls, compound
/// paths and elliptical arcs. The last point of every arc is exact.
/// Empty paths, more than 65,536 bytes of path data and invalid or
/// non-finite coordinates fail the complete conversion.
pub fn parse_path_data(d: &str) -> Result<Vec<PathElement>, PathError> {
    const MAX_DATA: usize = 65_536;
    if d.len() > MAX_DATA {
        return Err(PathError { at: crate::source::boundary(d, MAX_DATA), reason: "Path data too long" });
    }
    let mut sc = Scan { s: d, i: 0 };
    let mut out = Vec::new();
    let (mut current, mut start) = (Point::default(), Point::default());
    let (mut cubic, mut quad) = (None, None);
    let mut cmd = 0u8;
    let mut open = false;
    sc.skip();
    while sc.i < d.len() {
        let at = sc.i;
        let ch = sc.peek();
        if ch.is_ascii_alphabetic() {
            cmd = ch;
            sc.i += 1;
            sc.skip();
        } else if cmd == 0 || !matches!(ch, b'0'..=b'9' | b'.' | b'+' | b'-') {
            return Err(sc.error("Expected a path command"));
        }
        let op = cmd.to_ascii_uppercase();
        let base = if cmd == op { Point::default() } else { current };
        let invalid = |reason| PathError { at, reason };
        if out.is_empty() && op != b'M' {
            return Err(invalid("Path must start with a move"));
        }
        if op == b'Z' {
            if open {
                out.push(Close)
            }
            open = false;
            current = start;
            cmd = 0;
            cubic = None;
            quad = None;
            continue;
        }
        if !open && op != b'M' {
            out.push(Move(current));
        }
        open = true;
        let (last_c, last_q) = (cubic.take(), quad.take());
        match op {
            b'M' => {
                current = sc.xy(base)?;
                start = current;
                out.push(Move(current));
                cmd = if cmd == op { b'L' } else { b'l' };
            }
            b'L' | b'H' | b'V' => {
                current = match op {
                    b'H' => Point::new(sc.number()? + base.x, current.y),
                    b'V' => Point::new(current.x, sc.number()? + base.y),
                    _ => sc.xy(base)?,
                };
                out.push(Line(current));
            }
            b'C' | b'S' => {
                let a = if op == b'C' { sc.xy(base)? } else { reflect(last_c, current) };
                let b = sc.xy(base)?;
                current = sc.xy(base)?;
                cubic = Some(b);
                if !finite(a) {
                    return Err(invalid("Control point overflow"));
                }
                out.push(Cubic(a, b, current));
            }
            b'Q' | b'T' => {
                let a = if op == b'Q' { sc.xy(base)? } else { reflect(last_q, current) };
                current = sc.xy(base)?;
                quad = Some(a);
                if !finite(a) {
                    return Err(invalid("Control point overflow"));
                }
                out.push(Quad(a, current));
            }
            b'A' => {
                let radii = sc.xy(Point::default())?;
                let rotation = sc.number()?;
                let (large, sweep) = (sc.flag()?, sc.flag()?);
                let end = sc.xy(base)?;
                if !arc(&mut out, current, end, radii, rotation, large, sweep) {
                    return Err(invalid("Arc coordinate overflow"));
                }
                current = end;
            }
            _ => return Err(invalid("Unknown path command")),
        }
        if !finite(current) {
            return Err(invalid("Coordinate overflow"));
        }
    }
    if out.is_empty() {
        return Err(PathError { at: 0, reason: "Empty path data" });
    }
    Ok(out)
}

// Endpoint to center parametrization. Subdivide into spans of at most
// a quarter turn, using the same tolerance as the exchange reader.
fn arc(out: &mut Vec<PathElement>, from: Point, to: Point, r: Point, rotation: f64, large: bool, sweep: bool) -> bool {
    if from == to {
        return true;
    }
    let (mut rx, mut ry) = (r.x.abs(), r.y.abs());
    if rx == 0. || ry == 0. {
        out.push(Line(to));
        return true;
    }
    let (s, c) = (rotation % 360.).to_radians().sin_cos();
    let (dx, dy) = ((from.x - to.x) / 2., (from.y - to.y) / 2.);
    let (x, y) = (c * dx + s * dy, -s * dx + c * dy);
    let lambda = x * x / (rx * rx) + y * y / (ry * ry);
    if lambda > 1. {
        let scale = lambda.sqrt();
        rx *= scale;
        ry *= scale
    }
    let (rx2, ry2) = (rx * rx, ry * ry);
    let num = rx2 * ry2 - rx2 * y * y - ry2 * x * x;
    let den = rx2 * y * y + ry2 * x * x;
    let mut coef = if den == 0. { 0. } else { (num / den).max(0.).sqrt() };
    if large == sweep {
        coef = -coef
    }
    let (cx, cy) = (coef * (rx * y / ry), coef * (-ry * x / rx));
    let center = Point::new(c * cx - s * cy + (from.x + to.x) / 2., s * cx + c * cy + (from.y + to.y) / 2.);
    if !finite(center) {
        return false;
    }
    let u = Point::new((x - cx) / rx, (y - cy) / ry);
    let v = Point::new((-x - cx) / rx, (-y - cy) / ry);
    let angle = |a: Point, b: Point| {
        let len = a.x.hypot(a.y) * b.x.hypot(b.y);
        let d = if len == 0. { 1. } else { (a.x * b.x + a.y * b.y) / len };
        let mag = d.clamp(-1., 1.).acos();
        if a.x * b.y - a.y * b.x < 0. { -mag } else { mag }
    };
    let mut t = angle(Point::new(1., 0.), u);
    let mut delta = angle(u, v);
    if !sweep && delta > 0. {
        delta -= TAU
    } else if sweep && delta < 0. {
        delta += TAU
    }
    let n = (delta.abs() / FRAC_PI_2 - 1e-9).ceil().max(1.) as usize;
    let step = delta / (n as f64);
    let k = 4. / 3. * (step / 4.).tan();
    let rotate = |x, y| Point::new(c * x - s * y, s * x + c * y);
    let tangent = |t: f64| rotate(-rx * t.sin(), ry * t.cos());
    let mut p = from;
    for i in 1..=n {
        let d1 = tangent(t);
        t += step;
        let d2 = tangent(t);
        let q = if i == n {
            to
        } else {
            let u = rotate(rx * t.cos(), ry * t.sin());
            Point::new(center.x + u.x, center.y + u.y)
        };
        let a = Point::new(p.x + k * d1.x, p.y + k * d1.y);
        let b = Point::new(q.x - k * d2.x, q.y - k * d2.y);
        if !finite(a) || !finite(b) || !finite(q) {
            return false;
        }
        out.push(Cubic(a, b, q));
        p = q;
    }
    true
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn smooth_repetition_close() {
        let p = Point::new;
        assert_eq!(
            parse_path_data("m.5-2 2.5e0 1 h1v-1 q1 0 2 0t2 0z l1 1").unwrap(),
            [
                Move(p(0.5, -2.)),
                Line(p(3., -1.)),
                Line(p(4., -1.)),
                Line(p(4., -2.)),
                Quad(p(5., -2.), p(6., -2.)),
                Quad(p(7., -2.), p(8., -2.)),
                Close,
                Move(p(0.5, -2.)),
                Line(p(1.5, -1.))
            ]
        );
        let v = parse_path_data("M1 1 C2 1 4 2 3 4 s1 3 5 5").unwrap();
        assert_eq!(v[2], Cubic(p(2., 6.), p(4., 7.), p(8., 9.)));
    }
    #[test]
    fn size_and_number_limits() {
        for s in ["", "  ", "M0 0 X1 1", "M0 0 Z 1 1", "M0 0 L1 1 #", "M0 0 L1 1e"] {
            assert!(parse_path_data(s).is_err())
        }
        let d = format!("M0 0{}", " l1 1".repeat(10_000));
        assert_eq!(parse_path_data(&d).unwrap().len(), 10_001);
        let mut full = d;
        full.push_str(&" ".repeat(65_536 - full.len()));
        assert!(parse_path_data(&full).is_ok());
        assert_eq!(parse_path_data(&format!("{full} ")).unwrap_err().at, 65_536);
        assert!(parse_path_data(&format!("M{}x", "0".repeat(30_000))).is_err());
    }
    #[test]
    fn endpoints_and_errors() {
        let v = parse_path_data("M0 0 A1 1 0 012 0 A1 1 0 1 0 2 0 a0 2 90 01 5 3").unwrap();
        assert_eq!(v.len(), 4);
        assert!(matches!(v[2],Cubic(_,_,p) if p==Point::new(2.,0.)));
        assert_eq!(v[3], Line(Point::new(7., 3.)));
        for s in ["1 1", "H1", "M1e500 2", "m0 1 💫", "M0 2 A1 1 0 31 1 1", "M0 1Z4 2", "M0 2C1 1", "M1e308 1 h1e308"]
        {
            assert!(parse_path_data(s).is_err(), "{s}");
        }
    }
}
