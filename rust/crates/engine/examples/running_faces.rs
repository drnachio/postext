//! Probe painted running titles and folios with exact registered faces.
#[path = "support/timings.rs"]
mod timings;
use postext_engine::vdt::{Decoration, DecorationSource};
use postext_engine::{Chapter, Document, Edit, Engine, FontDescriptor, Result, Snapshot};
use serde_json::{Value, json};
use std::io::{self, BufRead};
use std::path::Path;
use timings::Recorder;

fn projection(doc: &Snapshot) -> Value {
    let mut bands = vec![];
    for page in doc.pages() {
        for (piece, source) in page.decorations.iter().zip(page.decoration_sources.iter()) {
            let kind = match source {
                DecorationSource::Header(_) => "header",
                DecorationSource::Footer(_) => "footer",
                _ => continue,
            };
            let Decoration::Text(placed) = piece else { continue };
            let line = &placed.line;
            let faces = line
                .runs
                .iter()
                .map(|r| {
                    let face = doc.fonts().get(r.font).unwrap().descriptor();
                    json!([face.family.as_ref(), face.weight, r.weight, line.run_text(r)])
                })
                .collect::<Vec<_>>();
            bands.push(json!({"page":page.index,"kind":kind,"faces":faces,
              "text":line.text.as_ref(),"missing":line.missing_glyphs(),"advance":line.advance}));
        }
    }
    let warnings = doc.diagnostics().iter().map(|w| json!([w.code, w.page, w.message])).collect::<Vec<_>>();
    json!({"bands":bands,"warnings":warnings,"pages":doc.page_count()})
}

fn sample(engine: &Engine, req: &Value, measure: bool) -> Result<Value> {
    let s = req["markdown"].as_str().unwrap();
    let config = &req["config"];
    let book = Document::book(
        "Test",
        config["locale"].as_str().unwrap(),
        vec![Chapter::new("one.md", "", s)],
        config.clone(),
    )?;
    let original = engine.compose(&book)?;
    let expected = projection(&original);
    let at = s.rfind("End").unwrap();
    let clean = engine.compose(&book.replace(0, at..at + 1, "e")?)?;
    let mut recorder = Recorder::default();
    let samples = if measure && req["measure"] == true { 101 } else { 0 };
    for i in 0..if samples == 0 { 1 } else { samples + 5 } {
        if i == 5 {
            recorder = Recorder::default();
        }
        let mut session = engine.session(book.clone())?;
        let view = recorder.time("compose", || session.compose())?;
        let edited = recorder.time("edit", || session.edit(Edit::new(&view, 0, at..at + 1, "e")))?;
        assert_eq!(projection(&view), expected);
        assert!(edited.snapshot.pages().eq(clean.pages()));
        assert_eq!(edited.snapshot.diagnostics(), clean.diagnostics());
    }
    let mut row = json!({"name":req["name"],"view":expected});
    if samples > 0 {
        row["cost"] = json!({"times":recorder.samples,"requests":recorder.requests,"bytes":recorder.bytes});
    }
    Ok(row)
}

fn main() -> Result<()> {
    let mut engine = Engine::new();
    let dir = std::env::args().nth(1).expect("supply the Noto Sans KR font folder");
    let timed = std::env::args().any(|a| a == "--measure");
    for weight in [400, 600, 700] {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../../packages/postext-cli/fonts/OpenSans-{weight}.ttf"));
        engine.register_font(FontDescriptor::new("Open Sans").style(weight, false), std::fs::read(path).unwrap())?;
    }
    for weight in [400, 700] {
        let path = Path::new(&dir).join(format!("{weight}-normal.ttf"));
        engine.register_font(FontDescriptor::new("Noto Sans KR").style(weight, false), std::fs::read(path).unwrap())?;
    }
    for line in io::stdin().lock().lines() {
        let req: Value = serde_json::from_str(&line.unwrap()).unwrap();
        println!("{}", sample(&engine, &req, timed)?);
    }
    Ok(())
}
