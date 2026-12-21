//! Print the same point sizes at every layout density in the specimen.
//! No platform fonts or external commands. File I/O is only for inspection.
#[cfg(feature = "pdf")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Metadata};
    use serde_json::{Value, json};
    use std::{env, fs, path::PathBuf};
    let out = PathBuf::from(env::args_os().nth(1).ok_or("missing output directory")?);
    fs::create_dir(&out)?;
    let v: Value = serde_json::from_str(include_str!("../../../migration/type-size.json"))?;
    let field = |k: &str| v[k].as_str().unwrap();
    let mut engine = Engine::new();
    let face = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
    engine.register_font("Lora", face.as_slice())?;
    let options = ExportOptions {
        metadata: Metadata {
            title: field("title").into(),
            identifier: field("identifier").into(),
            language: field("language").into(),
            modified: field("date").into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let token = CancellationToken::new();
    let mut cfg = v["config"].clone();
    cfg["paragraphStyles"] = Value::Array(
        v["sizes"]
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(|(i, size)| {
                let mut style = cfg["bodyText"].clone();
                style["id"] = json!(format!("size{i}"));
                style["name"] = style["id"].clone();
                style["fontSize"]["value"] = size.clone();
                style["lineHeight"]["value"] = json!((1.5 * size.as_f64().unwrap()).ceil());
                style
            })
            .collect(),
    );
    for dpi in v["dpi"].as_array().unwrap() {
        cfg["page"]["dpi"] = dpi.clone();
        let doc = Document::book(
            field("title"),
            field("language"),
            vec![Chapter::new("x.md", "", field("markdown"))],
            cfg.clone(),
        )?;
        let view = engine.compose(&doc)?;
        assert_eq!(view.page_count(), 1);
        let bytes = view.export_with(Format::Pdf, &options, &token, |_| {})?.bytes;
        assert_eq!(view.export_with(Format::Pdf, &options, &token, |_| {})?.bytes, bytes);
        fs::write(out.join(format!("{dpi}.pdf")), bytes)?;
    }
    Ok(())
}
#[cfg(not(feature = "pdf"))]
fn main() {
    eprintln!("enable pdf")
}
