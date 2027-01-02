//! The outline of a letter in few characters: each point from the one
//! before it, and nothing that the reader of a path can work out.
use crate::xml::Number as N;
use crate::{PathElement, Point};
use std::fmt::Write;

#[derive(Default)]
struct Pen {
    out: String,
    at: Point,
    start: Point,
    /// The last command, which needs no letter when it comes again.
    last: char,
    /// Control point of a quadratic curve that has just ended.
    control: Option<Point>,
}
impl Pen {
    fn command(&mut self, name: char, values: &[f64]) {
        // Each number brings its sign, or a space before it.
        let mut open = self.last == name;
        if !open {
            self.out.push(name);
        }
        for &v in values {
            // A sum of short numbers can end in many decimals.
            let v = (v * 1e6).round() / 1e6;
            if open && v >= 0. {
                self.out.push(' ');
            }
            let _ = write!(self.out, "{}", N(v));
            open = true;
        }
        self.last = name;
    }
    fn go(&mut self, name: char, points: &[Point]) {
        let mut values = [[0.; 2]; 3];
        for (place, p) in values.iter_mut().zip(points) {
            *place = [p.x - self.at.x, p.y - self.at.y];
        }
        self.command(name, values[..points.len()].as_flattened());
        self.at = points[points.len() - 1];
    }
}

/// Writes an outline as the data of a path.
pub(crate) fn outline(segments: &[PathElement]) -> String {
    let mut pen = Pen::default();
    for &segment in segments {
        let before = pen.control.take();
        match segment {
            PathElement::Move(p) => {
                pen.go('m', &[p]);
                pen.start = p;
                // A second pair of numbers would be a line.
                pen.last = 'l';
            }
            PathElement::Line(p) if p.y == pen.at.y => {
                pen.command('h', &[p.x - pen.at.x]);
                pen.at = p;
            }
            PathElement::Line(p) if p.x == pen.at.x => {
                pen.command('v', &[p.y - pen.at.y]);
                pen.at = p;
            }
            PathElement::Line(p) => pen.go('l', &[p]),
            PathElement::Quad(c, p) => {
                let smooth = Point { x: 2. * pen.at.x, y: 2. * pen.at.y };
                if before.is_some_and(|b| c == Point { x: smooth.x - b.x, y: smooth.y - b.y }) {
                    pen.go('t', &[p]);
                } else {
                    pen.go('q', &[c, p]);
                }
                pen.control = Some(c);
            }
            PathElement::Cubic(c, d, p) => pen.go('c', &[c, d, p]),
            PathElement::Close => {
                pen.out.push('z');
                pen.last = 'z';
                pen.at = pen.start;
            }
        }
    }
    pen.out
}

#[cfg(test)]
mod tests {
    use super::outline;
    use crate::{PathElement::*, Point};

    fn p(x: f64, y: f64) -> Point {
        Point { x, y }
    }

    #[test]
    fn a_path_says_only_what_changes() {
        let path = [
            Move(p(57., 368.)),
            Quad(p(57., 390.), p(73., 405.5)),
            Quad(p(89., 421.), p(111., 421.)),
            Quad(p(100., 400.), p(90., 390.)),
            Line(p(90., 300.)),
            Line(p(80., 300.)),
            Line(p(70., 290.)),
            Line(p(75., 270.)),
            Close,
            Move(p(60., 370.)),
            Line(p(61., 371.)),
            Cubic(p(61., 372.), p(60., 373.), p(59.5, 373.)),
        ];
        let text = "m57 368q0 22 16 37.5t38 15.5q-11-21-21-31v-90h-10l-10-10 5-20zm3 2 1 1c0 1-1 2-1.5 2";
        assert_eq!(outline(&path), text);
    }
}
