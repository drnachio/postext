//! Standalone document timing and VDT for migration/math-page.mjs.
#[path = "support/allocations.rs"]
mod allocations;
use postext_engine::{Chapter, Document, Engine, FontDescriptor};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    sync::Arc,
    time::Instant,
};
fn px(v: f64) -> i64 {
    (v * 100. + 0.5).floor() as i64
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let bytes: Arc<[u8]> = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf").as_slice().into();
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes.clone())?;
            }
        }
    }
    let mut out = io::BufWriter::new(io::stdout().lock());
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let source = v["markdown"].as_str().ok_or("missing Markdown")?;
        let alloc = allocations::totals();
        let start = Instant::now();
        let doc = Document::book("Book", "en-us", vec![Chapter::new("source.md", "", source)], v["config"].clone())?;
        let view = engine.compose(&doc)?;
        let ms = start.elapsed().as_secs_f64() * 1000.;
        let end = allocations::totals();
        let mut lines = vec![];
        for page in view.pages() {
            for (_, l) in page.lines() {
                let objects: Vec<_> = l
                    .line
                    .runs
                    .iter()
                    .filter_map(|r| {
                        let eq = &r.equation.as_ref()?.layout;
                        Some(json!([px(r.advance), px(eq.width), px(eq.height()), px(eq.ascent), px(eq.depth)]))
                    })
                    .collect();
                lines.push(json!([
                    l.text(),
                    px(l.bounds.x),
                    px(l.bounds.y),
                    px(l.bounds.width),
                    px(l.bounds.height),
                    px(l.baseline()),
                    objects
                ]));
            }
        }
        writeln!(
            out,
            "{}",
            json!({"tex":v["tex"],"display":v["display"],"lines":lines,
            "pageMs":ms,"requests":end.0-alloc.0,"bytes":end.1-alloc.1})
        )?;
    }
    Ok(())
}
