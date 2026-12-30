use super::{Record, hex, rect};
use crate::tree::value::{Value, json};
use crate::{
    Blend, Color, Effect, Gradient, GradientLine, PathElement, Point, Rect, Shape, Transform, Winding,
    paint::{Cap, Ink, Join, boxes::turned, outline},
    vdt::BoxPaint,
};

/// The surface of a box: a frame, or the paths of its outline with a tab.
pub(super) fn surface(bounds: Rect, paint: &BoxPaint, axes: Transform) -> Vec<Record> {
    if let Some(form) = paint.form.as_deref().filter(|f| f.joined && !paint.shapes.is_empty()) {
        let part = |(i, shape): (usize, &Shape)| {
            let mut out = path(shape, axes);
            if i < form.grounds {
                out.set("boxPart", "fill");
                return out;
            }
            let ink = shape.fill.as_ref().map(Ink::color);
            let own = form.borders.iter().flatten().filter(|(c, _)| Some(*c) == ink);
            let width = own.fold(0., |most: f64, (_, w)| most.max(*w));
            out.set("boxPart", "border").set("borderWidthPx", width * growth(axes));
            out
        };
        return paint.shapes.iter().enumerate().map(part).collect();
    }
    let mut out = Record::default();
    out.set("kind", "box").set("bbox", rect(axes.bounds(bounds)));
    match paint.form.as_deref().and_then(|f| Some((f, f.clip?))) {
        // The corners of its box cut a stripe.
        Some((form, clip)) => {
            let mut clip = rect(axes.bounds(clip.translate(bounds.origin())));
            let radii = turned(form.radii, form.borders, axes).0;
            clip["radii"] = json!(radii.map(|r| r * growth(axes)));
            out.set("box", json!({"backgroundColor":hex(form.fill),"borderWidthPx":0,"borderRadiusPx":0}));
            out.set("clip", clip);
        }
        None => _ = out.set("box", frame(paint, axes)),
    }
    vec![out]
}

/// How much larger a length is on other axes.
fn growth(axes: Transform) -> f64 {
    let [a, b, ..] = axes.0;
    a.hypot(b)
}

/// Whether a box leaves any ink.
pub(super) fn seen(paint: &BoxPaint) -> bool {
    paint.fill.a != 0 || paint.line().is_some() || !paint.shapes.is_empty()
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
    let grown = growth(axes);
    let mut out = Record::default();
    let Some(form) = paint.form.as_deref() else {
        if paint.fill.a != 0 {
            out.set("backgroundColor", hex(paint.fill));
        }
        let line = paint.line();
        out.some("borderColor", line.map(|(c, _)| hex(c)));
        out.set("borderWidthPx", line.map_or(0., |(_, w)| w * grown)).set("borderRadiusPx", paint.radius * grown);
        return out.into();
    };
    if form.fill.a != 0 || form.explicit_clear {
        out.set("backgroundColor", hex(form.fill));
    }
    let ground = paint.shapes.first().map(|s| s.transformed(axes));
    if let Some((Ink::Gradient(g), path)) = ground.as_ref().and_then(|s| Some((s.fill.as_ref()?, &s.path))) {
        out.set("backgroundGradient", gradient(g, outline::hull(path).unwrap_or_default(), true));
    }
    let (radii, sides) = turned(form.radii, form.borders, axes);
    let radii = radii.map(|r| r * grown);
    let sides = sides.map(|s| s.map(|(color, width)| (color, width * grown)));
    let most = |list: [f64; 4]| list.into_iter().fold(0., f64::max);
    let first = sides.iter().flatten().next();
    out.some("borderColor", first.map(|(color, _)| hex(*color)));
    out.set("borderWidthPx", most(sides.map(|s| s.map_or(0., |(_, width)| width))));
    out.set("borderRadiusPx", most(radii));
    if radii.iter().any(|r| *r != radii[0]) {
        out.set("borderRadiiPx", json!(radii));
    }
    if first.is_some() && sides.iter().any(|s| *s != sides[0]) {
        let [top, right, bottom, left] =
            sides.map(|s| s.map(|(color, width)| json!({"color":hex(color),"widthPx":width})));
        out.set("borderSides", json!({"top":top,"right":right,"bottom":bottom,"left":left}));
    }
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

/// Keep the stroke and its editable tips in one path. Including the
/// marker outlines as well would paint them twice.
pub(super) fn connector(shapes: &[Shape], marks: &[crate::vdt::ConnectorMark], bounds: Rect) -> Record {
    let mut out = Record::default();
    out.set("kind", "path").set("bbox", rect(bounds));
    if let Some(line) = shapes.first().filter(|_| shapes.len() > marks.len()) {
        drawn(&mut out, line, bounds);
    } else {
        out.set("subpaths", Vec::<Value>::new());
    }
    let markers = marks.iter().map(|m| {
        let mut marker = Record::default();
        marker.set("kind", m.kind).set("x", m.point.x).set("y", m.point.y);
        marker.set("angle", m.angle).set("color", hex(m.color)).set("sizePx", m.size);
        marker.some("widthPx", m.width);
        Value::from(marker)
    });
    out.set("markers", markers.collect::<Vec<_>>());
    out
}

/// Several paths as one element.
pub(super) fn group(shapes: &[Shape], bounds: Rect) -> Record {
    let items = shapes.iter().map(|s| {
        let mut out = Record::default();
        // A gradient runs over the box of the group.
        drawn(&mut out, s, bounds);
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
            out.set("fill", solid(g.stops[0].color)).set("fillGradient", gradient(g, hull, g.alpha().is_none()));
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

fn clear(out: &mut Record, key: &'static str, alpha: u8) {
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
fn gradient(g: &Gradient, b: Rect, per_stop: bool) -> Value {
    let at = |p: Point| ((p.x - b.x) / b.width.max(1e-9), (p.y - b.y) / b.height.max(1e-9));
    // A path can carry one opacity for the whole gradient. Mixed stops,
    // boxes and masks always carry their own alpha.
    let color = if per_stop { hex } else { solid };
    let stops: Vec<_> = g.stops.iter().map(|s| json!({"offset":s.offset,"color":color(s.color)})).collect();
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
    out.some("maskGradient", e.mask.as_ref().map(|g| gradient(g, bounds, true)));
    out.into()
}
