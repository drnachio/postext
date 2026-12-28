//! Print each case of a file as a PDF, `OUT/<number of the case>.pdf`.
//! `migration/tree/print.mjs` prints the same file with 1.x, and
//! `migration/page-images.py cases` compares the pages of both.
//!
//! The engine has the pinned families that the case names and the default
//! ones. With more, a missing letter would come from another family, where
//! 1.x prints an empty box.
//!
//! A case is one line of `migration/tree/picture-cases.mjs`: `key`,
//! `markdown`, `config`, `resources` and `files`, the bytes of its pictures
//! in base64. What a case could not print goes to the standard error.
use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_engine::{CONFIG_VERSION, Chapter, ExportOptions, Format, OpenOptions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

#[path = "support/library.rs"]
mod library;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[1]).unwrap();
    for (n, line) in input.lines().enumerate() {
        let case: Value = serde_json::from_str(line).unwrap();
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let manifest = json!({"id":"case","name":"Case","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"case.md","title":""}],"config":case["config"],"resources":case["resources"]});
        let files: BTreeMap<String, Arc<[u8]>> = case["files"]
            .as_object()
            .unwrap()
            .iter()
            .map(|(id, data)| (id.clone(), STANDARD.decode(data.as_str().unwrap()).unwrap().into()))
            .collect();
        // The words of a drawing name their families too.
        let drawings: Vec<_> = files.values().map(|data| String::from_utf8_lossy(data)).collect();
        let named = |family: &str| {
            matches!(family, "EB Garamond" | "Open Sans" | "Source Code Pro")
                || line.contains(family)
                || drawings.iter().any(|text| text.contains(family))
        };
        let engine = library::faces_of(named);
        let chapter = Chapter::new("case.md", "", case["markdown"].as_str().unwrap());
        let printed = OpenOptions::default()
            .from_parts(manifest, vec![chapter], files)
            .and_then(|doc| engine.compose(&doc))
            .and_then(|book| book.export_with(Format::Pdf, &ExportOptions::default(), &Default::default(), |_| ()));
        match printed {
            Ok(file) => std::fs::write(format!("{}/{n}.pdf", args[2]), file.bytes).unwrap(),
            Err(e) => eprintln!("{}: {e}", case["key"]),
        }
    }
}
