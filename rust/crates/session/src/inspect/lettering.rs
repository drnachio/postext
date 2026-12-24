//! Positioned glyphs and operations shared by a committed line and a
//! speculative paragraph. A prediction has no physical placement or owner.
use super::{color, line, objects, point, rect};
use postext_engine::{Chip, Fragment, Line, Point, Rect, Snapshot, Transform, vdt::LineRole};
use serde_json::{Value, json};

pub(super) fn detail(
    value: &mut Value,
    view: &Snapshot,
    owner: Option<(&Fragment, LineRole)>,
    proposed: Option<&postext_engine::markup::Text>,
    l: &Line,
    origin: Point,
    scale: f64,
) {
    lettering(value, l, scale);
    if l.writing.vertical() {
        value["alphabeticBaseline"] = json!(origin.x + l.alphabetic_baseline() * scale);
    }
    let map = Transform::scale(scale, scale).then(Transform::translation(origin));
    let mut rules = l.overlines().peekable();
    if rules.peek().is_some() {
        value["overlines"] = Value::Array(
            rules
                .map(|r| {
                    json!({
                        "bounds":rect(map.bounds(r.bounds(l))),"color":color(r.color)
                    })
                })
                .collect(),
        );
    }
    if !l.code_boxes().is_empty() {
        value["codeBoxes"] = Value::Array(
            l.code_boxes()
                .iter()
                .map(|b| {
                    json!({
                        "bytes":[b.text.start,b.text.end],"runs":[b.runs.start,b.runs.end],
                        "start":b.start*scale,"naturalStart":b.natural_start*scale,
                        "frame":frame(view,&b.frame,b.transform.then(map))
                    })
                })
                .collect(),
        );
    }
    let text = proposed.or_else(|| {
        let (f, role) = owner?;
        if l.runs.iter().any(|r| r.hyperlink_span().is_some()) { view.line_text(f, role) } else { None }
    });
    let mut boxes = false;
    for (i, run) in l.runs.iter().enumerate() {
        if let Some(href) = text.and_then(|t| run.hyperlink(t)) {
            value["runs"][i]["href"] = json!(href);
        }
        if let Some(index) = l.reading_index(run) {
            value["runs"][i]["readingIndex"] = json!(index);
        }
        if run.is_leader() {
            value["runs"][i]["leader"] = Value::Bool(true);
        }
        if let Some(eq) = &run.equation {
            boxes = true;
            value["runs"][i]["equation"] = objects::equation(view, owner, l, map, run, eq);
        }
        if let Some(chip) = &run.chip {
            let mut item = frame(view, chip, chip.placement(run.start, l.baseline, l.writing.vertical()).then(map));
            item["accessibleName"] = Value::String(chip.accessible_name().into_owned());
            value["runs"][i]["chip"] = item;
            boxes = true;
        }
    }
    if boxes {
        value["accessibleText"] = Value::String(l.accessible_text().into_owned());
    }
}

fn frame(view: &Snapshot, chip: &Chip, map: Transform) -> Value {
    json!({
        "kind":match chip.kind {
            postext_engine::InlineBoxKind::Label=>"label",
            postext_engine::InlineBoxKind::Swatch=>"swatch",
            postext_engine::InlineBoxKind::Symbol=>"symbol",
            _=>"other"
        },
        "style":chip.style.as_ref(),"field":chip.field.as_deref(),"attributes":chip.attrs,
        "bounds":rect(map.bounds(chip.bounds())),"transform":map.0,
        "size":chip.size,"width":chip.width,"ascent":chip.ascent,"descent":chip.descent,
        "marginLeft":chip.left,"marginRight":chip.right,"paddingX":chip.padding,"borderWidth":chip.border,"borderRadius":chip.radius,
        "background":color(chip.background),"borderColor":color(chip.stroke),
        "label":chip.label.as_ref().map(|l|line(view,None,l,true))
    })
}

pub(super) fn lettering(value: &mut Value, l: &Line, scale: f64) {
    value["runs"] = Value::Array(
        l.runs
            .iter()
            .map(|run| {
                let ink = run.ink.map(|r| rect(Rect::new(r.x * scale, r.y * scale, r.width * scale, r.height * scale)));
                let mut encoded = json!({
                    "glyphs":[run.glyphs.start,run.glyphs.end],"bytes":[run.text.start,run.text.end],
                    "font":run.font.index(),"size":run.size*scale,"weight":run.weight,"italic":run.italic,
                    "color":color(run.color),"level":run.level,"scale":point(run.scale),"rotation":run.rotation,
                    "advance":run.advance*scale,"start":run.start*scale,
                    "underline":run.underline,"strike":run.strike,"ink":ink
                });
                if run.small_caps {
                    encoded["smallCaps"] = Value::Bool(true);
                }
                if run.combined {
                    encoded["combined"] = Value::Bool(true);
                }
                encoded
            })
            .collect(),
    );
    value["glyphs"] = Value::Array(
        l.glyphs
            .iter()
            .map(|g| {
                json!([
                    g.id,
                    g.cluster,
                    g.cluster_end,
                    g.source_start,
                    g.source_end,
                    g.origin.x * scale,
                    g.origin.y * scale,
                    g.advance * scale,
                    g.pen * scale
                ])
            })
            .collect(),
    );
}
