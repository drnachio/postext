//! The citations and the lists of works of a braille edition. The pages are
//! those of 1.x (`rust/migration/braille-citations.ts`).
#![cfg(feature = "publication")]

use postext_engine::{
    CONFIG_VERSION, Chapter, ExportOptions, OpenOptions,
    publication::braille::{Code, Edition, Grade, ascii, translate},
};
use serde_json::{Value, json};

const CASES: &str = include_str!("../../../migration/braille-citations.json");
const WORKS: &str = "---\nreferences:\n  - {id: ann, type: book, title: Salt, issued: {year: 2020}, author: [{family: Ann, given: Mary}]}\n---\n";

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
fn text(markdown: &str, config: Value) -> String {
    let edition = read(&[&format!("{WORKS}{markdown}")], "en", config, &json!([]));
    let pages = lines(&edition).split_off(1);
    pages.iter().flat_map(|p| &p[..p.len() - 1]).flat_map(|l| l.split_whitespace()).collect::<Vec<_>>().join(" ")
}
fn cells(text: &str) -> String {
    ascii(&translate(text, Code::Ueb, Grade::Uncontracted).cells)
}

#[test]
fn citations_and_works_have_the_pages_of_1x() {
    let data: Value = serde_json::from_str(CASES).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 27);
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
fn a_heading_prints_the_citation_as_it_is_written() {
    let out = text("# Salt [@ann]\n\nText.", json!({}));
    assert!(out.starts_with(&format!("{} {}", cells("Salt [@ann]"), cells("Text."))), "{out}");
}

#[test]
fn a_last_chapter_without_text_does_not_lose_the_list() {
    let first = format!("{WORKS}One [@ann].");
    let edition = read(&[&first, "---\ntitle: End\n---\n"], "en", json!({}), &json!([]));
    let pages = lines(&edition);
    let page = pages.iter().position(|p| p.iter().any(|l| l.trim() == cells("References")));
    assert_eq!(page, Some(pages.len() - 1), "{pages:?}");
    assert!(!pages[pages.len() - 1].iter().any(|l| l.contains(&cells("One"))), "{pages:?}");
}

#[test]
fn a_raised_number_stands_between_parentheses() {
    let config = json!({"citations":{"style":"ieee","marker":"superscript"}});
    let out = text("In 2020 [@ann].", config);
    assert!(out.contains(&cells("2020 (1).")), "{out}");
}

#[test]
fn a_character_that_shows_nothing_is_named_by_its_code() {
    let edition = read(&["A\u{e1a9}b\u{fe0f} \u{200e}c 字"], "en", json!({}), &json!([]));
    let notes: Vec<_> = edition.diagnostics.iter().map(|d| d.message.as_str()).collect();
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(notes[0].ends_with("U+E1A9 ×1, \"字\" ×1"), "{notes:?}");
}

#[test]
fn a_poem_writes_its_own_notes_and_those_of_its_citations() {
    let poem = ":::verse\nOne[^n]\nTwo[@ann]\n:::\n\n[^n]: Three.";
    let out = text(poem, json!({"citations":{"style":"chicago-notes-bibliography","bibliography":{"auto":false}}}));
    assert!(out.starts_with(&format!("{} {}", cells("One(1)"), cells("Two(2)"))), "{out}");
    assert!(out.contains(&format!("{} {}", cells("(1) Three."), cells("(2) Mary Ann"))), "{out}");
}
