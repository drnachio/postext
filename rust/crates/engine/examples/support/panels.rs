//! In-process replay from styled utterances, font bytes and the resolved
//! panel. No break, measurement, contour or previous winner is supplied.
use super::{
    balloons::{self, point, rect},
    dialogue::Timer,
    display::block,
    placement::*,
    scoring::{self, index, side},
    setting::text_style,
};
use postext_engine::{
    CancellationToken, Result, Typesetter,
    comics::{
        Placement, Role, Writing,
        lettering::{panel::*, placement::*, *},
    },
};
use serde_json::{Value, json};

fn writing(v: &Value) -> Option<Writing> {
    match v.as_str()? {
        "auto" => None,
        "vertical" => Some(Writing::Vertical),
        "horizontal" => Some(Writing::Horizontal),
        k => panic!("writing {k}"),
    }
}

fn read_style(s: &Value) -> Style {
    let mut m = balloons::read(s);
    m.id = string(&s["id"]).into();
    text_style(s, &mut m);
    m.tail.kind = match string(&s["tail"]) {
        "curved" => TailKind::Curved,
        "wedge" => TailKind::Wedge,
        "bubbles" => TailKind::Bubbles,
        "zigzag" => TailKind::Zigzag,
        "none" => TailKind::None,
        k => panic!("tail {k}"),
    };
    m.head = s["target"] == "head";
    m.position = match s["position"].as_str() {
        Some("auto") | None => None,
        Some(p) => Some(Placement::Keyword(
            ["top-start", "top", "top-end", "bottom-start", "bottom", "bottom-end"]
                .into_iter()
                .find(|&v| p == v)
                .unwrap(),
        )),
    };
    m.fill = string(&s["fill"]).into();
    m.stroke = string(&s["stroke"]).into();
    m.writing = writing(&s["writingMode"]);
    m.butt = flag(&s["butt"]);
    m.rotate = s["rotate"].as_f64().unwrap_or_default();
    m.halo_color = s["haloColor"].as_str().map(Into::into);
    m
}

fn read_text(x: &Value) -> Result<LetterText> {
    if let Some(s) = x["text"].as_str() {
        return Ok(LetterText::plain(s));
    }
    let map: Vec<_> = list(&x["sourceMap"]).iter().map(index).collect();
    let mut at = 0;
    let mut text = LetterText::default();
    for span in list(&x["text"]) {
        let s = string(&span["text"]);
        let end = at + s.encode_utf16().count();
        let m = Marks { bold: flag(&span["bold"]), italic: flag(&span["italic"]), ..Marks::default() };
        text.append(s, &m, &map[at..end])?;
        at = end;
    }
    assert_eq!(map.len(), at);
    Ok(text)
}

fn mode(k: &str) -> JoinMode {
    match k {
        "butt" => JoinMode::Butt,
        "connector" => JoinMode::Connector,
        "separate" => JoinMode::Separate,
        _ => panic!("join {k}"),
    }
}

fn item(x: &Value) -> Result<LetterItem> {
    let role = match string(&x["kind"]) {
        "balloon" => Role::Speech,
        "caption" => Role::Caption,
        "note" => Role::Note,
        "sfx" => Role::Sound,
        k => panic!("kind {k}"),
    };
    let mut entry = LetterItem::new(string(&x["id"]), index(&x["order"]), role, read_text(x)?, read_style(&x["style"]));
    entry.source = index(&x["sourceStart"])..index(&x["sourceEnd"]);
    entry.mapped = x.get("sourceMap").is_some();
    let target = &x["tailTarget"];
    entry.options = ItemOptions {
        speaker: x["speaker"].as_str().map(Into::into),
        join: match &x["join"] {
            Value::Null => Join::Auto,
            Value::Bool(true) => Join::Always,
            Value::Bool(false) => Join::Mode(JoinMode::Separate),
            v => Join::Mode(mode(string(v))),
        },
        voice: if x["tail"] == "none" {
            Voice::Silent
        } else if let Some(q) = opt_point(target) {
            Voice::At(q)
        } else if let Some(direction) = target.as_str() {
            Voice::Side(side(direction))
        } else {
            Voice::Speaker
        },
        pin: opt_point(&x["pin"]),
        position: x["position"].as_str().and_then(Position::keyword),
        break_border: flag(&x["breakBorder"]),
        rotate: x["rotate"].as_f64(),
        skew: x["skew"].as_f64(),
        scale: x["sizeScale"].as_f64(),
        writing: writing(&x["writingMode"]),
    };
    Ok(entry)
}
fn turn(out: &mut Value, rotation: f64, skew: f64) {
    if rotation != 0. {
        out["rotate"] = rotation.into()
    }
    if skew != 0. {
        out["skew"] = skew.into()
    }
}

fn alternatives(plan: &PanelPlan<'_>) -> Result<Value> {
    let mut variants = Vec::new();
    for (i, u) in plan.units().iter().enumerate() {
        let mut group = Vec::new();
        for (j, v) in u.variants.iter().enumerate() {
            let mut bodies = Vec::new();
            for k in 0..v.bodies.len() {
                bodies.push(balloons::show(&plan.body(i, j, k)?))
            }
            let mut out = json!({"bodies":bodies,"reshaped":v.reshaped,"bbox":rect(v.bounds),"samples":poly(&v.samples),"rim":poly(&v.rim)});
            let (r, s) = plan.effect(i).unwrap();
            turn(&mut out, r, s);
            if v.cost != 0. {
                out["cost"] = v.cost.into()
            }
            group.push(out)
        }
        variants.push(group)
    }
    Ok(json!({"main":plan.primary(),"variants":variants,"pick":scoring::selection(plan.selection(),plan.units())}))
}

pub(super) fn balloon(result: &Lettered, i: usize, b: &Balloon, start: usize) -> Value {
    let local = result.range(i).unwrap();
    let range = start + local.start..start + local.end;
    let mut main = block(&b.text.block);
    main["sourceStart"] = range.start.into();
    main["sourceEnd"] = range.end.into();
    if let Some(printed) = &b.printed {
        main["sourceText"] = json!(printed.text);
        main["sourceMap"] = printed.offsets.iter().map(|x| Value::from(x + result.base() + start)).collect();
    }
    let mut text = vec![main];
    text.extend(b.text.readings.iter().map(super::display::reading));
    let kind = match b.role {
        Role::Speech => "balloon",
        Role::Caption => "caption",
        Role::Note => "note",
        Role::Sound => "sfx",
    };
    let s = &b.style;
    let mut out = json!({"id":b.id.as_ref(),"panelIndex":result.index(),"order":b.order,"kind":kind,
        "style":s.id.as_ref(),"sourceStart":range.start,"sourceEnd":range.end,"group":b.group,"text":text,"bbox":rect(b.bounds)});
    if let Some(who) = &b.speaker {
        out["speaker"] = json!(who.as_ref())
    }
    if let Some(body) = &b.shape {
        let mut sh = json!({"d":path_data(&body.path),"fill":s.fill.as_ref(),"stroke":s.stroke.as_ref(),"strokeWidth":s.stroke_width});
        if let Some(dash) = &body.dash {
            sh["dash"] = json!(dash.as_ref())
        }
        if let Some(gap) = body.double_gap {
            sh["double"] = json!({"gap":gap})
        }
        out["shape"] = sh
    }
    if let Some(p) = b.tail_tip {
        out["tailTip"] = point(p)
    }
    turn(&mut out, b.rotate, b.skew);
    if s.outline.halo > 0. {
        out["halo"] = json!({"width":s.outline.halo,"color":s.halo_color.as_deref().unwrap_or("#ffffff")})
    }
    out
}

pub(super) fn project(
    row: &Value,
    letterer: &mut Letterer,
    faces: &mut Typesetter,
    rec: &mut impl Timer,
    inspect: bool,
    painter: Option<&mut LetterPainter>,
) -> Result<Value> {
    let panel = read_panel(&row["panel"]);
    let items = list(&row["items"]).iter().map(item).collect::<Result<Vec<_>>>()?;
    let env = &row["env"];
    let mut policy = PanelPolicy {
        strict: flag(&env["strictPlacement"]),
        group_base: env.get("groupBase").map(index).unwrap_or_default(),
        mirrored: flag(&env["mirrored"]),
        ..PanelPolicy::default()
    };
    if let Some(k) = env["joinSameSpeaker"].as_str() {
        policy.join = mode(k)
    }
    if let Some(v) = env.get("passes") {
        policy.passes = index(v)
    }
    let cancel = CancellationToken::new();
    if inspect {
        return alternatives(&letterer.plan(faces, &panel, &items, &policy, &cancel)?);
    }
    if let Some(painter) = painter {
        let result = letterer.compose_with(faces, &panel, &items, &policy, &cancel)?;
        let draw = rec.sample("shaped", || {
            result.balloons().iter().map(|b| painter.paint(faces, &b.prepared, &b.text)).collect::<Result<Vec<_>>>()
        })?;
        return result
            .balloons()
            .iter()
            .zip(&draw)
            .map(|(b, paint)| super::display::drawing(painter, faces, &b.prepared, &b.text, paint))
            .collect();
    }
    let first = rec.sample("fresh", || {
        letterer.clear();
        letterer.compose_with(faces, &panel, &items, &policy, &cancel)
    })?;
    let cached = rec.sample("cached", || letterer.compose_with(faces, &panel, &items, &policy, &cancel))?;
    // Repeat returns the first uncached sample. Later iterations
    // evicted it, so compare values here and identities across hits.
    assert_eq!(first, cached);
    assert!(cached.shares_layout(&letterer.compose_with(faces, &panel, &items, &policy, &cancel)?));
    let balloons: Value = cached.balloons().iter().enumerate().map(|(i, b)| balloon(&cached, i, b, 0)).collect();
    let diagnostics: Value =
        cached.conflicts().iter().map(|d| scoring::diagnostic(&d.detail, &d.item, cached.base())).collect();
    Ok(json!({"balloons":balloons,"diagnostics":diagnostics}))
}
