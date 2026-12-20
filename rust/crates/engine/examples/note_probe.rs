//! Physical footnote bands, original ranges, and line placement.
mod support;
use postext_engine::{Chapter, Document, Engine, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
#[path = "support/note_projection.rs"]
mod notes;
use notes::project;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let mut diffs = 0;
    let mut total = 0;
    let mut cases = 0;
    let bench = std::env::args().any(|a| a == "--bench");
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let source = v["markdown"].as_str().ok_or("missing Markdown")?;
        let open = || {
            Document::book(
                "Untitled",
                v["config"]["locale"].as_str().unwrap_or("en"),
                vec![Chapter::new("x.md", "", source)],
                v["config"].clone(),
            )
        };
        let doc = open()?;
        let native = engine.compose(&doc)?;
        let result = project(&native);
        cases += 1;
        if bench {
            use std::{hint::black_box, time::Instant};
            let time =
                |compose: &mut dyn FnMut() -> postext_engine::Result<Snapshot>| -> postext_engine::Result<Value> {
                    for _ in 0..5 {
                        assert!(compose()?.pages().eq(native.pages()))
                    }
                    let mut ms = Vec::with_capacity(101);
                    for _ in 0..101 {
                        let t = Instant::now();
                        let book = compose()?;
                        ms.push(t.elapsed().as_secs_f64() * 1000.);
                        black_box(book);
                    }
                    ms.sort_by(f64::total_cmp);
                    Ok(json!({"p50":ms[50],"p95":ms[95],"p99":ms[99]}))
                };
            let new_document = time(&mut || engine.compose(&open()?))?;
            let new_session = time(&mut || engine.compose(black_box(&doc)))?;
            let mut retained = engine.session(doc.clone())?;
            let retained_session = time(&mut || retained.compose())?;
            eprintln!(
                "{}",
                json!({"id":v["id"],"newDocument":new_document,"newSession":new_session,"retained":retained_session})
            );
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
