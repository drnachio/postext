//! An independent readback of the typed page-to-panel boundary.
use super::{
    balloons::{point, rect},
    catalogue,
    placement::{poly, polygons, rects},
    utterance,
};
use postext_engine::comics::{
    Direction, Edge, Role, Script, Sheet, Utterance, Writing,
    lettering::{
        panel::{ItemOptions, Join, LetterItem, PanelPolicy, Voice},
        placement::*,
    },
};
use serde_json::{Value, json};

fn input(p: &PanelArea) -> Value {
    let anchors: Value = p
        .anchors
        .iter()
        .map(|a| {
            let mut v = json!({"id":&*a.id,"mouth":point(a.mouth),"visible":a.visible});
            if let Some(q) = a.head {
                v["head"] = point(q)
            }
            if let Some(b) = a.face {
                v["face"] = rect(b)
            }
            v
        })
        .collect();
    let avoid: Value = p
        .avoid
        .iter()
        .map(|a| {
            let mut r = rect(a.bounds);
            if a.guard {
                r["guard"] = true.into()
            }
            r
        })
        .collect();
    let soft: Value = p
        .soft
        .iter()
        .map(|a| {
            let mut r = rect(a.bounds);
            if let Some(n) = a.weight {
                r["weight"] = n.into()
            }
            if let Some(id) = &a.owner {
                r["owner"] = id.as_ref().into()
            }
            r
        })
        .collect();
    let foreign: Value = p
        .foreign
        .iter()
        .map(|a| {
            let mut r = rect(a.bounds);
            if a.round {
                r["round"] = true.into()
            }
            r
        })
        .collect();
    let mut v = json!({"index":p.index,"polygon":poly(&p.polygon),"bbox":rect(p.bounds),
        "insetPx":p.inset,"direction":if p.direction==Direction::Ltr{"ltr"}else{"rtl"},
        "writingMode":writing(p.writing),"locale":&*p.locale,"dpi":p.dpi,
        "anchors":anchors,"avoid":avoid,"softAvoid":soft,"neighbours":rects(&p.neighbours),
        "keepOut":rects(&p.keep_out),"foreign":foreign});
    if !p.faces.is_empty() {
        v["faces"] = rects(&p.faces)
    }
    if p.border > 0. {
        v["borderPx"] = p.border.into()
    }
    if !p.over.is_empty() {
        v["over"] = polygons(&p.over)
    }
    for (field, b) in [("limit", p.limit), ("trim", p.trim), ("sheet", p.sheet)] {
        if let Some(b) = b {
            v[field] = rect(b)
        }
    }
    if !p.foreign_tails.is_empty() {
        v["foreignTails"] = p.foreign_tails.iter().map(|pair| poly(pair)).collect()
    }
    if !p.foreign_art.is_empty() {
        v["foreignArt"]=p.foreign_art.iter().map(|a|{
            let mut r=json!({"kind":if a.kind==ArtKind::Face{"face"}else{"avoid"},"rect":rect(a.bounds),"within":poly(&a.within)});
            if a.kind==ArtKind::Guard{r["guard"]=true.into()}
            if !a.under.is_empty(){r["under"]=polygons(&a.under)}
            r
        }).collect()
    }
    assert_eq!(&super::placement::read_panel(&v), p);
    v
}

fn writing(w: Writing) -> &'static str {
    if w == Writing::Vertical { "vertical" } else { "horizontal" }
}

fn options(v: &mut Value, o: &ItemOptions) {
    if let Some(s) = &o.speaker {
        v["speaker"] = s.as_ref().into()
    }
    match o.join {
        Join::Always => v["join"] = true.into(),
        Join::Mode(_) => v["join"] = false.into(),
        Join::Auto => {}
    }
    if let Some(pin) = o.pin {
        v["pin"] = point(pin)
    }
    if let Some(p) = o.position {
        v["position"] = match p {
            Position::TopStart => "top-start",
            Position::Top => "top",
            Position::TopEnd => "top-end",
            Position::BottomStart => "bottom-start",
            Position::Bottom => "bottom",
            Position::BottomEnd => "bottom-end",
        }
        .into()
    }
    match o.voice {
        Voice::Speaker => {}
        Voice::Silent => v["tail"] = "none".into(),
        Voice::At(q) => v["tailTarget"] = point(q),
        Voice::Side(s) => {
            v["tailTarget"] = match s {
                PanelSide::Start => "start",
                PanelSide::End => "end",
                PanelSide::Edge(Edge::Left) => "left",
                PanelSide::Edge(Edge::Right) => "right",
                PanelSide::Edge(Edge::Top) => "top",
                PanelSide::Edge(Edge::Bottom) => "bottom",
            }
            .into()
        }
    }
    if o.break_border {
        v["breakBorder"] = true.into()
    }
    if let Some(w) = o.writing {
        v["writingMode"] = writing(w).into()
    }
    for (k, n) in [("rotate", o.rotate), ("skew", o.skew), ("sizeScale", o.scale)] {
        if let Some(n) = n {
            v[k] = n.into()
        }
    }
}

fn item(i: &LetterItem, u: &Utterance, base: usize) -> Value {
    let kind = match i.role {
        Role::Speech => "balloon",
        Role::Caption => "caption",
        Role::Note => "note",
        Role::Sound => "sfx",
    };
    let spans = utterance::spans(u);
    let text = if spans.is_empty() { json!(u.text.value.as_ref()) } else { Value::Array(spans) };
    let sources: Value = i.text.sources().iter().map(|n| Value::from(n + base)).collect();
    let mut v = json!({"id":&*i.id,"order":i.order,"kind":kind,"text":text,"sourceMap":sources,
        "sourceStart":base+i.source.start,"sourceEnd":base+i.source.end,"style":catalogue::style(&i.style)});
    options(&mut v, &i.options);
    v
}

pub(super) fn project(
    sheet: &Sheet,
    script: &Script,
    base: usize,
    area: &PanelArea,
    items: &[LetterItem],
    policy: &PanelPolicy,
) -> Value {
    let mut env = json!({"groupBase":policy.group_base,"joinSameSpeaker":catalogue::join(policy.join)});
    if policy.strict {
        env["strictPlacement"] = true.into()
    }
    let lines = &script.panels[sheet.panels[area.index].panel.unwrap()].items;
    assert_eq!(items.len(), lines.len());
    let request: Value = items.iter().zip(lines).map(|(i, u)| item(i, u, base)).collect();
    json!({"panel":input(area),"items":request,"env":env})
}
