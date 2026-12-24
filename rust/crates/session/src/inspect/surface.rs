//! The ink of boxes, as rectangles or as the paths that replace them.
use super::{color, point};
use postext_engine::{
    PathElement,
    paint::{GradientLine, Ink, Shape, Winding},
    vdt::BoxPaint,
};
use serde_json::{Value, json};

fn segment(element: &PathElement) -> Value {
    match *element {
        PathElement::Move(p) => json!(["M", p.x, p.y]),
        PathElement::Line(p) => json!(["L", p.x, p.y]),
        PathElement::Quad(a, b) => json!(["Q", a.x, a.y, b.x, b.y]),
        PathElement::Cubic(a, b, c) => json!(["C", a.x, a.y, b.x, b.y, c.x, c.y]),
        PathElement::Close => json!(["Z"]),
    }
}

pub(super) fn path(list: &[PathElement]) -> Value {
    list.iter().map(segment).collect()
}

fn ink(ink: &Ink) -> Value {
    let Ink::Gradient(g) = ink else { return color(ink.color()) };
    let stops: Vec<_> = g.stops.iter().map(|s| json!([s.offset, color(s.color)])).collect();
    match g.line {
        GradientLine::Linear(a, b) => json!({"kind":"linear","from":point(a),"to":point(b),"stops":stops}),
        GradientLine::Radial { center, focal, radius } => {
            json!({"kind":"radial","center":point(center),"focal":point(focal),"radius":radius,"stops":stops})
        }
        _ => color(ink.color()),
    }
}

/// Paths in paint order. Boxes only fill them.
pub(super) fn shapes(list: &[Shape]) -> Value {
    let one = |s: &Shape| {
        json!({
            "path":path(&s.path),"fill":s.fill.as_ref().map(ink),
            "evenOdd":s.winding == Winding::EvenOdd
        })
    };
    list.iter().map(one).collect()
}

/// The fields describe the nearest rounded rectangle when there are shapes.
pub(super) fn surface(paint: &BoxPaint) -> Value {
    json!({
        "fill":color(paint.fill),"border":paint.line().map(|(c, w)| (color(c), w)),"radius":paint.radius,
        "shapes":shapes(&paint.shapes)
    })
}
