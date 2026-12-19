//! Machine-readable differential probe. All I/O is outside the library.
use postext_engine::{OpenOptions, Result};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;
use std::time::Instant;

fn project(case: &Value) -> Result<Value> {
    let path = Path::new(case["file"].as_str().unwrap());
    let options = OpenOptions { locale: case["request"].as_str().map(str::to_owned), ..Default::default() };
    let bytes = (path.extension().is_some_and(|e| e == "postext")).then(|| std::fs::read(path).unwrap());
    let t = Instant::now();
    let book = if let Some(bytes) = bytes {
        options.open(bytes.into())?
    } else {
        options.from_directory(path.parent().unwrap())?
    };
    let elapsed = t.elapsed().as_secs_f64() * 1000.;
    let chapters: Vec<_> = book
        .chapters()
        .map(|ch| {
            json!({
                "title":&*ch.title,"file":&*ch.file,"markdown":ch.source.text()
            })
        })
        .collect();
    let ids: Vec<_> = book.resources().iter().map(|r| r.id()).collect();
    let warnings: Vec<_> = book.diagnostics().iter().map(|d| &d.message).collect();
    Ok(json!({"file":case["file"],"request":case["request"],"elapsed":elapsed,
        "locale":book.locale(),"name":book.name(),"chapters":chapters,
        "config":book.config(),"resourceIds":ids,"warnings":warnings}))
}

fn main() {
    for line in io::stdin().lock().lines() {
        let case: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let row = project(&case)
            .unwrap_or_else(|e| json!({"file":case["file"],"request":case["request"],"error":e.to_string()}));
        println!("{row}");
    }
}
