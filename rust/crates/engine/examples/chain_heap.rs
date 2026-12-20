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
    let mut engine = Engine::with_fonts(support::fonts()?);
    engine.set_continuation_policy(postext_engine::ContinuationPolicy::UntilPageLimit);
    let req: Value = serde_json::from_reader(io::stdin().lock())?;
    let manifest = json!({"id":"composed","name":"Composed","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":req["config"],"resources":req["resources"]});
    let text = req["markdown"].as_str().ok_or("missing Markdown")?;
    let input = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("sample.md", "Sample", text)],
        Default::default(),
    )?;
    let stack = req["config"]["pageTemplates"][0]["groups"][0]["kind"] == "stack";
    drop(req);
    let base = live::reset();
    let doc = std::hint::black_box(engine.compose(&input)?);
    let peak = live::peak();
    let retained = live::current();
    let count = doc.page_count();
    let mut lines = 0;
    for (i, p) in doc.pages().enumerate() {
        assert_eq!(p.index, i);
        let info = p.composed.as_ref().ok_or("missing sheet")?;
        let frame = info.frame(if stack { "a" } else { "body" }).ok_or("missing body frame")?;
        let last = i + 1 == count;
        if stack {
            let blank = info.frames.get(1).ok_or("missing answer frame")?;
            assert!(blank.fragments.is_empty());
            assert_eq!(blank.rect.height, if last { 126. } else { 0. });
            assert_eq!(blank.overflow, 0.);
        }
        assert_eq!(frame.continued_from.is_some(), i > 0);
        assert_eq!(frame.continues_to.is_some(), i + 1 < count);
        assert_eq!(frame.overflow, 0.);
        let mut page_lines = 0;
        for (_, l) in p.lines() {
            assert_eq!(l.line.text.as_ref(), format!("Line {lines}"));
            lines += 1;
            page_lines += 1;
        }
        assert_eq!(page_lines, if stack && last { 3 } else { 6 });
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
