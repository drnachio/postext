//! The vector drawings of a design, and the way its elements are mixed
//! with the page: opacity, blend mode, turn, clip and mask.
use super::art::Layout;
use crate::{
    Color, Point, Rect, Transform,
    paint::{
        Blend, Cap, Effect, Gradient, GradientLine, GradientStop, Ink, Join, PathElement, Pen, Shape, Winding, faded,
        outline, parse_path_data,
    },
    style::dim,
};
use serde_json::Value;
use std::sync::Arc;

fn fraction(v: &Value) -> f64 {
    v.as_f64().map_or(0., |n| n.clamp(0., 1.))
}
fn opacity(v: &Value) -> f64 {
    v.as_f64().map_or(1., |n| n.clamp(0., 1.))
}
fn pair(v: &Value) -> Option<(f64, f64)> {
    Some((v[0].as_f64()?, v[1].as_f64()?))
}
fn blend(v: &Value) -> Blend {
    v.as_str().and_then(Blend::named).unwrap_or_default()
}
fn winding(v: &Value) -> Winding {
    if v == "evenodd" { Winding::EvenOdd } else { Winding::NonZero }
}
/// The size that the coordinates of a path refer to, a unit square when
/// none is given.
fn view(v: &Value) -> Option<(f64, f64)> {
    match v {
        Value::Null => Some((1., 1.)),
        Value::Array(size) if size.len() == 2 => pair(v).filter(|(w, h)| *w > 0. && *h > 0.),
        _ => None,
    }
}
fn contours(d: &Value) -> Option<Vec<PathElement>> {
    parse_path_data(d.as_str()?).ok().filter(|path| !path.is_empty())
}
/// The shape that an element cuts, on its box. It is the box itself when it
/// draws no path of its own.
pub(in crate::layout) fn contour(e: &Value, bounds: Rect) -> Vec<PathElement> {
    let own = e["d"].as_str().is_some_and(|d| !d.trim().is_empty());
    if !own {
        return outline::rectangle(bounds);
    }
    let path = contours(&e["d"]).zip(stretch(e, bounds));
    path.map(|(path, map)| outline::transformed(&path, map)).unwrap_or_default()
}

/// Stretch the view to a box, or fit it inside, centred.
fn stretch(e: &Value, bounds: Rect) -> Option<Transform> {
    let (w, h) = view(&e["viewBox"])?;
    let (sx, sy) = (bounds.width / w, bounds.height / h);
    Some(if e["preserveAspectRatio"] == "meet" {
        let k = sx.min(sy);
        Transform([k, 0., 0., k, bounds.x + (bounds.width - w * k) / 2., bounds.y + (bounds.height - h * k) / 2.])
    } else {
        Transform([sx, 0., 0., sy, bounds.x, bounds.y])
    })
}

/// A fill with several colours. One without stops has no ink of its own.
pub(in crate::layout) fn is_gradient(fill: &Value) -> bool {
    matches!(fill["kind"].as_str(), Some("linear" | "radial")) && fill["stops"].is_array()
}

/// A gradient on its box, with colours that `color` reads.
pub(in crate::layout) fn gradient(v: &Value, bounds: Rect, color: impl Fn(&Value) -> Color) -> Option<Gradient> {
    let mut stops: Vec<_> = crate::style::array(&v["stops"])
        .iter()
        .map(|s| GradientStop { offset: fraction(&s["offset"]), color: color(&s["color"]) })
        .collect();
    stops.sort_by(|a, b| a.offset.total_cmp(&b.offset));
    if let [only] = stops[..] {
        stops = vec![GradientStop { offset: 0., ..only }, GradientStop { offset: 1., ..only }];
    }
    let at = |(x, y): (f64, f64)| Point::new(bounds.x + x * bounds.width, bounds.y + y * bounds.height);
    let line = if v["kind"] == "radial" {
        let center = pair(&v["center"]).unwrap_or((0.5, 0.5));
        let radius = v["radius"].as_f64().filter(|r| *r > 0.).unwrap_or(0.5);
        GradientLine::Radial {
            center: at(center),
            focal: at(pair(&v["focal"]).unwrap_or(center)),
            radius: (radius * bounds.width.max(bounds.height).max(1.)).max(0.001),
        }
    } else if let (Some(from), Some(to)) = (pair(&v["from"]), pair(&v["to"])) {
        GradientLine::Linear(at(from), at(to))
    } else {
        // An angle as in CSS, on the unit square: 0 points up, 90 right.
        let (dx, dy) = v["angle"].as_f64().unwrap_or(180.).to_radians().sin_cos();
        let half = (dx.abs() + dy.abs()) / 2.;
        GradientLine::Linear(at((0.5 - dx * half, 0.5 + dy * half)), at((0.5 + dx * half, 0.5 - dy * half)))
    };
    (!stops.is_empty()).then(|| Gradient { line, stops: stops.into() })
}

impl Layout<'_> {
    /// The colour of a value, where the palette of the place has been read.
    pub(in crate::layout) fn color(&self, v: &Value) -> Option<Color> {
        let hex = self.source.palette(v);
        Color::from_hex(hex.as_deref().or_else(|| v["hex"].as_str()).or_else(|| v.as_str())?)
    }
    pub(super) fn fill(&self, fill: &Value, bounds: Rect) -> Option<Ink> {
        if !is_gradient(fill) {
            return self.color(fill).map(Ink::Solid);
        }
        gradient(fill, bounds, |c| self.color(c).unwrap_or(Color::CLEAR)).map(|g| Ink::Gradient(Arc::new(g)))
    }

    /// One path of a drawing.
    fn shape(&self, p: &Value, map: Transform, group: Option<Rect>) -> Option<Shape> {
        let px = |v: &Value, default: f64| dim(v, self.frames.dpi, self.styles.body.text.size, default).max(0.);
        let path = outline::transformed(&contours(&p["d"])?, map);
        let stroke = self.color(&p["stroke"]);
        let pen = stroke.map(|color| {
            let mut dash: Vec<f64> = crate::style::array(&p["dash"]).iter().map(|d| px(d, 0.)).collect();
            if dash.iter().all(|d| *d == 0.) {
                dash.clear();
            } else if dash.len() % 2 == 1 {
                dash.extend_from_within(..);
            }
            Pen {
                color: faded(color, opacity(&p["strokeOpacity"])),
                width: px(&p["width"], self.frames.dpi / 144.),
                dash: dash.into(),
                cap: match p["cap"].as_str() {
                    Some("round") => Cap::Round,
                    Some("square") => Cap::Square,
                    _ => Cap::Butt,
                },
                join: match p["join"].as_str() {
                    Some("round") => Join::Round,
                    Some("bevel") => Join::Bevel,
                    _ => Join::Miter,
                },
            }
        });
        // A gradient runs over the box of the group, or over the ink of a
        // path of its own.
        let area = group.or_else(|| {
            let half = pen.as_ref().map_or(0., |pen| pen.width / 2.);
            outline::hull(&path).map(|r| r.expand(half))
        })?;
        let fill = if p["fill"].is_null() {
            stroke.is_none().then_some(Ink::Solid(Color::BLACK))
        } else {
            self.fill(&p["fill"], area)
        };
        let fade = opacity(&p["fillOpacity"]);
        let fill = fill.map(|ink| ink.faded(fade));
        let shape =
            Shape { path: path.into(), fill, winding: winding(&p["fillRule"]), pen, opacity: 1., blend: Blend::Normal };
        Some(shape)
    }

    /// The paths of an element, on the page.
    pub(super) fn shapes(&self, e: &Value, bounds: Rect) -> Arc<[Shape]> {
        let Some(map) = stretch(e, bounds) else { return Arc::default() };
        let shapes: Vec<_> = if e["kind"] == "pathGroup" {
            let items = crate::style::array(&e["paths"]).iter();
            items
                .filter_map(|p| {
                    let shape = self.shape(p, map, Some(bounds))?;
                    Some(Shape { opacity: opacity(&p["opacity"]), blend: blend(&p["blendMode"]), ..shape })
                })
                .collect()
        } else {
            self.shape(e, map, None).into_iter().collect()
        };
        match self.projection {
            Some(t) if t != Transform::IDENTITY => shapes.iter().map(|s| s.transformed(t)).collect(),
            _ => shapes.into(),
        }
    }

    /// How an element is mixed with the page. The clip refers to its box,
    /// and the turn and the mask to its ink, which are the same place but
    /// for a path.
    pub(super) fn effect(&self, e: &Value, bounds: Rect, inked: Rect) -> Option<Arc<Effect>> {
        let clip = &e["clip"];
        let path = match clip["kind"].as_str() {
            Some("rect") => {
                let part = |k: usize, default: f64| clip["rect"][k].as_f64().unwrap_or(default);
                let r = Rect::new(
                    bounds.x + part(0, 0.) * bounds.width,
                    bounds.y + part(1, 0.) * bounds.height,
                    part(2, 1.) * bounds.width,
                    part(3, 1.) * bounds.height,
                );
                // Up to a half, a radius is a part of the smaller side.
                let radius = clip["radius"].as_f64().unwrap_or(0.).max(0.);
                let radius = if radius <= 0.5 { radius * r.width.min(r.height) } else { radius };
                Some(outline::rounded_corners(r, [radius; 4]))
            }
            Some("path") => contours(&clip["d"]).zip(view(&clip["viewBox"])).map(|(path, (w, h))| {
                let map = Transform([bounds.width / w, 0., 0., bounds.height / h, bounds.x, bounds.y]);
                outline::transformed(&path, map)
            }),
            _ => None,
        };
        let mask = &e["mask"];
        let turn = e["rotate"].as_f64().unwrap_or(0.);
        // The mask turns with the element, and its clip stays.
        let turned = Transform::rotation(turn.to_radians(), inked.center());
        let effect = Effect {
            opacity: opacity(&e["opacity"]),
            blend: blend(&e["blendMode"]),
            turn,
            clip: path.map(|path| (path.into(), winding(&clip["fillRule"]))),
            mask: (mask["kind"] == "gradient")
                .then(|| gradient(&mask["gradient"], inked, |c| self.color(c).unwrap_or(Color::CLEAR)))
                .flatten()
                .map(|g| g.transformed(turned)),
        };
        (effect != Effect::default()).then(|| Arc::new(effect))
    }
}
