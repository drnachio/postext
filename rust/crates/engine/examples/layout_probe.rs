//! Compare the complete native layout to the public engine's case stream.
#[path = "support/composition.rs"]
mod composition;
mod support;
use postext_engine::{Chapter, Document, Engine, Snapshot, vdt::LineRole};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use support::px;
fn project(doc: &Snapshot) -> Value {
    let mut pages = vec![];
    let mut content = vec![];
    let mut lines = vec![];
    let mut spacing = vec![];
    for page in doc.pages() {
        pages.push(json!([px(page.bounds.width), px(page.bounds.height), page.label.as_ref()]));
        for f in page.fragments.iter() {
            let b = f.bounds;
            content.push(json!([
                page.index,
                f.column,
                doc.interchange_kind(f),
                doc.interchange_index(f),
                px(b.x),
                px(b.y),
                px(b.width),
                px(b.height)
            ]));
            for placed in f.lines.iter() {
                if placed.role == LineRole::Marker {
                    continue;
                }
                let range = doc.line_source(f, placed).map(|r| r.utf16()).unwrap_or_default();
                let l = &placed.line;
                let b = placed.bounds;
                lines.push(json!([
                    page.index,
                    f.column,
                    l.text.as_ref(),
                    range.start,
                    range.end,
                    px(b.x),
                    px(b.y),
                    px(b.width),
                    px(b.height),
                    px(placed.baseline()),
                    l.hyphenated
                ]));
                spacing.push(json!([l.space_ratio.map(|v| (v * 1e6 + 0.5).floor() as i64), px(l.tracking)]));
            }
        }
    }
    json!({"pages":pages,"lines":lines,"content":content,"spacing":spacing})
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut engine = Engine::with_fonts(support::fonts()?);
    if std::env::args().skip(1).any(|s| s == "--listings") {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../apps/web/public/fonts");
        for (suffix, weight) in [("Regular", 400), ("Bold", 700)] {
            let bytes = std::fs::read(path.join(format!("JetBrainsMono-{suffix}.ttf")))?;
            for italic in [false, true] {
                engine.register_font(
                    postext_engine::FontDescriptor::new("Source Code Pro").style(weight, italic),
                    bytes.clone(),
                )?;
            }
        }
    }
    let (mut docs, mut pages, mut lines, mut differences) = (0, 0, 0, 0);
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let source = v["markdown"].as_str().unwrap();
        let doc = Document::book(
            "Untitled",
            v["config"]["locale"].as_str().unwrap_or("en"),
            vec![Chapter::new("x.md", "", source)],
            v["config"].clone(),
        )?;
        let native = engine.compose(&doc)?;
        let result = project(&native);
        docs += 1;
        pages += native.page_count();
        lines += result["lines"].as_array().unwrap().len();
        let reference = &v["reference"];
        let mut bad = false;
        for key in ["pages", "lines", "content", "spacing"] {
            let expected = reference[key].as_array().unwrap();
            let actual = result[key].as_array().unwrap();
            for index in 0..expected.len().max(actual.len()) {
                if expected.get(index) != actual.get(index) {
                    bad = true;
                    println!(
                        "{}",
                        json!({"id":v["id"],"field":key,"index":index,"expected":expected.get(index),"native":actual.get(index)})
                    )
                }
            }
        }
        if bad {
            differences += 1
        } else {
            composition::measure(&engine, &doc, &v["id"])?;
        }
    }
    eprintln!("{docs} documents, {pages} pages, {lines} lines, {differences} differing documents");
    if differences != 0 || docs == 0 {
        std::process::exit(1)
    }
    Ok(())
}
