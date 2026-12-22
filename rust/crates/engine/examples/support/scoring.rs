//! Read the original unit geometry and score independently of the search.
//! Known placements are supplied only in the isolated score probe.
use super::{dialogue::Timer, placement::*};
use postext_engine::{
    Result,
    comics::{Edge, Role, lettering::placement::*},
};
use serde_json::{Value, json};

pub(super) fn index(v: &Value) -> usize {
    v.as_u64().unwrap() as usize
}

pub(super) fn side(v: &str) -> PanelSide {
    match v {
        "start" => PanelSide::Start,
        "end" => PanelSide::End,
        "top" => PanelSide::Edge(Edge::Top),
        "bottom" => PanelSide::Edge(Edge::Bottom),
        "left" => PanelSide::Edge(Edge::Left),
        "right" => PanelSide::Edge(Edge::Right),
        _ => panic!("invalid side"),
    }
}

fn target(t: &Value, link: &Value) -> Target {
    if link.is_array() {
        let i = index(&link[0]);
        return match string(&link[1]) {
            "head" => Target::Head(i),
            "mouth" => Target::Mouth(i),
            _ => panic!("invalid anchor"),
        };
    }
    match string(&t["kind"]) {
        "none" => Target::None,
        "point" => Target::Point(read_point(&t["point"])),
        "offPanel" => Target::OffPanel { toward: opt_point(&t["toward"]), side: t["side"].as_str().map(side) },
        _ => panic!("invalid target"),
    }
}
fn body(b: &Value) -> Contour<'static> {
    Contour {
        hull: read_poly(&b["hull"]).into(),
        core: read_poly(&b["core"]).into(),
        bounds: read_rect(&b["bbox"]),
        center: read_point(&b["centre"]),
    }
}
fn variant(v: &Value) -> Variant<'static> {
    Variant {
        bodies: list(&v["bodies"]).iter().map(body).collect(),
        bounds: read_rect(&v["bbox"]),
        samples: read_poly(&v["samples"]).into(),
        rim: read_poly(&v["rim"]).into(),
        turned: ["rotate", "skew"].iter().any(|k| v[*k].as_f64().unwrap_or_default() != 0.),
        reshaped: flag(&v["reshaped"]),
        cost: v["cost"].as_f64().unwrap_or_default(),
    }
}
pub(super) fn units(row: &Value) -> Vec<Unit<'static>> {
    list(&row["units"])
        .iter()
        .enumerate()
        .map(|(i, u)| Unit {
            id: string(&u["id"]).into(),
            order: index(&u["order"]),
            em: num(&u["em"]),
            role: match string(&u["kind"]) {
                "balloon" => Role::Speech,
                "caption" => Role::Caption,
                "sfx" => Role::Sound,
                "note" => Role::Note,
                _ => panic!("invalid role"),
            },
            target: target(&u["target"], &row["identityOfTarget"][i]),
            pin: opt_point(&u["pin"]),
            position: u["position"].as_str().map(|k| Position::keyword(k).unwrap()),
            butt: flag(&u["butt"]),
            break_border: flag(&u["breakBorder"]),
            near: opt_point(&u["near"]),
            speaker: u["speaker"].as_str().map(Into::into),
            source: index(&u["sourceStart"])..index(&u["sourceEnd"]),
            variants: list(&u["variants"]).iter().map(variant).collect(),
        })
        .collect()
}

const LEVELS: [Level; 3] = [Level::Strict, Level::Border, Level::Cover];
fn poses(row: &Value, units: &[Unit<'_>]) -> Vec<Pose> {
    list(row)
        .iter()
        .map(|p| Pose {
            unit: units.iter().position(|u| &*u.id == string(&p["id"])).unwrap(),
            variant: index(&p["variant"]),
            at: read_point(&p["at"]),
            level: p.get("level").map_or(Level::Strict, |l| LEVELS[index(l)]),
        })
        .collect()
}

fn project((s, terms): &(Score, Terms)) -> Value {
    let mut detail = json!({});
    for (term, x) in terms.iter() {
        detail[term.name()] = x.into()
    }
    json!({"hard":s.hard,"soft":s.soft,"order":s.order,"cover":s.cover,"coverArt":s.cover_art,
        "reasons":s.reasons().map(Reason::name).collect::<Vec<_>>(),"terms":detail})
}

pub(super) fn scores(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    let panel = read_panel(&row["panel"]);
    let scene = panel.scene()?;
    let units = units(row);
    let contest = scene.contest(&units)?;
    let placed = poses(&row["winners"], &units);
    let mut points = OriginBuilder::default();
    let mut probes = Vec::new();
    for (unit, u) in units.iter().enumerate() {
        probes.push(*placed.iter().find(|p| p.unit == unit).unwrap());
        for variant in 0..u.variants.len() {
            let list = points.generate(&scene, contest.origins(unit, variant)?)?;
            let indices = [0, list.len() / 2, list.len() - 1];
            for (i, level) in LEVELS.into_iter().enumerate() {
                probes.push(Pose { unit, variant, at: list[indices[i]], level });
            }
        }
    }
    let scores: Vec<_> = rec.sample("scores", || {
        probes
            .iter()
            .map(|&p| {
                let mut terms = Terms::default();
                let score = contest.score(p, &placed, Some(&mut terms))?;
                Ok((score, terms))
            })
            .collect()
    })?;
    let mut values = scores.iter().map(project);
    let out = units
        .iter()
        .map(|u| {
            let winner = values.next().unwrap();
            let samples: Value = u.variants.iter().map(|_| values.by_ref().take(3).collect::<Value>()).collect();
            json!({"winner":winner,"samples":samples})
        })
        .collect();
    assert!(values.next().is_none());
    Ok(out)
}

fn placement(p: &Pose, units: &[Unit<'_>], level: bool) -> Value {
    let mut v = json!({"id":units[p.unit].id.as_ref(),"variant":p.variant,"at":super::balloons::point(p.at)});
    if level {
        v["level"] = json!(LEVELS.iter().position(|&l| l == p.level).unwrap())
    }
    v
}

pub(super) fn solve(row: &Value, rec: &mut impl Timer) -> Result<Value> {
    assert!(row.get("winners").is_none());
    let panel = read_panel(&row["panel"]);
    let units = units(row);
    if let Some(crossed) = row.get("crossed") {
        let poses = poses(crossed, &units);
        let solved =
            rec.sample("uncross", || panel.scene()?.contest(&units)?.uncross(&poses, SearchOptions::default()))?;
        return Ok(solved.iter().map(|p| placement(p, &units, false)).collect());
    }
    let primary: Vec<_> = list(&row["main"]).iter().map(index).collect();
    let options = SearchOptions { passes: index(&row["passes"]), primary: Some(&primary), ..SearchOptions::default() };
    let result = rec.sample("search", || panel.scene()?.contest(&units)?.solve(options))?;
    Ok(selection(&result, &units))
}

pub(super) fn selection(result: &Solution, units: &[Unit<'_>]) -> Value {
    let placed: Value = result.placed.iter().map(|p| placement(p, units, true)).collect();
    let diagnostics: Value = result.conflicts.iter().map(|d| diagnostic(d, &units[d.unit].id, 0)).collect();
    json!({"placed":placed,"diagnostics":diagnostics,"extended":result.requested_more})
}

pub(super) fn diagnostic(d: &Conflict, id: &str, base: usize) -> Value {
    json!({
        "itemId":id,"panelIndex":d.panel,"sourceStart":d.source.start+base,"sourceEnd":d.source.end+base,
        "reasons":d.reasons.iter().map(|r|r.name()).collect::<Vec<_>>(),
        "fallbacks":d.fallbacks.iter().map(|f|f.name()).collect::<Vec<_>>()
    })
}
