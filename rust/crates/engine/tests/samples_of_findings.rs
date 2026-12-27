//! What 1.x reports from the text of some short chapters. See
//! `migration/findings/samples.ts`.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, OpenOptions};
use serde_json::{Value, json};
use std::collections::BTreeSet;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const SAMPLES: &str = include_str!("../../../migration/findings/samples.json");

/// A finding without its place on the pages, which the text does not know,
/// and without the words of the reader of YAML or JSON.
fn plain(finding: &Value) -> Value {
    let mut out = finding.clone();
    let fields = out.as_object_mut().unwrap();
    fields.remove("pageIndex");
    let message = fields.get_mut("message").filter(|m| m.as_str().is_some_and(|s| s.starts_with("unreadable")));
    if let Some(message) = message {
        *message = message.as_str().unwrap().split(':').next().unwrap().into();
    }
    if out["problem"] == "unreadable" || out["kind"] == "invalidFrontmatter" {
        out["message"] = "".into();
    }
    if out["total"].is_number() {
        out["total"] = out["total"].as_f64().into();
    }
    out
}

#[test]
fn short_chapters_report_the_same_as_in_1_x() {
    let stored: Value = serde_json::from_str(SAMPLES).unwrap();
    let kinds: Vec<&str> = stored["kinds"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let mut wrong = vec![];
    for sample in stored["samples"].as_array().unwrap() {
        let text = sample["text"].as_str().unwrap();
        let chapter = Chapter::new("0.md", "Chapter", text);
        let manifest = json!({"id":"test","name":"Test","version":2,"locale":"en","configVersion":CONFIG_VERSION,
            "chapters":[{"title":"Chapter","file":"0.md"}],"config":sample["config"],
            "resources":sample.get("resources").cloned().unwrap_or(json!([]))});
        let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
        let book = match engine.compose(&doc) {
            Ok(book) => book,
            Err(error) => {
                wrong.push(format!("{text:?}\n  {error}"));
                continue;
            }
        };
        let sorted = |list: Vec<Value>| {
            let mut list: Vec<_> = list.iter().map(plain).collect();
            let fields =
                |f: &Value| f.as_object().unwrap().iter().map(|(k, v)| format!("{k} {v}")).collect::<BTreeSet<_>>();
            list.sort_by_cached_key(|f| (f["sourceStart"].as_u64(), fields(f)));
            // The report of 1.x says once what is said twice of one place.
            list.dedup();
            list
        };
        // 1.x tells of the tables it makes while it sets them.
        let made = |f: &Value| matches!(f["construct"].as_str(), Some("table" | "image"));
        let own = book.findings().into_iter().map(|f| f.details);
        let own = own.filter(|f| f["kind"].as_str().is_some_and(|k| kinds.contains(&k)) && !made(f));
        let (own, expected) = (sorted(own.collect()), sorted(sample["findings"].as_array().unwrap().clone()));
        if own != expected {
            let show = |list: &[Value]| list.iter().map(|f| format!("\n    {f}")).collect::<String>();
            wrong.push(format!("{text:?}\n  native:{}\n  1.x:{}", show(&own), show(&expected)));
        }
    }
    assert!(wrong.is_empty(), "{} samples:\n{}", wrong.len(), wrong.join("\n\n"));
}
