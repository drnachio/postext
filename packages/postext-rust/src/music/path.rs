//! Outlines of a drawing with its transformations worked into them.
use std::fmt::Write;

/// `x' = a x + c y + e`, `y' = b x + d y + f`.
#[derive(Clone, Copy)]
pub(super) struct Matrix(pub [f64; 6]);

impl Matrix {
    pub fn translate(x: f64, y: f64) -> Self {
        Self([1., 0., 0., 1., x, y])
    }

    pub fn scale(x: f64, y: f64) -> Self {
        Self([x, 0., 0., y, 0., 0.])
    }

    /// The transformation that applies `next` before this one.
    pub fn then(self, Self(b): Self) -> Self {
        let a = self.0;
        Self([
            a[0] * b[0] + a[2] * b[1],
            a[1] * b[0] + a[3] * b[1],
            a[0] * b[2] + a[2] * b[3],
            a[1] * b[2] + a[3] * b[3],
            a[0] * b[4] + a[2] * b[5] + a[4],
            a[1] * b[4] + a[3] * b[5] + a[5],
        ])
    }

    pub fn point(&self, x: f64, y: f64) -> (f64, f64) {
        let m = &self.0;
        (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
    }

    /// What a stroke width or a font size is multiplied by.
    pub fn length(&self) -> f64 {
        let m = &self.0;
        (m[0] * m[3] - m[1] * m[2]).abs().sqrt()
    }

    /// The value of a `transform` attribute.
    pub fn read(text: &str) -> Self {
        let mut out = Self::translate(0., 0.);
        for part in text.split_inclusive(')') {
            let Some((name, rest)) = part.split_once('(') else { continue };
            let n = numbers(rest.trim_end_matches(')'));
            let at = |i: usize| n.get(i).copied();
            let step = match name.trim_matches([' ', ',', '\n', '\t']) {
                "matrix" if n.len() == 6 => Self([n[0], n[1], n[2], n[3], n[4], n[5]]),
                "translate" => Self::translate(at(0).unwrap_or(0.), at(1).unwrap_or(0.)),
                "scale" => Self::scale(at(0).unwrap_or(1.), at(1).or(at(0)).unwrap_or(1.)),
                "rotate" => {
                    let (sin, cos) = at(0).unwrap_or(0.).to_radians().sin_cos();
                    let (x, y) = (at(1).unwrap_or(0.), at(2).unwrap_or(0.));
                    Self::translate(x, y).then(Self([cos, sin, -sin, cos, 0., 0.])).then(Self::translate(-x, -y))
                }
                "skewX" => Self([1., 0., at(0).unwrap_or(0.).to_radians().tan(), 1., 0., 0.]),
                "skewY" => Self([1., at(0).unwrap_or(0.).to_radians().tan(), 0., 1., 0., 0.]),
                _ => continue,
            };
            out = out.then(step);
        }
        out
    }
}

/// The numbers at the start of a text, up to the first other sign.
pub(super) fn numbers(text: &str) -> Vec<f64> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some((n, end)) = number(rest) {
        out.push(n);
        rest = &rest[end..];
    }
    out
}

/// A number after separators, and where it ends.
fn number(text: &str) -> Option<(f64, usize)> {
    let bytes = text.as_bytes();
    let digits = |mut i: usize| {
        while bytes.get(i).is_some_and(u8::is_ascii_digit) {
            i += 1;
        }
        i
    };
    let start = bytes.iter().position(|b| !b.is_ascii_whitespace() && *b != b',')?;
    let whole = start + usize::from(matches!(bytes[start], b'-' | b'+'));
    let mut end = digits(whole);
    let mut any = end > whole;
    if bytes.get(end) == Some(&b'.') {
        let after = digits(end + 1);
        any |= after > end + 1;
        end = after;
    }
    if !any {
        return None;
    }
    if matches!(bytes.get(end), Some(b'e' | b'E')) {
        let sign = end + 1 + usize::from(matches!(bytes.get(end + 1), Some(b'-' | b'+')));
        let after = digits(sign);
        if after > sign {
            end = after;
        }
    }
    text[start..end].parse().ok().map(|n| (n, end))
}

/// An outline in the coordinates of the page.
pub(super) struct Baked {
    pub d: String,
    /// Leftmost point, control points included.
    pub left: f64,
}

/// Three decimals, as the outlines of the pages.
fn round(n: f64) -> f64 {
    let n = ((n * 1000. + 0.5).floor()) / 1000.;
    if n.is_finite() && n != 0. { n } else { 0. }
}

struct Writer<'m> {
    matrix: &'m Matrix,
    out: Baked,
}

impl Writer<'_> {
    fn put(&mut self, op: char, points: &[(f64, f64)]) {
        self.out.d.push(op);
        for (i, (x, y)) in points.iter().enumerate() {
            let (x, y) = self.matrix.point(*x, *y);
            let (x, y) = (round(x), round(y));
            self.out.left = self.out.left.min(x);
            let space = if i == 0 { "" } else { " " };
            write!(self.out.d, "{space}{x} {y}").expect("write to a string");
        }
    }

    fn arc(&mut self, n: &[f64], end: (f64, f64)) {
        let m = &self.matrix.0;
        let (x, y) = self.matrix.point(end.0, end.1);
        let (rx, ry) = ((m[0] * n[0] + m[2] * n[1]).abs(), (m[1] * n[0] + m[3] * n[1]).abs());
        let v = [rx, ry, n[2], n[3], n[4], x, y].map(round);
        let [rx, ry, turn, large, sweep, x, y] = v;
        write!(self.out.d, "A{rx} {ry} {turn} {large} {sweep} {x} {y}").expect("write to a string");
    }
}

/// Where the commands of an outline have got to.
#[derive(Default)]
struct Pen {
    at: (f64, f64),
    start: (f64, f64),
    /// Last control point, which a smooth curve goes on from.
    cubic: Option<(f64, f64)>,
    quadratic: Option<(f64, f64)>,
}

fn mirrored(control: Option<(f64, f64)>, at: (f64, f64)) -> (f64, f64) {
    control.map_or(at, |c| (2. * at.0 - c.0, 2. * at.1 - c.1))
}

/// Works a transformation into an outline. The result has absolute
/// commands and no smooth curves.
pub(super) fn bake(d: &str, matrix: &Matrix) -> Baked {
    let mut w = Writer { matrix, out: Baked { d: String::with_capacity(d.len() * 2), left: f64::INFINITY } };
    let mut pen = Pen::default();
    let mut rest = d;
    while let Some(at) = rest.find(|c: char| c.is_ascii_alphabetic()) {
        let op = rest.as_bytes()[at];
        rest = &rest[at + 1..];
        let n = numbers(rest);
        let relative = op.is_ascii_lowercase();
        let point = |pen: &Pen, n: &[f64], i: usize| {
            let base = if relative { pen.at } else { (0., 0.) };
            (base.0 + n[i], base.1 + n[i + 1])
        };
        let op = op.to_ascii_uppercase();
        let size = match op {
            b'M' | b'L' | b'T' => 2,
            b'H' | b'V' => 1,
            b'C' => 6,
            b'S' | b'Q' => 4,
            b'A' => 7,
            b'Z' => {
                w.out.d.push('Z');
                pen = Pen { at: pen.start, start: pen.start, ..Default::default() };
                continue;
            }
            _ => continue,
        };
        for (i, n) in n.chunks_exact(size).enumerate() {
            let (mut cubic, mut quadratic) = (None, None);
            let end = match op {
                b'H' => (if relative { pen.at.0 + n[0] } else { n[0] }, pen.at.1),
                b'V' => (pen.at.0, if relative { pen.at.1 + n[0] } else { n[0] }),
                _ => point(&pen, n, size - 2),
            };
            match op {
                b'M' if i == 0 => {
                    w.put('M', &[end]);
                    pen.start = end;
                }
                b'C' | b'S' => {
                    let first = if op == b'C' { point(&pen, n, 0) } else { mirrored(pen.cubic, pen.at) };
                    let second = point(&pen, n, size - 4);
                    w.put('C', &[first, second, end]);
                    cubic = Some(second);
                }
                b'Q' | b'T' => {
                    let control = if op == b'Q' { point(&pen, n, 0) } else { mirrored(pen.quadratic, pen.at) };
                    w.put('Q', &[control, end]);
                    quadratic = Some(control);
                }
                b'A' => w.arc(n, end),
                _ => w.put('L', &[end]),
            }
            pen = Pen { at: end, start: pen.start, cubic, quadratic };
        }
    }
    w.out
}
