//! Differential controls for text embedded in design slots (#849, #2571).
#[path = "support/design_warning.rs"]
mod design_warning;
#[path = "support/timings.rs"]
mod timings;
use postext_engine::config::{ContentRule, content_in_config};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn main() -> io::Result<()> {
    for line in io::stdin().lock().lines() {
        let row: Value = serde_json::from_str(&line?)?;
        let settings = &row["config"];
        let metadata = &row["metadata"];
        let issues = content_in_config(settings, metadata);
        let mut result = json!({
            "key": row["key"],
            "findings": issues.iter().map(design_warning::fields).collect::<Vec<_>>(),
            "messages": issues.iter().map(ToString::to_string).collect::<Vec<_>>(),
        });
        if let Some(texts) = row["texts"].as_array() {
            let classify = || {
                let rule = ContentRule::new(settings, metadata);
                texts.iter().map(|text| rule.evaluate(text.as_str().unwrap())).collect::<Vec<_>>()
            };
            let verdicts = classify();
            result["verdicts"] = Value::Array(
                verdicts
                    .iter()
                    .map(|v| {
                        json!({
                            "literal":v.literal, "rest":v.rest, "chars":v.chars, "content":v.content,
                        })
                    })
                    .collect(),
            );
            if row["ms"].as_array().is_some_and(|samples| !samples.is_empty()) && !cfg!(debug_assertions) {
                for _ in 0..10 {
                    assert_eq!(classify(), verdicts);
                }
                let mut times = timings::Recorder::default();
                for _ in 0..301 {
                    assert_eq!(times.time("batch", classify), verdicts);
                }
                result["ms"] = json!(times.samples["batch"]);
                result["requests"] = json!(times.requests["batch"]);
                result["bytes"] = json!(times.bytes["batch"]);
            }
        }
        println!("{result}");
    }
    Ok(())
}
