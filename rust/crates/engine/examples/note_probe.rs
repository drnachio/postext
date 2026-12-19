//! Physical footnote bands, original ranges, and line placement.
mod support;
use postext_engine::{Chapter, Document, Engine, Snapshot, vdt::Role};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use support::px;
fn project(doc: &Snapshot) -> Value {
    let mut areas = Vec::<Value>::new();
    let mut columns = vec![];
    let mut blocks = vec![];
    let mut lines = vec![];
    for page in doc.pages() {
        let p = page.index;
        for area in page.note_areas.iter() {
            let b = area.bounds;
            let ids = page.fragments[area.fragments.clone()]
                .iter()
                .map(|f| &**f.anchor.as_ref().unwrap())
                .collect::<Vec<_>>();
            let rule = area.rule.map(|(r, c)| {
                json!([
                    px(r.x),
                    px(r.center().y),
                    px(r.width),
                    px(r.height),
                    format!("#{:02x}{:02x}{:02x}", c.r, c.g, c.b)
                ])
            });
            areas.push(json!([p, area.column, ids, px(b.x), px(b.y), px(b.width), px(b.height), rule]));
        }
        for c in page.columns.iter() {
            let b = c.flow_bounds;
            columns.push(json!([p, c.index, px(b.x), px(b.y), px(b.width), px(b.height), px(c.used)]));
        }
        for f in page.fragments.iter() {
            let b = f.bounds;
            let name = if let Role::Note(id) = &f.role { id.as_ref() } else { "" };
            blocks.push(json!([p, f.column, name, px(b.x), px(b.y), px(b.width), px(b.height)]));
            for l in f.lines.iter() {
                let b = l.bounds;
                let r = doc.line_source(f, l).map(|s| s.utf16()).unwrap_or_default();
                lines.push(json!([
                    p,
                    f.column,
                    name,
                    l.text(),
                    r.start,
                    r.end,
                    px(b.x),
                    px(b.y),
                    px(b.width),
                    px(b.height),
                    px(l.baseline()),
                    l.line.hyphenated
                ]));
            }
        }
    }
    let key = |v: &Value, x: usize| (v[0].as_u64(), v[1].as_u64(), v[x + 1].as_i64(), v[x].as_i64());
    blocks.sort_by_key(|v| key(v, 3));
    lines.sort_by_key(|v| key(v, 6));
    json!({"lines":lines,"blocks":blocks,"columns":columns,"areas":areas})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let mut diffs = 0;
    let mut total = 0;
    let mut cases = 0;
    let bench = std::env::args().any(|a| a == "--bench");
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let source = v["markdown"].as_str().ok_or("missing Markdown")?;
        let doc = Document::book(
            "Untitled",
            v["config"]["locale"].as_str().unwrap_or("en"),
            vec![Chapter::new("x.md", "", source)],
            v["config"].clone(),
        )?;
        let native = engine.compose(&doc)?;
        let result = project(&native);
        cases += 1;
        if bench {
            use std::{hint::black_box, time::Instant};
            for _ in 0..5 {
                black_box(engine.compose(black_box(&doc))?);
            }
            let mut us = Vec::with_capacity(101);
            for _ in 0..101 {
                let t = Instant::now();
                let book = engine.compose(black_box(&doc))?;
                us.push(t.elapsed().as_secs_f64() * 1000.);
                black_box(book);
            }
            us.sort_by(f64::total_cmp);
            eprintln!("{}", json!({"id":v["id"],"p50":us[50],"p95":us[95],"p99":us[99]}));
        }
        for key in ["blocks", "columns", "lines", "areas"] {
            let expected = v["reference"][key].as_array().unwrap();
            let actual = result[key].as_array().unwrap();
            for index in 0..expected.len().max(actual.len()) {
                total += 1;
                if expected.get(index) != actual.get(index) {
                    println!(
                        "{}",
                        json!({"id":v["id"],"field":key,"index":index,"expected":expected.get(index),"native":actual.get(index)})
                    );
                    diffs += 1;
                }
            }
        }
    }
    eprintln!("{cases} documents, {total} records, {diffs} differences");
    if diffs > 0 {
        std::process::exit(1)
    }
    Ok(())
}
