//! What a braille edition writes of the parts of a book, of the figures of
//! its notes and of the own words of its figures. The pages are those of 1.x
//! (`rust/migration/braille-parts.ts`).
#![cfg(feature = "publication")]

use postext_engine::{
    CONFIG_VERSION, Chapter, ExportOptions, OpenOptions,
    publication::braille::{Edition, ascii},
};
use serde_json::{Value, json};

const CASES: &str = include_str!("../../../migration/braille-parts.json");

fn read(chapters: &[&str], lang: &str, config: Value, resources: &Value) -> Edition {
    let files: Vec<_> = (0..chapters.len()).map(|i| format!("{i}.md")).collect();
    let listed: Vec<_> = files.iter().map(|f| json!({"title":f,"file":f})).collect();
    let manifest = json!({"version":2,"id":"book","name":"Book","locale":lang,"configVersion":CONFIG_VERSION,
        "chapters":listed,"config":config,"resources":resources});
    let chapters = files.iter().zip(chapters).map(|(f, text)| Chapter::new(f.clone(), f.clone(), *text)).collect();
    let book = OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap();
    book.manuscript().unwrap().braille(&ExportOptions::default()).unwrap()
}
fn lines(edition: &Edition) -> Vec<Vec<String>> {
    edition.pages.iter().map(|p| p.iter().map(|l| ascii(l).trim_end().to_owned()).collect()).collect()
}

#[test]
fn parts_and_figures_have_the_pages_of_1x() {
    let data: Value = serde_json::from_str(CASES).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 27);
    for case in cases {
        let chapters: Vec<_> = case["chapters"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        let edition = read(&chapters, case["lang"].as_str().unwrap(), case["config"].clone(), &data["resources"]);
        let (name, pages) = (&case["name"], lines(&edition));
        assert_eq!(json!(pages), case["pages"], "{name}");
        let notes: Vec<_> = edition.diagnostics.iter().map(|d| format!("{}: {}", d.code, d.message)).collect();
        assert_eq!(json!(notes), case["warnings"], "{name}");
    }
}
