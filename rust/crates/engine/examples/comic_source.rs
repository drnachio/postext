//! Measure the chapter parser on the same inputs as the comic authoring API.
//! Keep parsing, the projection and NDJSON transport separate.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{BlockKind, Document, ParsedChapter};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use timings::Recorder;

fn blocks(parsed: &ParsedChapter) -> Value {
    let labels: Vec<_> = parsed
        .blocks()
        .map(|block| match &block.kind {
            BlockKind::Begin(n) | BlockKind::End(n) | BlockKind::Directive(n) => format!("{}/{}", block.kind.name(), n),
            _ => block.kind.name().to_owned(),
        })
        .collect();
    json!({"blocks":labels,"diagnostics":parsed.diagnostics.iter().map(|d|d.code).collect::<Vec<_>>()})
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let count = if std::env::args().any(|a| a == "--smoke") { 1 } else { 101 };
    for row in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&row?)?;
        let doc = Document::markdown(v["text"].as_str().ok_or("missing Markdown")?);
        let mut parsed = doc.parse(0)?;
        for _ in 1..5 {
            parsed = doc.parse(0)?;
        }
        let expected = blocks(&parsed);
        let mut rec = Recorder::default();
        for _ in 0..count {
            let other = rec.time("chapter", || doc.parse(0))?;
            assert_eq!(other.len(), parsed.len());
            assert_eq!(other.diagnostics, parsed.diagnostics);
            parsed = other;
        }
        assert_eq!(blocks(&parsed), expected);
        println!(
            "{}",
            json!({"key":v["key"],"parsed":expected,
            "ms":rec.samples,"requests":rec.requests,"bytes":rec.bytes})
        );
    }
    Ok(())
}
