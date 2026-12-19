//! Placement regression for atomic inline objects.
use postext_engine::{Chapter, Document, Engine, FontDescriptor};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead},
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
    let mut count = 0;
    let mut bad = 0;
    let mut total = 0;
    let mut chips = 0;
    let mut samples = json!({});
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let id = v["id"].as_str().ok_or("missing id")?;
        let source = v["markdown"].as_str().unwrap();
        let compose = || {
            let doc =
                Document::book("Book", "en-us", vec![Chapter::new("source.md", "", source)], v["config"].clone())?;
            engine.compose(&doc)
        };
        let view = compose()?;
        let mut lines = vec![];
        for page in view.pages() {
            for (_, l) in page.lines() {
                let objects: Vec<Value> = l
                    .line
                    .runs
                    .iter()
                    .filter_map(|r| r.chip.as_ref())
                    .map(|c| {
                        json!([
                            c.style.as_ref(),
                            c.text(),
                            px(c.advance()),
                            px(c.width),
                            px(c.ascent),
                            px(c.descent),
                            px(c.padding),
                            px(c.border),
                            px(c.radius),
                            c.field.as_deref()
                        ])
                    })
                    .collect();
                chips += objects.len();
                lines.push(json!([
                    l.text(),
                    px(l.bounds.x),
                    px(l.bounds.y),
                    px(l.bounds.width),
                    px(l.baseline()),
                    objects
                ]));
            }
        }
        total += lines.len();
        if v["lines"].as_array() != Some(&lines) {
            bad += 1;
            println!("{}", json!({"id":id,"expected":v["lines"],"native":lines}));
        }
        count += 1;
        if std::env::args().any(|a| a == "--bench") && matches!(id, "fields" | "wrap" | "wrap2") {
            let mut timings = vec![];
            for _ in 0..101 {
                let start = Instant::now();
                let result = compose()?;
                timings.push(start.elapsed().as_secs_f64() * 1000.);
                assert_eq!(result.page_count(), view.page_count());
            }
            samples[id] = timings.into();
        }
    }
    eprintln!(
        "{}",
        json!({"engine":"rust","documents":count,"differences":bad,"lines":total,"objects":chips,"times":samples})
    );
    if count == 0 || bad != 0 {
        std::process::exit(1)
    }
    Ok(())
}
