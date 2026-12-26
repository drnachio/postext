//! A digest of the SVG pages of each case of a settings file (`*.jsonl`,
//! from `migration/tree/settings.py`), one JSON line each, beside a digest
//! of its document tree. `migration/tree/unpainted.py` reads it to find the
//! settings that change the tree and leave the pages as they were.
use postext_engine::{CONFIG_VERSION, Chapter, ExportOptions, Format, OpenOptions};
use serde_json::{Value, json};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::{BufWriter, Write};

#[path = "support/library.rs"]
mod library;

const PICTURE: &[u8] = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR\0\0\0\x01\0\0\0\x01\x08\0\0\0\0:~\x9bU";

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let input = std::fs::read_to_string(&args[1]).unwrap();
    let mut out = BufWriter::new(std::fs::File::create(&args[2]).unwrap());
    let engine = library::library();
    for line in input.lines() {
        let case: Value = serde_json::from_str(line).unwrap();
        let locale = case["config"]["locale"].as_str().unwrap_or("en");
        let resources = case.get("resources").cloned().unwrap_or(json!([]));
        let manifest = json!({"id":"rules","name":"Rules","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
            "chapters":[{"file":"rules.md","title":"Rules"}],"config":case["config"],"resources":&resources});
        // Any bytes do for a page that only names its pictures.
        let mut assets = std::collections::BTreeMap::new();
        for file in resources.as_array().unwrap().iter().filter_map(|r| r["bitmap"]["fileId"].as_str()) {
            assets.insert(file.to_owned(), PICTURE.into());
        }
        let chapter = Chapter::new("rules.md", "Rules", case["markdown"].as_str().unwrap());
        let book = OpenOptions::default()
            .from_parts(manifest, vec![chapter], assets.clone())
            .and_then(|doc| engine.compose(&doc));
        let Ok(book) = book else { continue };
        let mut pages = vec![];
        for page in 0..book.pages().count() {
            let options = ExportOptions { page, ..Default::default() };
            let drawn = book.export_with(Format::Svg, &options, &Default::default(), |_| ());
            let mut digest = DefaultHasher::new();
            match drawn {
                Ok(file) => file.bytes.hash(&mut digest),
                Err(e) => {
                    eprintln!("{} page {page}: {e}", case["key"]);
                    e.to_string().hash(&mut digest)
                }
            }
            pages.push(format!("{:x}", digest.finish()));
        }
        writeln!(out, "{}", json!({"key":case["key"],"pages":pages})).unwrap();
    }
}
