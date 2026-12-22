//! Interchange for the placement probes. All geometric decisions and
//! the search are made on borrowed native inputs, outside JSON.
use super::{
    balloons::{point, rect},
    dialogue::Timer,
};
use postext_engine::{
    Point, Rect, Result,
    comics::{Direction, Writing, lettering::placement::*},
};
use serde_json::{Value, json};

pub(super) fn string(v: &Value) -> &str {
    v.as_str().unwrap()
}
pub(super) fn num(v: &Value) -> f64 {
    v.as_f64().unwrap()
}
pub(super) fn flag(v: &Value) -> bool {
    v.as_bool().unwrap_or_default()
}
pub(super) fn list(v: &Value) -> &[Value] {
    v.as_array().map(Vec::as_slice).unwrap_or_default()
}
pub(super) fn read_point(v: &Value) -> Point {
    Point::new(num(&v["x"]), num(&v["y"]))
}
pub(super) fn read_rect(v: &Value) -> Rect {
    Rect::new(num(&v["x"]), num(&v["y"]), num(&v["width"]), num(&v["height"]))
}
pub(super) fn read_poly(v: &Value) -> Vec<Point> {
    list(v).iter().map(read_point).collect()
}
pub(super) fn opt_point(v: &Value) -> Option<Point> {
    v.as_object().map(|_| read_point(v))
}
fn opt_rect(v: &Value) -> Option<Rect> {
    v.as_object().map(|_| read_rect(v))
}
fn read_rects(v: &Value) -> Vec<Rect> {
    list(v).iter().map(read_rect).collect()
}

pub(super) fn read_panel(v: &Value) -> PanelArea {
    let mut p = PanelArea::new(v["index"].as_u64().unwrap() as usize, read_poly(&v["polygon"]));
    p.bounds = read_rect(&v["bbox"]);
    p.inset = num(&v["insetPx"]);
    p.border = v["borderPx"].as_f64().unwrap_or_default();
    p.direction = if v["direction"] == "rtl" { Direction::Rtl } else { Direction::Ltr };
    p.writing = if v["writingMode"] == "vertical" { Writing::Vertical } else { Writing::Horizontal };
    p.locale = string(&v["locale"]).into();
    p.dpi = num(&v["dpi"]);
    p.anchors = list(&v["anchors"])
        .iter()
        .map(|a| Anchor {
            id: string(&a["id"]).into(),
            mouth: read_point(&a["mouth"]),
            head: opt_point(&a["head"]),
            face: opt_rect(&a["face"]),
            visible: flag(&a["visible"]),
        })
        .collect();
    p.faces = read_rects(&v["faces"]);
    p.avoid = list(&v["avoid"]).iter().map(|a| Obstacle { bounds: read_rect(a), guard: flag(&a["guard"]) }).collect();
    p.soft = list(&v["softAvoid"])
        .iter()
        .map(|a| Zone {
            bounds: read_rect(a),
            weight: a["weight"].as_f64(),
            owner: a["owner"].as_str().map(Into::into),
        })
        .collect();
    p.keep_out = read_rects(&v["keepOut"]);
    p.neighbours = read_rects(&v["neighbours"]);
    p.over = list(&v["over"]).iter().map(read_poly).collect();
    p.limit = opt_rect(&v["limit"]);
    p.trim = opt_rect(&v["trim"]);
    p.sheet = opt_rect(&v["sheet"]);
    p.foreign =
        list(&v["foreign"]).iter().map(|r| ForeignBox { bounds: read_rect(r), round: flag(&r["round"]) }).collect();
    p.foreign_tails = list(&v["foreignTails"]).iter().map(|s| [read_point(&s[0]), read_point(&s[1])]).collect();
    p.foreign_art = list(&v["foreignArt"])
        .iter()
        .map(|a| ForeignArt {
            bounds: read_rect(&a["rect"]),
            kind: if a["kind"] == "face" {
                ArtKind::Face
            } else if flag(&a["guard"]) {
                ArtKind::Guard
            } else {
                ArtKind::Avoid
            },
            within: read_poly(&a["within"]),
            under: list(&a["under"]).iter().map(read_poly).collect(),
        })
        .collect();
    p
}

pub(super) fn poly(points: &[Point]) -> Value {
    points.iter().copied().map(point).collect()
}
pub(super) fn rects(rs: &[Rect]) -> Value {
    rs.iter().copied().map(rect).collect()
}
pub(super) fn polygons(ps: &[Vec<Point>]) -> Value {
    ps.iter().map(|p| poly(p)).collect()
}

fn view(s: &Scene<'_>) -> Value {
    let panel = s.panel();
    let mut v = json!({"visible":poly(s.visible()),"live":poly(s.live()),"buttPoly":poly(s.border()),"visBox":rect(s.bounds()),
        "faces":rects(s.faces()),"mouths":poly(s.mouths()),"fwd":s.forward(),"bleeds":s.bleeds(),
        "neighbours":rects(&panel.neighbours),"keepOut":rects(&panel.keep_out),"over":polygons(&panel.over)});
    for (name, r) in [("limit", panel.limit), ("edge", s.edge()), ("edgeSfx", s.effect_edge())] {
        if let Some(r) = r {
            v[name] = rect(r)
        }
    }
    v["avoid"] = panel
        .avoid
        .iter()
        .map(|r| {
            let mut b = rect(r.bounds);
            if r.guard {
                b["guard"] = true.into()
            }
            b
        })
        .collect();
    v["soft"] = s
        .zones()
        .map(|(r, touch)| {
            let mut b = rect(r.bounds);
            if let Some(w) = r.weight {
                b["weight"] = w.into()
            }
            if let Some(id) = &r.owner {
                b["owner"] = id.as_ref().into()
            }
            if touch {
                b["contact"] = true.into()
            }
            b
        })
        .collect();
    v["foreign"] = panel
        .foreign
        .iter()
        .map(|r| {
            let mut b = rect(r.bounds);
            if r.round {
                b["round"] = true.into()
            }
            b
        })
        .collect();
    v["foreignTails"] = panel.foreign_tails.iter().map(|s| poly(s)).collect();
    v["foreignArt"]=panel.foreign_art.iter().map(|a|{
        let mut b=json!({"rect":rect(a.bounds),"kind":if a.kind==ArtKind::Face{"face"}else{"avoid"},"within":poly(&a.within)});
        if a.kind==ArtKind::Guard{b["guard"]=true.into()}
        if !a.under.is_empty(){b["under"]=polygons(&a.under)}
        b
    }).collect();
    v
}
fn specs(u: &Value) -> Vec<OriginSpec> {
    list(&u["variants"])
        .iter()
        .map(|v| OriginSpec {
            bounds: read_rect(&v["bbox"]),
            target: opt_point(&u["target"]["point"]).or_else(|| opt_point(&u["near"])),
            em: num(&u["em"]),
            effect: u["kind"] == "sfx",
        })
        .collect()
}

pub(super) fn project(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    use Position::*;
    let panel = read_panel(&row["panel"]);
    let units: Vec<_> = list(&row["units"]).iter().map(specs).collect();
    let scene = rec.sample("scene", || panel.scene())?;
    let mut buffer = OriginBuilder::default();
    let options: Vec<Vec<Vec<Point>>> = rec.sample("origins", || {
        units.iter().map(|u| u.iter().map(|spec| Ok(buffer.generate(&scene, *spec)?.to_vec())).collect()).collect()
    })?;
    let mut edges = Vec::new();
    for u in &units {
        let mut item = Vec::new();
        for spec in u {
            let mut corners = Vec::new();
            for pos in [TopStart, Top, TopEnd, BottomStart, Bottom, BottomEnd] {
                for butt in [false, true] {
                    corners.push(point(scene.position(spec.bounds, pos, butt, None)?));
                }
            }
            item.push(corners);
        }
        edges.push(item)
    }
    let options: Value = options.iter().map(|u| polygons(u)).collect();
    Ok(json!({"view":view(&scene),"options":options,"edges":edges}))
}
