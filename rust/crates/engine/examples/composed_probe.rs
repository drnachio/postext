//! Standalone comparison adapter. Every request is independent.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{
    Rect,
    composed::{Areas, Catalog, FrameBuffer, Issue, Module, Side},
};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn issue(i: &Issue) -> Value {
    let mut v = json!({"kind":i.kind,"path":i.path,"value":i.value,"used":i.used});
    if let Some(s) = &i.suggestion {
        v["suggestion"] = s.clone().into();
    }
    if let Some(s) = &i.resource_id {
        v["resourceId"] = s.clone().into();
    }
    v
}
fn areas(req: &Value) -> Areas {
    let ctx = &req["context"];
    let rect = |id: &str| {
        let v = &ctx["areas"][id];
        let n = |k: &str| v[k].as_f64().unwrap();
        Rect::new(n("x"), n("y"), n("width"), n("height"))
    };
    Areas {
        page: rect("page"),
        area: rect("area"),
        bleed: rect("bleed"),
        dpi: ctx["dpi"].as_f64().unwrap(),
        em: ctx["emPx"].as_f64().unwrap(),
    }
}
fn measure(mut req: Value) -> Value {
    use std::{hint::black_box, sync::Arc};
    let areas = areas(&req);
    let config = Arc::new(req["config"].take());
    let id = config["pageTemplates"][0]["id"].as_str().unwrap();
    let hot = Catalog::new(config.clone());
    let t = hot.resolve(id, Side::Recto).unwrap();
    t.frame_order();
    let mut buffer = FrameBuffer::default();
    let mut warm = timings::Recorder::default();
    let mut output = timings::Recorder::default();
    for index in 0..106 {
        let r = if index < 5 { &mut warm } else { &mut output };
        let fresh = r.time("resolve", || {
            let c = Catalog::new(config.clone());
            black_box(c.resolve(id, Side::Recto).unwrap());
            c
        });
        assert_eq!(t.settings(), fresh.resolve(id, Side::Recto).unwrap().settings());
        r.time("hit", || hot.resolve(black_box(id), Side::Recto).unwrap());
        r.time("geometry", || t.rectangles(areas));
        r.time("visit", || {
            t.visit_rectangles(
                areas,
                &mut buffer,
                |_, _| areas.area.height / 5.,
                |r| {
                    black_box(r);
                },
            )
        });
        r.time("validate", || Catalog::new(config.clone()).validate());
        r.time("revalidate", || hot.validate());
    }
    json!({"samples":output.samples,"requests":output.requests,"bytes":output.bytes})
}
fn project(mut req: Value) -> Value {
    let areas = areas(&req);
    let catalog = Catalog::new(req["config"].take().into());
    let mut values = Vec::new();
    let findings = catalog
        .validate_with(req["resources"].as_array().map_or(&[], Vec::as_slice), 96., 16.)
        .iter()
        .map(issue)
        .collect::<Vec<_>>();
    for query in req["queries"].as_array().unwrap() {
        let id = query["id"].as_str().unwrap();
        let options = &query["options"];
        let side = match (options["spread"].as_bool(), options["parity"].as_str()) {
            (Some(true), _) => Side::Base,
            (_, Some("recto")) => Side::Recto,
            (_, Some("verso")) => Side::Verso,
            _ => Side::Base,
        };
        let mut entry = json!({"id":id,"options":options,"value":null,"geometry":[],"order":[]});
        let uses = options["modules"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|u| Module { name: u["name"].as_str().unwrap(), template: u["template"].as_str().unwrap() })
            .collect::<Vec<_>>();
        if let Some(t) = catalog.expand(id, side, &uses).unwrap() {
            entry["value"] = t.settings().clone();
            entry["geometry"] = Value::Array(
                t.rectangles(areas)
                    .into_iter()
                    .map(|f| {
                        let r = f.rect;
                        json!([f.name,{"x":r.x,"y":r.y,"width":r.width,"height":r.height}])
                    })
                    .collect(),
            );
            entry["order"] = Value::Array(
                t.order()
                    .iter()
                    .map(|s| {
                        if let Some(g) = s.group {
                            let members = s.frames.iter().map(|&i| &t.frames()[i]).collect::<Vec<_>>();
                            json!({"kind":"group","group":t.groups()[g],"frames":members})
                        } else {
                            json!({"kind":"frame","frame":t.frames()[s.frames[0]]})
                        }
                    })
                    .collect(),
            );
        }
        values.push(entry);
    }
    json!({"values":values,"warnings":findings,"labels":catalog.label_styles()})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bench = std::env::args().any(|a| a == "--time");
    for line in io::stdin().lock().lines() {
        let req = serde_json::from_str(&line?)?;
        println!("{}", if bench { measure(req) } else { project(req) });
    }
    Ok(())
}
