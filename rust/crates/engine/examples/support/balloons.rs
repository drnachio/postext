//! Differential projection for the lettering primitives. All exchange
//! conversions, including input styles, stay outside the measured calls.
use super::dialogue::Timer;
use postext_engine::{
    PathElement::{self, *},
    Point, Rect, Result,
    comics::{
        Placement, Writing,
        lettering::{Body, BodyBuilder, BodyKind, Dash, Presets, Style, Tail, TailKind, TailOptions, path_data},
    },
};
use serde_json::{Value, json};

pub(super) fn style(s: &Style) -> Value {
    let mut v = json!({"id":s.id.as_ref(),"shape":format!("{:?}",s.outline.shape).to_lowercase(),
        "fill":s.fill.as_ref(),"stroke":s.stroke.as_ref(),"strokeWidth":s.stroke_width,
        "roundness":s.outline.roundness,"padding":s.outline.padding,"tail":format!("{:?}",s.tail.kind).to_lowercase(),
        "tailWidth":s.tail.width,"tailReach":s.tail.reach,
        "target":if s.head{"head"}else{"mouth"},"fontFamily":s.family.as_ref(),"fontSizePx":s.size,
        "lineHeight":s.line_height,"fontWeight":s.weight,"color":s.color.as_ref(),
        "textTransform":if s.uppercase{"uppercase"}else{"none"},
        "align":if s.align_start{"start"}else{"center"},
        "emphasis":if s.preserve_emphasis{"as-written"}else{"bold-italic"},
        "writingMode":match s.writing{Some(Writing::Horizontal)=>"horizontal",Some(Writing::Vertical)=>"vertical",None=>"auto"},
        "maxColumnChars":s.max_column_chars});
    if let Some(i) = s.italic {
        v["italic"] = i.into()
    }
    if let Some(dash) = &s.dash {
        v["dash"] = match dash {
            Dash::Standard => true.into(),
            Dash::Pattern(p) => json!(p.as_ref()),
        }
    }
    if let Some(a) = s.aspect {
        v["aspect"] = a.into()
    }
    if let Some(Placement::Keyword(k)) = s.position {
        v["position"] = k.into()
    }
    if s.butt {
        v["butt"] = true.into()
    }
    if s.outline.halo != 0. {
        v["halo"] = s.outline.halo.into()
    }
    if let Some(c) = &s.halo_color {
        v["haloColor"] = c.as_ref().into()
    }
    if s.rotate != 0. {
        v["rotate"] = s.rotate.into()
    }
    v
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

pub(super) fn read(s: &Value) -> Style {
    let mut style = Presets::new(num(&s["fontSizePx"]), "und").styles().unwrap().into_iter().next().unwrap();
    let o = &mut style.outline;
    o.shape = match s["shape"].as_str().unwrap() {
        "oval" => BodyKind::Oval,
        "rectangle" => BodyKind::Rectangle,
        "rounded" => BodyKind::Rounded,
        "none" => BodyKind::None,
        "wavy" => BodyKind::Wavy,
        "electric" => BodyKind::Electric,
        "cloud" => BodyKind::Cloud,
        "burst" => BodyKind::Burst,
        k => panic!("shape {k}"),
    };
    o.wobble = s["wobble"].as_f64().unwrap_or_default();
    o.padding = num(&s["padding"]);
    o.roundness = s["roundness"].as_f64();
    o.radius = s["radius"].as_f64();
    o.halo = s["halo"].as_f64().unwrap_or_default();
    o.burst_points = s["burstPoints"].as_f64();
    o.burst_depth = s["burstDepth"].as_f64();
    o.burst_depth_ratio = s["burstDepthRatio"].as_f64();
    style.tail.width = num(&s["tailWidth"]);
    style.tail.gap = s["tailGap"].as_f64();
    style.tail.reach = s["tailReach"].as_f64();
    style.stroke_width = num(&s["strokeWidth"]);
    style.dash = match &s["dash"] {
        Value::Bool(true) => Some(Dash::Standard),
        Value::Array(a) => Some(Dash::Pattern(a.iter().map(num).collect())),
        _ => None,
    };
    style
}

pub(super) fn point(p: Point) -> Value {
    json!({"x":p.x,"y":p.y})
}
pub(super) fn rect(r: Rect) -> Value {
    json!({"x":r.x,"y":r.y,"width":r.width,"height":r.height})
}
fn path(p: &[PathElement]) -> Value {
    p.iter()
        .map(|op| match *op {
            Move(p) => json!({"op":"M","pts":[point(p)]}),
            Line(p) => json!({"op":"L","pts":[point(p)]}),
            Quad(a, b) => json!({"op":"Q","pts":[point(a),point(b)]}),
            Cubic(a, b, c) => json!({"op":"C","pts":[point(a),point(b),point(c)]}),
            Close => json!({"op":"Z","pts":[]}),
        })
        .collect()
}
pub(super) fn show(body: &Body) -> Value {
    let points = |p: &[Point]| -> Value { p.iter().copied().map(point).collect() };
    let mut v = json!({"cmds":path(body.path()),"hull":points(body.hull()),"core":points(body.core()),
        "bbox":rect(body.bounds()),"centre":point(body.center()),"em":body.em()});
    if let Some(axes) = body.axes() {
        v["axes"] = json!({"a":axes.a,"b":axes.b})
    }
    if body.is_star() {
        v["star"] = true.into()
    }
    v
}
fn tail(t: &Option<Tail>) -> Value {
    let Some(t) = t else { return Value::Null };
    let mut v = json!({"cmds":path(&t.path),"tip":point(t.tip),"base":point(t.base)});
    if let Some(p) = &t.body {
        v["body"] = path(p)
    }
    v
}

pub(super) fn project(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    if row.get("fontSizePx").is_some() {
        let mut preset = Presets::new(num(&row["fontSizePx"]), row["locale"].as_str().unwrap());
        preset.family = row["fontFamily"].as_str();
        preset.sfx_family = row["sfxFontFamily"].as_str();
        preset.line_height = row["lineHeight"].as_f64();
        return Ok(rec.sample("preset", || preset.styles())?.iter().map(|s| (s.id.to_string(), style(s))).collect());
    }
    let ink: Vec<_> = row["ink"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| Rect::new(num(&r["x"]), num(&r["y"]), num(&r["width"]), num(&r["height"])))
        .collect();
    let em = num(&row["em"]);
    let seed = row["seed"].as_str().unwrap();
    let style = read(&row["style"]);
    let dx = num(&row["dx"]);
    let dy = num(&row["dy"]);
    let body = rec.sample("body", || Body::build(&ink, em, style.outline, seed))?;
    let mut builder = BodyBuilder::default();
    let retained = rec.sample("retained", || builder.build(&ink, em, style.outline, seed))?;
    assert_eq!(body, retained);
    let moved = rec.sample("move", || body.clone().translated(Point::new(dx, dy)))?;
    let Point { x, y } = body.center();
    let opts = TailOptions { stroke_width: style.stroke_width, ..Default::default() };
    use TailKind::*;
    let targets = [
        (Curved, Point::new(x + 16. * em, y + 11. * em), TailOptions { bend: -1., ..opts }),
        (
            Curved,
            Point::new(x - 14. * em, y + 13. * em),
            TailOptions { bend: 1., face: Some(Rect::new(x - 14.9 * em, y + 11.1 * em, 3. * em, 3. * em)), ..opts },
        ),
        (Wedge, Point::new(x + dx, y + dy), TailOptions { off_panel: true, ..opts }),
        (Zigzag, Point::new(x + 4.25 * em, y - 12. * em), opts),
        (Bubbles, Point::new(x + 13. * em, y + 0.3 * em), opts),
        (Curved, Point::new(x, y), opts),
        (Wedge, Point::new(x + 0.15 * em, y + 0.08 * em), opts),
        (None, Point::new(x + dx, y + dy), opts),
    ];
    let tails = rec.sample("tails", || {
        targets
            .iter()
            .map(|&(kind, target, options)| {
                body.tail(target, postext_engine::comics::lettering::TailStyle { kind, ..style.tail }, options)
            })
            .collect::<Result<Vec<_>>>()
    })?;
    let neck = rec.sample("neck", || body.neck(&moved, style.stroke_width))?;
    let lengths: Vec<_> = [0., 0.2, 0.35, 1., 1.25, 2.5, 3., 8., 11., 30.]
        .into_iter()
        .enumerate()
        .map(|(i, f)| style.tail.length(em * f, em, i % 2 == 1))
        .collect();
    let paths: Vec<_> = [body.path(), moved.path(), &neck]
        .into_iter()
        .chain(tails.iter().flatten().flat_map(|t| [t.path.as_slice(), t.body.as_deref().unwrap_or_default()]))
        .collect();
    let svg = rec.sample("paths", || Ok(paths.iter().map(|p| path_data(p)).collect::<Vec<_>>()))?;
    let tails: Value = tails.iter().map(tail).collect();
    Ok(json!({"body":show(&body),"moved":show(&moved),"tails":tails,"neck":path(&neck),
        "lengths":lengths,"dash":style.dashes().as_deref(),"svg":svg}))
}
