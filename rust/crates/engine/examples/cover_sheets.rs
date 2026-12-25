//! Covers of the jobs of `migration/covers/reference.ts`, for `compare.py`.
//! `cargo run --example cover_sheets --features publication -- FOLDER`.
#[path = "../tests/common/covers.rs"]
mod covers;

use covers::write;
use postext_engine::cover::SheetKind;
use postext_engine::{Document, OpenOptions};
use serde_json::{Value, json};
use std::path::Path;

fn main() {
    let folder = std::env::args().nth(1).expect("the folder of the jobs");
    let folder = Path::new(&folder);
    let jobs: Vec<Value> = serde_json::from_slice(&std::fs::read(folder.join("jobs.json")).unwrap()).unwrap();
    let mut open: Option<(Value, Value, Document)> = None;
    let mut out = Vec::new();
    for job in &jobs {
        if open.as_ref().is_none_or(|(dir, locale, _)| *dir != job["dir"] || *locale != job["locale"]) {
            let options = OpenOptions { locale: job["locale"].as_str().map(Into::into), ..Default::default() };
            let doc = options.from_directory(job["dir"].as_str().unwrap()).unwrap();
            open = Some((job["dir"].clone(), job["locale"].clone(), doc));
        }
        let mut config = open.as_ref().unwrap().2.config().clone();
        config["production"]["versions"] = json!([job["version"]]);
        let doc = open.as_ref().unwrap().2.with_config(config).unwrap();
        let kind = match job["sheet"].as_str().unwrap() {
            "jacket" => SheetKind::Jacket,
            "endpaperFront" => SheetKind::EndpaperFront,
            "endpaperBack" => SheetKind::EndpaperBack,
            _ => SheetKind::Cover,
        };
        out.push(match doc.cover_for(None, kind, job["pages"].as_u64().unwrap() as usize) {
            Ok(cover) => write(&job["key"], &cover),
            Err(error) => json!({"key": job["key"], "error": error.to_string()}),
        });
    }
    std::fs::write(folder.join("native.json"), serde_json::to_vec(&out).unwrap()).unwrap();
}
