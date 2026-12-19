//! Same two chapters as the original library baseline. Pass an output
//! directory for package validation, omit it for the rotating benchmark.
#[cfg(feature = "course")]
#[path = "support/allocations.rs"]
mod allocations;
#[cfg(not(feature = "course"))]
fn main() {
    eprintln!("enable --features course")
}
#[cfg(feature = "course")]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use postext_engine::{
        CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Metadata,
        publication::course::{CourseLayout, ScormVersion},
    };
    use serde_json::{Value, json};
    use std::{fs, path::PathBuf, time::Instant};
    let v: Value = serde_json::from_str(include_str!("../../../migration/baseline/scorm-wasm.json"))?;
    let m = &v["metadata"];
    let mut engine = Engine::new();
    engine.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )?;
    engine.register_font(
        "Open Sans",
        include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-600.ttf").as_slice(),
    )?;
    let chapters = v["chapters"]
        .as_array()
        .unwrap()
        .iter()
        .enumerate()
        .map(|(i, c)| Chapter::new(format!("{i}.md"), "", c.as_str().unwrap()))
        .collect();
    let metadata = Metadata {
        title: m["title"].as_str().unwrap().into(),
        language: m["language"].as_str().unwrap().into(),
        identifier: m["identifier"].as_str().unwrap().into(),
        ..Default::default()
    };
    let book = Document::book(&metadata.title, &metadata.language, chapters, v["config"].clone())?;
    let view = engine.compose(&book)?;
    let mut options = ExportOptions { metadata, ..Default::default() };
    let target = std::env::args_os().nth(1).map(PathBuf::from);
    if let Some(dir) = &target {
        fs::create_dir_all(dir)?
    }
    let mut samples = json!({});
    let token = CancellationToken::new();
    for _ in 0..if target.is_some() { 1 } else { 101 } {
        for version in [ScormVersion::V12, ScormVersion::V2004] {
            for layout in [CourseLayout::Fixed, CourseLayout::Reflowable] {
                options.course.layout = layout;
                options.course.version = version;
                let id = format!("{}-{}", version.name(), layout.name());
                let (a, b) = allocations::totals();
                let start = Instant::now();
                let package = view.export_with(Format::Scorm, &options, &token, |_| {})?;
                let ms = start.elapsed().as_secs_f64() * 1000.;
                let (c, d) = allocations::totals();
                if let Some(dir) = &target {
                    fs::write(dir.join(format!("{id}.zip")), &package.bytes)?
                }
                if samples[&id].is_null() {
                    samples[&id] = json!([])
                }
                samples[&id].as_array_mut().unwrap().push(json!([ms, package.bytes.len(), c - a, d - b]));
            }
        }
    }
    println!("{}", json!({"backend":"rust","columns":["ms","bytes","requests","requestedBytes"],"samples":samples}));
    Ok(())
}
