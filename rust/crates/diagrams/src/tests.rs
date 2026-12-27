//! What the parsers read and what the painters draw, against the reference.
//! `migration/diagrams/cases.mjs` writes the cases. `DIAGRAM_CASES` names a
//! folder of larger sets, `DIAGRAM_ONLY` keeps the cases whose name holds it.
use super::*;
use serde_json::json;

fn cases(name: &str) -> Vec<Value> {
    let folder = std::env::var("DIAGRAM_CASES").unwrap_or(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/cases").into());
    let Ok(text) = std::fs::read_to_string(format!("{folder}/{name}.json")) else {
        // Sources broken at random are too many to store, and the published
        // crate, which has a limit of size, carries none of the sets.
        assert!(name == "fuzzed" || env!("CARGO_PKG_NAME") == "postext", "no cases in {folder}");
        return vec![];
    };
    let only = std::env::var("DIAGRAM_ONLY").unwrap_or_default();
    let all: Vec<Value> = serde_json::from_str(&text).unwrap();
    all.into_iter().filter(|c| c["name"].as_str().unwrap().contains(&only)).collect()
}

/// Drop what stands for nothing, so that both writings of a value agree.
fn bare(v: &Value) -> Value {
    match v {
        Value::Object(o) => Value::Object(
            o.iter().map(|(k, v)| (k.clone(), bare(v))).filter(|(_, v)| !v.is_null() && *v != false).collect(),
        ),
        Value::Array(a) => a.iter().map(bare).collect(),
        Value::Number(n) => json!(n.as_f64()),
        v => v.clone(),
    }
}

fn first_difference(path: &str, a: &Value, b: &Value) -> Option<String> {
    match (a, b) {
        (Value::Object(x), Value::Object(y)) => x
            .keys()
            .chain(y.keys())
            .find_map(|k| first_difference(&format!("{path}.{k}"), &a[k.as_str()], &b[k.as_str()])),
        (Value::Array(x), Value::Array(y)) if x.len() == y.len() => {
            x.iter().zip(y).enumerate().find_map(|(i, (a, b))| first_difference(&format!("{path}[{i}]"), a, b))
        }
        (Value::String(x), Value::String(y)) if x != y && x.len() > 200 => {
            let at = x.bytes().zip(y.bytes()).position(|(a, b)| a != b).unwrap_or(x.len().min(y.len()));
            let near = |s: &str| {
                String::from_utf8_lossy(&s.as_bytes()[at.saturating_sub(60)..(at + 60).min(s.len())]).into_owned()
            };
            Some(format!("{path} at {at}:\n    {}\n    {}", near(x), near(y)))
        }
        _ if a == b => None,
        _ => Some(format!("{path}: {a} instead of {b}")),
    }
}

/// Drawings that differ on purpose, or for a source too broken to matter.
/// The reference breaks the longest name of these journeys at its own width,
/// from a rounding difference. The flowchart opens a group again inside
/// another one.
const RECORDED: [&str; 6] = [
    "s195-mermaid-journey-0-look11",
    "s195-mermaid-journey-2-look7",
    "s267-mermaid-journey-0-look3",
    "s267-mermaid-journey-2-look13",
    "f4692-mermaid-journey-look10",
    "f2712-mermaid-flowchart-look8",
];

/// Run every case, also those that stop, and tell how many differ. A recorded
/// difference that goes away has to leave the list.
fn compare(name: &str, run: impl Fn(&Value) -> Value) {
    let all = cases(name);
    let mut wrong = Vec::new();
    for case in &all {
        let got = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(case)));
        let difference = match got {
            Ok(got) => first_difference("", &bare(&got), &bare(&case["expected"])),
            Err(_) => Some("stopped".into()),
        };
        let of = case["name"].as_str().unwrap();
        let difference = match (RECORDED.contains(&of), difference) {
            (true, Some(d)) if d != "stopped" => None,
            (true, None) => Some(" agrees and is still recorded as different".into()),
            (_, d) => d,
        };
        wrong.extend(difference.map(|d| format!("{of}{d}")));
    }
    let shown = wrong.iter().take(8).cloned().collect::<Vec<_>>().join("\n");
    assert!(wrong.is_empty(), "{} of {} {name} differ\n{shown}", wrong.len(), all.len());
}

fn format(case: &Value) -> Format {
    Format::parse(case["format"].as_str().unwrap()).unwrap()
}

#[test]
fn reads_as_the_reference() {
    for set in ["parsed", "fuzzed"] {
        compare(set, |case| match read(case["source"].as_str().unwrap(), format(case)) {
            Ok(parsed) => {
                let mut out = serde_json::to_value(&parsed).unwrap();
                out["model"]["kind"] = parsed.model.kind().name().into();
                json!({"diagram": out})
            }
            Err(f) => {
                let error = if f.unsupported { "unsupported" } else { "unread" };
                json!({"error": error, "type": f.name, "line": f.line})
            }
        });
    }
}

/// Widths that depend on the letters, the weight and the slope only, the
/// same in the reference.
fn measure(text: &str, face: &Face) -> f64 {
    let units: f64 = text.encode_utf16().map(|u| f64::from(u % 7 + 4) / 12.).sum();
    units * face.size * if face.weight >= 600 { 1.1 } else { 1. } * if face.italic { 0.98 } else { 1. }
}

/// FNV-1a, 64 bits.
fn hash(text: &str) -> String {
    let next = |h: u64, b: u8| (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3);
    format!("{:x}", text.bytes().fold(0xcbf2_9ce4_8422_2325, next))
}

#[test]
fn draws_as_the_reference() {
    compare("rendered", |case| {
        let o = &case["options"];
        let s = |k: &str| std::sync::Arc::from(o["book"][k].as_str().unwrap());
        let book = Book {
            dpi: o["book"]["dpi"].as_f64().unwrap(),
            body: s("bodyFamily"),
            size: o["book"]["bodySizePx"].as_f64().unwrap(),
            mono: s("monoFamily"),
            text: s("textHex"),
            ink: s("inkHex"),
            single_ink: o["book"]["singleInk"].as_str().map(Into::into),
        };
        let nudge = o["nudge"].as_object().into_iter().flatten();
        let nudge = nudge.map(|(k, v)| (k.clone(), (v["x"].as_f64().unwrap(), v["y"].as_f64().unwrap()))).collect();
        let options = Options {
            settings: &o["diagrams"],
            themes: &o["themes"],
            book: &book,
            theme: o["theme"].as_str(),
            width: o["width"].as_f64().unwrap(),
            language: o["lang"].as_str().unwrap_or("en"),
            nudge: &nudge,
            measure: &measure,
        };
        let source = case["source"].as_str().unwrap();
        let out = render(source, format(case), &options);
        // A stored case holds the hash of its drawing.
        let whole = case["expected"]["svg"].as_str().is_some_and(|s| s.is_empty() || s.starts_with('<'));
        let svg = if whole { out.svg.to_string() } else { hash(&out.svg) };
        let nodes: Vec<Value> = out
            .nodes
            .iter()
            .map(|n| {
                json!({"id": n.id, "x": text::num(n.x), "y": text::num(n.y), "w": text::num(n.width),
                    "h": text::num(n.height), "label": n.label, "link": n.link, "tooltip": n.tooltip, "target": n.target})
            })
            .collect();
        let notices: Vec<Value> = out
            .notices
            .iter()
            .map(|n| json!({"problem": n.problem.name(), "name": n.name, "line": n.line, "text": n.text}))
            .collect();
        json!({
            "kind": out.kind.map(Kind::name), "alt": out.alt, "description": out.description, "notices": notices,
            "nodes": nodes, "steps": out.steps, "em": text::num(out.em), "minStroke": text::num(out.min_stroke),
            "minText": text::num(out.min_text), "svg": svg,
        })
    });
}
