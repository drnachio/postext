//! Machine-readable differential probe. All I/O is outside the library.
use postext_engine::{OpenOptions, Result};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;
use std::time::Instant;

#[derive(Clone, Copy)]
enum Projection {
    Book,
    Keys,
    Languages,
    Trims,
}

fn project(case: &Value, adopt: bool, projection: Projection) -> Result<Value> {
    let path = Path::new(case["file"].as_str().unwrap());
    let options = OpenOptions { locale: case["request"].as_str().map(str::to_owned), ..Default::default() };
    let bytes = (path.extension().is_some_and(|e| e == "postext")).then(|| std::fs::read(path).unwrap());
    let t = Instant::now();
    let book = if let Some(bytes) = bytes {
        options.open(bytes.into())?
    } else {
        options.from_directory(path.parent().unwrap())?
    };
    let (book, elapsed) = if adopt {
        // This projection only needs the selected chapters. External
        // attachment bytes are covered by the separate save differential.
        let manifest = book.manifest().clone();
        let chapters = book.chapters().cloned().collect();
        let t = Instant::now();
        let direct = options.from_parts(manifest, chapters, Default::default())?;
        (direct, t.elapsed().as_secs_f64() * 1000.)
    } else {
        (book, t.elapsed().as_secs_f64() * 1000.)
    };
    if matches!(projection, Projection::Trims) {
        let styles = book.resolved_styles()?;
        return Ok(json!({"file":case["file"],"request":case["request"],"locale":book.locale(),
            "chapters":book.chapter_count(),"sizePreset":styles.settings["page"]["sizePreset"],
            "dpi":styles.page.dpi,"trim":[styles.page.width,styles.page.height]}));
    }
    if matches!(projection, Projection::Languages) {
        let styles = book.resolved_styles()?;
        return Ok(json!({"file":case["file"],"request":case["request"],"locale":book.locale(),
            "chapters":book.chapter_count(),"tag":styles.locale.as_ref(),"language":styles.body.text.shaping_language(),
            "keep":styles.body.cjk["wordBreak"] == "keep-all"}));
    }
    if matches!(projection, Projection::Keys) {
        let fields = book
            .unknown_config_keys()
            .iter()
            .map(|w| (&w.path, &w.key, &w.suggestion, w.to_string()))
            .collect::<Vec<_>>();
        return Ok(json!({"file":case["file"],"request":case["request"],"locale":book.locale(),
            "chapters":book.chapters().count(),"fields":fields}));
    }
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
    let adopt = std::env::args().skip(1).any(|s| s == "--adopt");
    let projection = if std::env::args().any(|s| s == "--trims") {
        Projection::Trims
    } else if std::env::args().any(|s| s == "--languages") {
        Projection::Languages
    } else if std::env::args().any(|s| s == "--keys") {
        Projection::Keys
    } else {
        Projection::Book
    };
    for line in io::stdin().lock().lines() {
        let case: Value = serde_json::from_str(&line.unwrap()).unwrap();
        let row = project(&case, adopt, projection)
            .unwrap_or_else(|e| json!({"file":case["file"],"request":case["request"],"error":e.to_string()}));
        println!("{row}");
    }
}
