use super::{Record, hex, rect};
use crate::{
    Blend, Color, Effect, Gradient, GradientLine, PathElement, Point, Rect, Shape, Transform, Winding,
    paint::{Cap, Ink, Join, outline},
    vdt::BoxPaint,
};
use serde_json::{Value, json};

/// The surface of a box: a frame that a line can paint, or its paths.
pub(super) fn surface(bounds: Rect, paint: &BoxPaint, axes: Transform) -> Vec<Record> {
    let graded = paint.shapes.iter().any(|s| matches!(s.fill, Some(Ink::Gradient(_))));
    if !paint.shapes.is_empty() && (graded || !paint.uniform()) {
        return paint.shapes.iter().map(|s| path(s, axes)).collect();
    }
    let mut out = Record::default();
    out.set("kind", "box").set("bbox", rect(axes.bounds(bounds))).set("box", frame(paint, axes));
    vec![out]
}

/// A dot, or the band between two circles.
pub(super) fn ring(bounds: Rect, paint: &BoxPaint) -> Record {
    let r = bounds.width / 2.;
    let c = bounds.center();
    let circle = |r: f64| {
        let k = r * 0.5522847498307936;
        let quarter =
            |a: Point, b: Point, to: Point| json!({"op":"C","x1":a.x,"y1":a.y,"x2":b.x,"y2":b.y,"x":to.x,"y":to.y});
        let at = |x: f64, y: f64| Point::new(c.x + x, c.y + y);
        json!([
            {"op":"M","x":c.x + r,"y":c.y},
            quarter(at(r, k), at(k, r), at(0., r)),
            quarter(at(-k, r), at(-r, k), at(-r, 0.)),
            quarter(at(-r, -k), at(-k, -r), at(0., -r)),
            quarter(at(k, -r), at(r, -k), at(r, 0.)),
            {"op":"Z"}
        ])
    };
    let mut out = Record::default();
    out.set("kind", "path").set("bbox", rect(bounds));
    match paint.line() {
        Some((color, width)) if width < r => out
            .set("subpaths", json!([circle(r), circle(r - width)]))
            .set("fill", hex(color))
            .set("fillRule", "evenodd"),
        line => out.set("subpaths", json!([circle(r)])).set("fill", hex(line.map_or(paint.fill, |l| l.0))),
    };
    out
}

pub(super) fn frame(paint: &BoxPaint, axes: Transform) -> Value {
    let [a, b, ..] = axes.0;
    let grown = a.hypot(b);
    let mut out = Record::default();
    if paint.fill.a != 0 {
        out.set("backgroundColor", hex(paint.fill));
    }
    let line = paint.line();
    out.some("borderColor", line.map(|(c, _)| hex(c)));
    out.set("borderWidthPx", line.map_or(0., |(_, w)| w * grown)).set("borderRadiusPx", paint.radius * grown);
    out.into()
}

pub(super) fn path(shape: &Shape, axes: Transform) -> Record {
    let shape = shape.transformed(axes);
    let mut out = Record::default();
    let hull = outline::hull(&shape.path).unwrap_or_default();
    out.set("kind", "path").set("bbox", rect(shape.bounds().unwrap_or(hull)));
    drawn(&mut out, &shape, hull);
    out
}

/// Several paths as one element.
pub(super) fn group(shapes: &[Shape], bounds: Rect) -> Record {
    let items = shapes.iter().map(|s| {
        let mut out = Record::default();
        drawn(&mut out, s, outline::hull(&s.path).unwrap_or_default());
        if s.opacity != 1. {
            out.set("opacity", s.opacity);
        }
        if s.blend != Blend::Normal {
            out.some("blendMode", s.blend.css());
        }
        Value::from(out)
    });
    let mut out = Record::default();
    out.set("items", items.collect::<Vec<_>>()).set("kind", "pathGroup").set("bbox", rect(bounds));
    out
}

fn drawn(out: &mut Record, shape: &Shape, hull: Rect) {
    out.set("subpaths", subpaths(&shape.path));
    match &shape.fill {
        Some(Ink::Gradient(g)) => {
            out.set("fill", solid(g.stops[0].color)).set("fillGradient", gradient(g, hull));
            clear(out, "fillOpacity", g.alpha().unwrap_or(255));
        }
        Some(ink) if !ink.is_clear() => {
            out.set("fill", hex(ink.color()));
        }
        _ => (),
    }
    if shape.fill.is_some() && shape.winding == Winding::EvenOdd {
        out.set("fillRule", "evenodd");
    }
    if let Some(pen) = shape.line() {
        let mut line = Record::default();
        line.set("color", hex(pen.color)).set("widthPx", pen.width);
        if !pen.dash.is_empty() {
            line.set("dash", pen.dash.to_vec());
        }
        match pen.cap {
            Cap::Round => line.set("cap", "round"),
            Cap::Square => line.set("cap", "square"),
            _ => &mut line,
        };
        match pen.join {
            Join::Round => line.set("join", "round"),
            Join::Bevel => line.set("join", "bevel"),
            _ => &mut line,
        };
        out.set("stroke", line);
    }
}

fn clear(out: &mut Record, key: &str, alpha: u8) {
    if alpha != 255 {
        out.set(key, f64::from(alpha) / 255.);
    }
}

fn solid(c: Color) -> String {
    hex(Color { a: 255, ..c })
}

fn subpaths(path: &[PathElement]) -> Value {
    json!(contours(path))
}

/// The contours of a path, each with its commands.
pub(super) fn contours(path: &[PathElement]) -> Vec<Vec<Value>> {
    use PathElement::*;
    let mut out: Vec<Vec<Value>> = vec![];
    for e in path {
        let command = match *e {
            Move(p) => {
                out.push(vec![]);
                json!({"op":"M","x":p.x,"y":p.y})
            }
            Line(p) => json!({"op":"L","x":p.x,"y":p.y}),
            Quad(a, p) => json!({"op":"Q","x1":a.x,"y1":a.y,"x":p.x,"y":p.y}),
            Cubic(a, b, p) => json!({"op":"C","x1":a.x,"y1":a.y,"x2":b.x,"y2":b.y,"x":p.x,"y":p.y}),
            _ => json!({"op":"Z"}),
        };
        match out.last_mut() {
            Some(last) => last.push(command),
            None => out.push(vec![command]),
        }
    }
    out
}

/// A gradient in fractions of the box that it fills.
fn gradient(g: &Gradient, b: Rect) -> Value {
    let at = |p: Point| ((p.x - b.x) / b.width.max(1e-9), (p.y - b.y) / b.height.max(1e-9));
    let stops: Vec<_> = g.stops.iter().map(|s| json!({"offset":s.offset,"color":solid(s.color)})).collect();
    match g.line {
        GradientLine::Linear(from, to) => {
            let ((x0, y0), (x1, y1)) = (at(from), at(to));
            json!({"kind":"linear","x0":x0,"y0":y0,"x1":x1,"y1":y1,"stops":stops})
        }
        GradientLine::Radial { center, focal, radius } => {
            let ((cx, cy), (fx, fy)) = (at(center), at(focal));
            let r = radius / b.width.max(b.height).max(1e-9);
            json!({"kind":"radial","cx":cx,"cy":cy,"fx":fx,"fy":fy,"r":r,"stops":stops})
        }
    }
}

/// How an element is mixed with the page.
pub(super) fn mixed(e: &Effect, bounds: Rect) -> Value {
    let mut out = Record::default();
    if e.opacity != 1. {
        out.set("opacity", e.opacity);
    }
    if e.blend != Blend::Normal {
        out.some("blendMode", e.blend.css());
    }
    if e.turn != 0. {
        out.set("rotateDeg", e.turn);
    }
    if let Some((path, rule)) = &e.clip {
        let mut clip = Record::default();
        clip.set("subpaths", subpaths(path));
        if *rule == Winding::EvenOdd {
            clip.set("fillRule", "evenodd");
        }
        out.set("clipPath", clip);
    }
    out.some("maskGradient", e.mask.as_ref().map(|g| gradient(g, bounds)));
    out.into()
}
