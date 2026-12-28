//! The chips, the notes of verse and the notes of figures and tables in a
//! braille edition. The pages are those of 1.x
//! (`rust/migration/braille-words.ts`).
#![cfg(feature = "publication")]

use postext_engine::{
    CONFIG_VERSION, Chapter, Document, ExportOptions, OpenOptions,
    publication::braille::{Code, Edition, Grade, ascii, translate},
};
use serde_json::{Value, json};

const CASES: &str = include_str!("../../../migration/braille-words.json");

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
/// The words of a chapter in English, without the title page and the numbers
/// of the pages.
fn text(markdown: &str, resources: Value) -> String {
    let pages = lines(&read(&[markdown], "en", json!({}), &resources)).split_off(1);
    pages.iter().flat_map(|p| &p[..p.len() - 1]).flat_map(|l| l.split_whitespace()).collect::<Vec<_>>().join(" ")
}
fn cells(text: &str) -> String {
    ascii(&translate(text, Code::Ueb, Grade::Uncontracted).cells)
}

#[test]
fn chips_and_notes_have_the_pages_of_1x() {
    let data: Value = serde_json::from_str(CASES).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 25);
    for case in cases {
        let chapters: Vec<_> = case["chapters"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        let edition = read(&chapters, case["lang"].as_str().unwrap(), case["config"].clone(), &data["resources"]);
        let (name, pages) = (&case["name"], lines(&edition));
        for (i, (page, theirs)) in pages.iter().zip(case["pages"].as_array().unwrap()).enumerate() {
            assert_eq!(json!(page), *theirs, "{name}, page {i}");
        }
        assert_eq!(pages.len(), case["pages"].as_array().unwrap().len(), "{name}");
        let notes: Vec<_> = edition.diagnostics.iter().map(|d| format!("{}: {}", d.code, d.message)).collect();
        assert_eq!(json!(notes), case["warnings"], "{name}");
        assert!(edition.to_brf().is_ok(), "{name}");
        assert!(edition.to_pef(&Default::default()).is_ok(), "{name}");
    }
}

#[test]
fn a_chip_in_a_title_does_not_repeat_in_a_reference() {
    let out = text("# One :chip[Key] {#one}\n\nSee :ref{id=\"one\" style=\"title\"}.", json!([]));
    assert!(out.starts_with(&cells("One Key")), "{out}");
    assert_eq!(out.matches(&cells("Key")).count(), 1, "{out}");
}

#[test]
fn a_field_with_a_value_has_its_description_too() {
    let out = text("A :chip[**Check** x]{field=\"d\" tooltip=\"How you pay\"}, :chip[3]{field=\"e\"}.", json!([]));
    assert_eq!(out, text("A How you pay: **Check** x, 3.", json!([])));
}

#[test]
fn a_book_without_chapters_has_its_title() {
    // A bundle that holds a design only.
    let design = include_bytes!("../../../../apps/web/public/designs/novel.postext");
    let book = Document::from_bundle(design).unwrap();
    let pages = lines(&book.manuscript().unwrap().braille(&ExportOptions::default()).unwrap());
    assert!(pages.len() == 1 && pages[0][0].trim() == cells("Novel"), "{pages:?}");
}

#[test]
fn the_answer_of_a_gap_is_not_given_away() {
    let out = text(":::exercise{type=\"gaps\"}\nWater is [[wet]] and :chip[cold].\n:::", json!([]));
    assert!(!out.contains(&cells("wet")) && out.contains(&cells("cold")), "{out}");
}

#[test]
fn the_note_of_a_figure_that_nobody_places_is_not_written() {
    let map = json!([{"id":"map","typeId":"figure","kind":"bitmap","caption":"A map","note":"A source."}]);
    assert!(!text("Text.", map.clone()).contains(&cells("source")));
    let out = text("Text.\n\n::resource{id=\"map\"}\n\nEnd.", map);
    let at = |word: &str| out.find(&cells(word)).unwrap_or_else(|| panic!("{word}: {out}"));
    assert!(at("map") < at("source") && at("source") < at("End"), "{out}");
}
