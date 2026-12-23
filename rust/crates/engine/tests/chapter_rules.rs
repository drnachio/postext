//! Reduced chapters whose places 1.x fixes. Each one isolates a rule that
//! the public books need: grid snapping at the end of a container, the
//! space given to a short column, the closing cut of a section and others.
//! `migration/openers/chapter-rules.mjs` writes the reference from 1.x.
#[path = "../examples/support/placed.rs"]
mod placed;
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic, name) in
            [(400, false, "400"), (400, true, "400i"), (600, false, "600"), (700, false, "700"), (700, true, "700i")]
        {
            let Ok(bytes) = std::fs::read(format!("{FONTS}{file}-{name}.ttf")) else { continue };
            engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
        }
    }
    engine
}

/// The first place where two results differ. Lengths may differ by the
/// rounding of the stored reference.
fn differs(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Number(x), Value::Number(y)) => {
            ((x.as_f64()? - y.as_f64()?).abs() > 1e-3).then(|| format!("{path}: {x} is now {y}"))
        }
        (Value::Array(x), Value::Array(y)) => x
            .iter()
            .zip(y)
            .enumerate()
            .find_map(|(i, (x, y))| differs(&format!("{path}/{i}"), x, y))
            .or_else(|| (x.len() != y.len()).then(|| format!("{path}: {a} is now {b}"))),
        (Value::Object(x), Value::Object(_)) => x.iter().find_map(|(k, x)| differs(&format!("{path}/{k}"), x, &b[k])),
        _ => (a != b).then(|| format!("{path}: {a} is now {b}")),
    }
}

#[test]
fn reduced_chapters_keep_the_places_of_the_original_engine() {
    let engine = engine();
    let data: Value = serde_json::from_str(include_str!("../../../migration/openers/chapter-rules.json")).unwrap();
    let mut failed = vec![];
    let cases = data["cases"].as_array().unwrap();
    for case in cases {
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"rules.md","title":"Rules"}],"config":case["config"],"resources":resources});
        let chapter = Chapter::new("rules.md", "Rules", case["markdown"].as_str().unwrap());
        let placed = OpenOptions::default()
            .from_parts(manifest, vec![chapter], Default::default())
            .and_then(|doc| engine.compose(&doc))
            .map(|book| placed::chapters(&book));
        // Some cases set Chinese in Latin faces. Only this engine says so.
        // 1.x lists loose lines with its content findings, which the
        // replay of the proof findings compares.
        let placed = placed.map(|mut v| {
            v["warnings"].as_array_mut().unwrap().retain(|code| code != "missing-glyphs" && code != "raggedLine");
            v
        });
        match placed {
            Ok(placed) => failed.extend(differs("", &case["placed"], &placed).map(|d| format!("{} {d}", case["key"]))),
            Err(e) => failed.push(format!("{} {e}", case["key"])),
        }
    }
    assert!(failed.is_empty(), "{} of {}:\n{}", failed.len(), cases.len(), failed.join("\n"));
}
