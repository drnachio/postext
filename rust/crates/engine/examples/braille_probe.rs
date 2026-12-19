//! Consume braille-host records from stdin. No host dependency at runtime.
#[cfg(feature = "publication")]
use postext_engine::{
    Chapter, Document, ExportOptions,
    publication::braille::{self, Code, Grade, MathCode, Piece},
};
#[cfg(feature = "publication")]
use serde_json::{Value, json};
#[cfg(feature = "publication")]
use std::{
    io::{self, BufRead, Write},
    time::Instant,
};

#[cfg(feature = "publication")]
fn document(v: &Value) -> Result<(Document, ExportOptions), Box<dyn std::error::Error>> {
    let opts = &v["options"];
    let mut settings =
        ExportOptions { braille: braille::Options::from_settings(&opts["braille"]), ..Default::default() };
    settings.braille.duplex = v["pef"]["duplex"] == true;
    settings.metadata.date = v["pef"]["date"].as_str().unwrap_or("").into();
    settings.metadata.identifier = v["pef"]["identifier"].as_str().unwrap_or("").into();
    let book = if let Some(path) = opts["path"].as_str() {
        Document::from_bundle(&std::fs::read(std::path::Path::new("..").join(path))?)?
    } else {
        settings.braille.omit_implicit_title = opts["title"].is_null();
        let chapters = opts["chapters"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| Chapter::new(c["id"].as_str().unwrap(), "", c["markdown"].as_str().unwrap()))
            .collect();
        Document::book(
            opts["title"].as_str().unwrap_or("Untitled"),
            opts["lang"].as_str().unwrap_or("en"),
            chapters,
            opts.get("config").cloned().unwrap_or_else(|| json!({})),
        )?
    };
    Ok((book, settings))
}

#[cfg(feature = "publication")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in io::stdin().lock().lines() {
        let v: Value = serde_json::from_str(&line?)?;
        let result = if v["test"] == "word" {
            let code = match v["code"].as_str() {
                Some("es") => Code::Spanish,
                Some("fr") => Code::French,
                _ => Code::Ueb,
            };
            let grade = if v["grade"] == 2 { Grade::Contracted } else { Grade::Uncontracted };
            let pieces = v["pieces"]
                .as_array()
                .unwrap()
                .iter()
                .map(|p| {
                    if let Some(s) = p["cells"].as_str() {
                        Piece::Cells(s)
                    } else {
                        Piece::Text {
                            value: p["text"].as_str().unwrap(),
                            bold: p["bold"] == true,
                            italic: p["italic"] == true,
                        }
                    }
                })
                .collect::<Vec<_>>();
            json!(braille::translate_pieces(&pieces, code, grade).cells)
        } else {
            let (book, options) = document(&v)?;
            let n = v["iterations"].as_u64().unwrap_or(1);
            let mut last = Value::Null;
            let mut samples = Vec::new();
            for _ in 0..n {
                let before = Instant::now();
                let parsed = book.manuscript()?;
                let edition = parsed.braille(&options)?;
                let brf = edition.to_brf()?;
                let mid = Instant::now();
                let pef = edition.to_pef(&options)?;
                let end = Instant::now();
                if n > 1 {
                    let ms = |b: Instant, a: Instant| (b - a).as_nanos() as f64 / 1e6;
                    samples.push(json!([ms(mid, before), ms(end, mid), brf.len(), pef.len(), edition.pages.len()]));
                } else {
                    let s = edition.settings;
                    last = json!({"brf":String::from_utf8(brf)?,"pef":pef,"title":edition.title,"lang":edition.language,
                        "settings":{"code":s.code.key(),"grade":if s.grade==Grade::Contracted{2}else{1},
                        "cellsPerLine":s.cells_per_line,"linesPerPage":s.lines_per_page,"mathCode":if s.math_code==MathCode::Nemeth{"nemeth"}else{"latex"}},
                        "warnings":edition.diagnostics.iter().map(|d|json!({"code":d.code.trim_start_matches("braille."),"message":d.message})).collect::<Vec<_>>()});
                }
            }
            if n > 1 { json!({"key":v["key"],"samples":samples}) } else { last }
        };
        writeln!(out, "{result}")?;
    }
    Ok(())
}
#[cfg(not(feature = "publication"))]
fn main() {}
