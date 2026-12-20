//! Run the actual edition loader and inspect its resolved callout declarations.
//! The caller owns the JSON transport and supplies one record per line.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::{CONFIG_VERSION, Chapter, Document, OpenOptions, Result, Styles};
use serde_json::{Value, json};
use std::io::{self, BufRead};

fn open(req: &Value) -> Result<Document> {
    let manifest = json!({"id":"boxes","name":"Boxes","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Sample"}],"config":req["config"],"resources":req["resources"]});
    let source = req["markdown"].as_str().expect("expected Markdown");
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("sample.md", "Sample", source)], Default::default())
}

fn issues(styles: &Styles) -> Vec<Value> {
    styles
        .callout_issues()
        .iter()
        .map(|issue| {
            let index = issue.path.strip_prefix("/calloutStyles/").unwrap().strip_suffix("/extends").unwrap();
            let mut value = json!({"kind":issue.kind,"path":format!("calloutStyles[{index}].extends"),
            "value":issue.value,"used":issue.used});
            if let Some(suggestion) = &issue.suggestion {
                value["suggestion"] = suggestion.clone().into();
            }
            value
        })
        .collect()
}

fn run(req: &Value, measure: bool) -> Result<Value> {
    let key = req["key"].as_str().expect("missing key");
    let doc = open(req)?;
    let styles = doc.resolved_styles()?;
    assert_eq!(doc.config()["calloutStyles"], req["config"]["calloutStyles"]);
    let mut time = timings::Recorder::default();
    if measure && matches!(key, "frame-chain" | "nested-list" | "frame-long") {
        for i in 0..106 {
            if i == 5 {
                time = timings::Recorder::default();
            }
            let next = time.time("open", || open(req))?;
            let first = time.time("resolve", || next.resolved_styles())?;
            let again = time.time("retained", || next.resolved_styles())?;
            assert!(std::sync::Arc::ptr_eq(&first, &again));
            assert_eq!(styles.settings["calloutStyles"], first.settings["calloutStyles"]);
        }
    }
    Ok(json!({"key":key,"styles":styles.settings["calloutStyles"],"issues":issues(&styles),
        "times":time.samples,"allocations":time.requests,"bytes":time.bytes}))
}
fn main() -> Result<()> {
    let measure = std::env::args().any(|a| a == "--measure");
    for line in io::stdin().lock().lines() {
        let req = serde_json::from_str(&line.expect("input")).expect("one object per row");
        println!("{}", run(&req, measure)?);
    }
    Ok(())
}
