//! Write the document tree of 1.x for each case of a file, one JSON line
//! each, in the faces of the command-line package.
//! `migration/tree/reference.mjs` writes the same file from 1.x, and
//! `migration/tree/compare.py` compares both. A third argument names the
//! only case to write.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions};
use serde_json::{Value, json};
use std::io::{BufWriter, Write};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond"), ("Open Sans", "OpenSans")] {
        for (weight, italic, name) in
            [(400, false, "400"), (400, true, "400i"), (600, false, "600"), (700, false, "700"), (700, true, "700i")]
        {
            let Ok(bytes) = std::fs::read(format!("{ROOT}packages/postext-cli/fonts/{file}-{name}.ttf")) else {
                continue;
            };
            engine.register_font(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
        }
    }
    let faces = std::fs::read_to_string(format!("{ROOT}rust/migration/openers/comic-faces.json")).unwrap();
    for face in serde_json::from_str::<Vec<Value>>(&faces).unwrap() {
        let text = |key: &str| face[key].as_str().unwrap();
        if matches!(text("family"), "Bangers" | "Comic Neue") {
            let bytes = std::fs::read(format!("{ROOT}{}", text("file"))).unwrap();
            let weight = face["weight"].as_u64().unwrap() as u16;
            let descriptor = FontDescriptor::new(text("family")).style(weight, text("style") == "italic");
            engine.register_font(descriptor, bytes).unwrap();
        }
    }
    engine
}

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let data: Value = serde_json::from_str(&std::fs::read_to_string(&args[1]).unwrap()).unwrap();
    let mut out = BufWriter::new(std::fs::File::create(&args[2]).unwrap());
    let engine = engine();
    let chosen = |case: &&Value| args.get(3).is_none_or(|key| case["key"] == key.as_str());
    for case in data["cases"].as_array().unwrap().iter().filter(chosen) {
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"rules.md","title":"Rules"}],"config":case["config"],"resources":resources});
        let chapter = Chapter::new("rules.md", "Rules", case["markdown"].as_str().unwrap());
        let tree = OpenOptions::default()
            .from_parts(manifest, vec![chapter], Default::default())
            .and_then(|doc| engine.compose(&doc))
            .map(|book| book.document_tree());
        let line = match tree {
            Ok(tree) => json!({"key":case["key"],"tree":tree}),
            Err(e) => json!({"key":case["key"],"tree":null,"error":e.to_string()}),
        };
        writeln!(out, "{line}").unwrap();
    }
}
