//! Measure a single fresh composition without retaining a reference
//! snapshot or allocating a serialized view of the document.
#[path = "support/live.rs"]
mod live;
#[allow(dead_code)]
mod support;
use postext_engine::{CONFIG_VERSION, Chapter, Engine, OpenOptions};
use serde_json::{Value, json};
use std::io;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let engine = Engine::with_fonts(support::fonts()?);
    let req: Value = serde_json::from_reader(io::stdin().lock())?;
    let manifest = json!({"id":"composed","name":"Composed","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":req["config"],"resources":req["resources"]});
    let text = req["markdown"].as_str().ok_or("missing Markdown")?;
    let input = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("sample.md", "Sample", text)],
        Default::default(),
    )?;
    drop(req);
    let base = live::reset();
    let doc = std::hint::black_box(engine.compose(&input)?);
    let peak = live::peak();
    let retained = live::current();
    let count = doc.page_count();
    let mut lines = 0;
    for (i, p) in doc.pages().enumerate() {
        assert_eq!(p.index, i);
        let frame = p.composed.as_ref().and_then(|c| c.frame("body")).ok_or("missing body frame")?;
        assert_eq!(frame.continued_from.is_some(), i > 0);
        assert_eq!(frame.continues_to.is_some(), i + 1 < count);
        assert_eq!(frame.overflow, 0.);
        let mut page_lines = 0;
        for (_, l) in p.lines() {
            assert_eq!(l.line.text.as_ref(), format!("Line {lines}"));
            lines += 1;
            page_lines += 1;
        }
        assert_eq!(page_lines, 6);
    }
    drop(doc);
    let released = live::current();
    std::hint::black_box((&engine, &input));
    println!(
        "{}",
        json!({"pages":count,"lines":lines,"base":base,
        "peak":peak-base,"held":retained-base,"afterDrop":i128::from(released)-i128::from(base)})
    );
    Ok(())
}
