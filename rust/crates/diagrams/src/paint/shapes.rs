//! Outlines of nodes: the room that each shape needs around its words, its
//! path, and how it narrows along the ranks.
use crate::{
    drawing::{Pt, ellipse, hypot, polygon, pt, rect},
    layout::Extent,
    model::Shape,
};
use std::f64::consts::SQRT_2;

/// A path written with its lengths in full.
macro_rules! raw {
    ($format:literal $(, $n:expr)* $(,)?) => {
        format!($format $(, $crate::text::plain($n))*)
    };
}
pub(super) use raw;

/// Width and height of a node whose words take `tw` by `th` with their
/// padding.
pub(super) fn size(shape: Shape, tw: f64, th: f64, font: f64) -> (f64, f64) {
    let round = || hypot(tw, th).max(font * 2.4);
    match shape {
        Shape::Start | Shape::End => (font * 1.1, font * 1.1),
        Shape::Bar => (font * 4., font * 0.45),
        Shape::Circle => (round(), round()),
        Shape::DoubleCircle => (round() + font * 0.6, round() + font * 0.6),
        // The corners of the words touch an ellipse √2 times their size.
        Shape::Ellipse => ((tw * SQRT_2).max(font * 3.), (th * SQRT_2).max(font * 1.9)),
        Shape::Diamond => {
            // Half diagonals (x + slope·y, y + x / slope) clear the corners.
            let (x, y, slope) = (tw / 2., th / 2., 1.5);
            ((2. * (x + slope * y)).max(font * 2.4), (2. * (y + x / slope)).max(font * 1.8))
        }
        Shape::Hexagon | Shape::Parallelogram | Shape::ParallelogramAlt | Shape::Trapezoid | Shape::TrapezoidAlt => {
            (tw + th * 0.6, th)
        }
        Shape::Stadium => (tw + th * 0.5, th),
        Shape::Subroutine => (tw + font * 1.2, th),
        Shape::Cylinder => (tw, th + tw * 0.16),
        Shape::Asymmetric => (tw + th * 0.35, th),
        Shape::Document => (tw, th + font * 0.4),
        Shape::Rect | Shape::Round | Shape::Note | Shape::Compartments => (tw, th),
    }
}

/// How an edge finds the border of the shape away from its middle.
pub(super) fn extent(shape: Shape) -> Extent {
    match shape {
        Shape::Diamond => Extent::Diamond,
        Shape::Circle | Shape::Ellipse | Shape::DoubleCircle | Shape::Start | Shape::End => Extent::Round,
        _ => Extent::Box,
    }
}

/// A shape set in its box.
#[derive(Default)]
pub(super) struct Outline {
    /// The closed path, filled and stroked.
    pub path: String,
    /// Its corners, when all its legs are straight.
    pub corners: Option<Vec<Pt>>,
    /// Strokes besides the outline: the sides of a subroutine, a rim.
    pub lines: Option<String>,
}

impl Outline {
    fn curved(path: String) -> Self {
        Self { path, ..Self::default() }
    }
    fn straight<const N: usize>(corners: [(f64, f64); N]) -> Self {
        let corners: Vec<Pt> = corners.map(|(x, y)| pt(x, y)).into();
        Self { path: polygon(&corners), corners: Some(corners), lines: None }
    }
}

/// The outline of a shape in the box at (`x`, `y`), its top left corner.
pub(super) fn outline(shape: Shape, x: f64, y: f64, w: f64, h: f64, radius: f64) -> Outline {
    let (cx, cy) = (x + w / 2., y + h / 2.);
    let (right, foot) = (x + w, y + h);
    let s = h * 0.3;
    match shape {
        Shape::Round => Outline::curved(rect(x, y, w, h, radius.max(h * 0.22))),
        Shape::Stadium => Outline::curved(rect(x, y, w, h, h / 2.)),
        Shape::Bar => Outline::curved(rect(x, y, w, h, w.min(h) / 2.)),
        Shape::Circle | Shape::Ellipse | Shape::Start | Shape::End => Outline::curved(ellipse(cx, cy, w / 2., h / 2.)),
        Shape::DoubleCircle => {
            let gap = w.min(h) * 0.08;
            let inner = ellipse(cx, cy, w / 2. - gap, h / 2. - gap);
            Outline { lines: Some(inner), ..Outline::curved(ellipse(cx, cy, w / 2., h / 2.)) }
        }
        Shape::Diamond => Outline::straight([(cx, y), (right, cy), (cx, foot), (x, cy)]),
        Shape::Hexagon => {
            Outline::straight([(x + s, y), (x + w - s, y), (right, cy), (x + w - s, foot), (x + s, foot), (x, cy)])
        }
        Shape::Parallelogram => Outline::straight([(x + s, y), (right, y), (x + w - s, foot), (x, foot)]),
        Shape::ParallelogramAlt => Outline::straight([(x, y), (x + w - s, y), (right, foot), (x + s, foot)]),
        Shape::Trapezoid => Outline::straight([(x + s, y), (x + w - s, y), (right, foot), (x, foot)]),
        Shape::TrapezoidAlt => Outline::straight([(x, y), (right, y), (x + w - s, foot), (x + s, foot)]),
        Shape::Asymmetric => Outline::straight([(x, y), (right, y), (right, foot), (x, foot), (x + h * 0.35, cy)]),
        Shape::Subroutine => {
            let s = (w * 0.08).min(h * 0.4);
            let lines = raw!("M{} {}V{}M{} {}V{}", x + s, y, foot, x + w - s, y, foot);
            let corners = vec![pt(x, y), pt(right, y), pt(right, foot), pt(x, foot)];
            Outline { path: rect(x, y, w, h, 0.), corners: Some(corners), lines: Some(lines) }
        }
        Shape::Cylinder => cylinder(x, y, w, h),
        Shape::Document => {
            let wave = h * 0.12;
            let b = y + h - wave;
            let mut path = raw!("M{} {}H{}V{}", x, y, right, b);
            path += &raw!("C{} {} ", x + w * 0.75, b - wave * 1.6);
            path += &raw!("{} {} {} {}Z", x + w * 0.5, b + wave * 2.2, x, b);
            Outline::curved(path)
        }
        Shape::Note => {
            let c = w.min(h) * 0.22;
            let fold = raw!("M{} {}V{}H{}", x + w - c, y, y + c, right);
            let sheet = Outline::straight([(x, y), (x + w - c, y), (right, y + c), (right, foot), (x, foot)]);
            Outline { lines: Some(fold), ..sheet }
        }
        Shape::Rect | Shape::Compartments => Outline {
            path: rect(x, y, w, h, radius),
            corners: (radius <= 0.5).then(|| vec![pt(x, y), pt(right, y), pt(right, foot), pt(x, foot)]),
            lines: None,
        },
    }
}

/// How deep the rim of a cylinder is.
pub(super) fn rim(w: f64, h: f64) -> f64 {
    (h * 0.18).min(w * 0.08)
}

fn cylinder(x: f64, y: f64, w: f64, h: f64) -> Outline {
    let k = 0.5522847498;
    let (cx, right, foot) = (x + w / 2., x + w, y + h);
    let (rx, ry) = (w / 2., rim(w, h));
    let (top, bottom) = (y + ry, y + h - ry);
    let (near, far) = (cx - rx * k, cx + rx * k);
    let curve = |a: f64, b: f64, c: [f64; 4]| raw!("C{} {} {} {} {} {}", a, b, c[0], c[1], c[2], c[3]);
    let mut path = raw!("M{} {}", x, top);
    path += &curve(x, top - ry * k, [near, y, cx, y]);
    path += &curve(far, y, [right, top - ry * k, right, top]);
    path += &raw!("V{}", bottom);
    path += &curve(right, bottom + ry * k, [far, foot, cx, foot]);
    path += &curve(near, foot, [x, bottom + ry * k, x, bottom]);
    let low = top + ry;
    let mut lines = raw!("M{} {}", x, top);
    lines += &curve(x, top + ry * k, [near, low, cx, low]);
    lines += &curve(far, low, [right, top + ry * k, right, top]);
    Outline { path: path + "Z", corners: None, lines: Some(lines) }
}
