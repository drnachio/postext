//! Inspect real figure slots before timing a fresh solve and a retained
//! edit. --inputs prints the exact host requests without building a book.
#[path = "support/across.rs"]
mod across;
#[path = "support/literal.rs"]
mod literal;
#[path = "support/plates.rs"]
mod plates;
#[path = "support/resource_refs.rs"]
mod resource_refs;
#[path = "support/review.rs"]
mod review;
#[path = "support/stills.rs"]
mod stills;
#[path = "support/timings.rs"]
mod timings;
#[path = "support/transitions.rs"]
mod transitions;
#[path = "support/video.rs"]
mod video;
use postext_engine::{Chapter, Edit, Engine, OpenOptions, Result, Snapshot, vdt::Role};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

fn cases() -> Vec<Value> {
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let text = |name: &str| source["text"][name].as_str().unwrap();
    let unit = [text("port"), text("old"), text("dawn")].join("\n\n");
    let mut cases = Vec::new();
    for columns in [1, 2] {
        for position in ["top", "bottom", "auto"] {
            for (height, count, extra) in [
                (176, 7, "steady"),
                (176, 8, "edge"),
                (176, 9, "after"),
                (160, 8, "shorter"),
                (192, 8, "taller"),
                (176, 8, "pair"),
                (176, 8, "note"),
                (176, 8, "ref"),
                (176, 8, "opening"),
                (176, 8, "break"),
                (176, 8, "title"),
            ] {
                let key = format!("{columns}-{position}-{extra}");
                let mut config = source["config"].clone();
                config["page"]["height"]["value"] = json!(height);
                if columns == 2 {
                    config["page"]["width"]["value"] = json!(332);
                    config["layout"]["layoutType"] = json!("double");
                }
                let resource = |id: &str| {
                    json!({"id":id,"kind":"svg","typeId":"figure",
                    "svg":{"fileId":"ship.svg","width":100,"height":14},"placement":{"position":position}})
                };
                let mut resources = vec![resource("ship")];
                let mut raw = std::iter::repeat_n(unit.as_str(), count).collect::<Vec<_>>().join("\n\n");
                let ship = "::resource{id=\"ship\"}";
                match extra {
                    "note" => raw.push_str("[^n]"),
                    "title" => raw.push_str("\n\n## El barco"),
                    "break" => raw.push_str("\n\n:::pagebreak"),
                    _ => (),
                }
                if extra == "opening" {
                    raw.insert_str(0, &format!("{ship}\n\n"))
                } else {
                    raw.push_str(&format!("\n\n{ship}"))
                }
                if extra == "pair" {
                    raw.push_str("\n\n::resource{id=\"pier\"}");
                    resources.push(resource("pier"));
                }
                raw.push_str(&format!("\n\n{}", text("dawn")));
                match extra {
                    "note" => raw.push_str("\n\n[^n]: En la costa."),
                    "ref" => raw.push_str("\n\nVéase :ref{id=ship style=pageNumber}."),
                    _ => (),
                }
                let start = raw.match_indices(text("old")).nth(2).unwrap().0;
                let mut changed = raw.clone();
                changed.replace_range(start..start + text("old").len(), text("new"));
                cases.push(json!({"key":key,"config":config,"resources":resources,"markdown":raw,"changed":changed,
                                "from":text("old"),"to":text("new"),"start":start}));
            }
        }
    }
    cases
}

fn control(v: &Snapshot) -> Value {
    let units = |n: f64| (n * 1e5).round() as i64;
    let mut figures = Vec::new();
    let mut lines = Vec::new();
    let mut overlaps = Vec::new();
    for p in v.pages() {
        for f in p.fragments.iter() {
            if f.role == Role::Figure {
                let r = f.bounds;
                let captions = f.lines.iter().map(|l| l.text()).collect::<Vec<_>>();
                figures.push(json!([
                    p.index,
                    f.column,
                    f.anchor.as_deref(),
                    f.floating,
                    units(r.x),
                    units(r.y),
                    units(r.width),
                    units(r.height),
                    captions
                ]));
                for other in p.fragments.iter().filter(|o| o.block != f.block) {
                    if r.intersects(other.bounds) {
                        overlaps.push(json!([p.index, f.block.index, other.block.index]));
                    }
                }
            } else if f.role == Role::Paragraph {
                for l in f.lines.iter() {
                    let r = l.exchange_bounds(v.styles().page.page_to_flow(p.trim));
                    let range = v.exchange_line_source(f, l).unwrap().utf16();
                    lines.push(json!([
                        p.index,
                        f.column,
                        v.exchange_line_text(f, l),
                        range.start,
                        range.end,
                        units(r.x),
                        units(r.y),
                        units(r.width),
                        units(r.height),
                        units(r.y + l.exchange_baseline(v.fonts()))
                    ]));
                }
            }
        }
    }
    json!({"pages":v.page_count(),"lines":lines,"figures":figures,"overlaps":overlaps,
        "diagnostics":v.diagnostics().iter().map(|d|d.code).collect::<Vec<_>>(),
        "passes":v.statistics().passes,"converged":v.statistics().converged})
}

fn probe(engine: &Engine, case: &Value, count: usize, review: bool) -> Result<Value> {
    let manifest = json!({"name":"Puerto","version":1,"id":"puerto","configVersion":29,
        "locale":"es","markdown":"one.md","config":case["config"],"resources":case["resources"]});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='14'/>";
    let docs = ["markdown", "changed"].map(|field| {
        let raw = case[field].as_str().unwrap();
        let files = BTreeMap::from([("ship.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
        OpenOptions::default().from_parts(manifest.clone(), vec![Chapter::new("one.md", "", raw)], files).unwrap()
    });
    let originals = [engine.compose(&docs[0])?, engine.compose(&docs[1])?];
    let mut session = engine.session(docs[0].clone())?;
    let mut current = session.compose()?;
    let start = case["start"].as_u64().unwrap() as usize;
    let a = case["from"].as_str().unwrap();
    let b = case["to"].as_str().unwrap();
    let mut rec = timings::Recorder::default();
    for i in 0..count + 5 {
        let fresh = rec.time("compose", || engine.compose(&docs[0]))?;
        assert!(fresh.pages().eq(originals[0].pages()));
        assert_eq!(fresh.diagnostics(), originals[0].diagnostics());
        let (from, to) = if i % 2 == 0 { (a, b) } else { (b, a) };
        let edit = Edit::new(&current, 0, start..start + from.len(), to);
        let update = rec.time("edit", || session.edit(edit))?;
        let expected = &originals[1 - i % 2];
        current = update.snapshot;
        assert!(current.pages().eq(expected.pages()), "{}", case["key"]);
        assert_eq!(current.diagnostics(), expected.diagnostics());
        if review {
            let notices = rec.time("review", || current.media_notices());
            assert_eq!(notices, expected.media_notices());
            assert_eq!(review::project(&current), review::project(expected));
        }
        if case["literal"] == true {
            let notices = rec.time("review", || current.markup_notices());
            assert_eq!(notices, expected.markup_notices());
            assert_eq!(literal::project(&current), literal::project(expected));
        }
        if i == 4 {
            rec = timings::Recorder::default()
        }
    }
    let controls = originals
        .iter()
        .map(|view| {
            let mut data = control(view);
            if review {
                data["review"] = review::project(view);
            }
            if case["literal"] == true {
                data["review"] = literal::project(view);
            }
            if case["transitions"] == true {
                data["headings"] = transitions::headings(view);
            }
            if case["plates"] == true {
                data["art"] = plates::project(view);
            }
            if let Some(key) = case["refKey"].as_str() {
                data["target"] = resource_refs::target(view, key);
            }
            data
        })
        .collect::<Vec<_>>();
    Ok(json!({"key":case["key"],"controls":controls,
        "ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes}))
}

fn main() -> Result<()> {
    let inputs = std::env::args().any(|a| a == "--inputs");
    let count = if std::env::args().any(|a| a == "--smoke") { 3 } else { 101 };
    let mut engine = Engine::new();
    let bytes = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
    for name in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(name, &bytes[..])?;
    }
    let transitions = std::env::args().any(|a| a == "--transitions");
    let stills = std::env::args().any(|a| a == "--stills");
    let review = stills || transitions || std::env::args().any(|a| a == "--review");
    let inputs_to_measure = if std::env::args().any(|a| a == "--literal") {
        literal::cases()
    } else if stills {
        stills::cases()
    } else if transitions {
        transitions::cases()
    } else if std::env::args().any(|a| a == "--media") {
        video::cases()
    } else if review {
        review::cases()
    } else if std::env::args().any(|a| a == "--across") {
        across::cases()
    } else if std::env::args().any(|a| a == "--plates") {
        plates::cases()
    } else if std::env::args().any(|a| a == "--references") {
        resource_refs::cases()
    } else {
        cases()
    };
    for case in inputs_to_measure {
        if inputs { println!("{case}") } else { println!("{}", probe(&engine, &case, count, review)?) }
    }
    Ok(())
}
