#![cfg(feature = "publication")]
//! Boxes for the foot of the page in the editable Word files. They come
//! after the story that they close.
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::json;

fn book(source: &str) -> Document {
    let config = json!({"calloutStyles": [{"id": "brief", "name": "Brief", "placement": "bottom"}, {"id": "note"}]});
    Document::book("Paper", "en", vec![Chapter::new("one.md", "One", source)], config).unwrap()
}

fn export(book: &Document) -> Vec<u8> {
    book.manuscript().unwrap().export(Format::Docx).unwrap().bytes
}

/// The words that the file shows, in its order, of those that are asked for.
fn order(source: &str) -> String {
    let parts = postext_compress::unzip(&export(&book(source)), 16 << 20).unwrap();
    let story = parts.into_iter().find(|e| e.name == b"word/document.xml").unwrap().data;
    let story = String::from_utf8(story).unwrap();
    let texts = story.split("<w:t xml:space=\"preserve\">").skip(1).map(|s| s.split('<').next().unwrap());
    texts.collect::<Vec<_>>().join(" ")
}

const BOX: &str = ":::callout{placement=\"bottom\"}\nBrief.\n:::\n\n";

#[test]
fn a_box_for_the_foot_follows_the_story_it_closes() {
    let story = format!("# Paper\n\n## Lead\n\nFirst.\n\n{BOX}Second.\n\n### Aside\n\nThird.\n\n## Other\n\nFourth.\n");
    assert_eq!(order(&story), "Paper Lead First. Second. Aside Third. Brief. Other Fourth.");
    // At the end of the chapter, before a new page and before another box.
    assert_eq!(order(&format!("First.\n\n{BOX}Second.\n")), "First. Second. Brief.");
    assert_eq!(order(&format!("First.\n\n{BOX}Second.\n\n:::pagebreak\n\nThird.\n")), "First. Second. Brief. Third.");
    let two = format!("First.\n\n{BOX}Second.\n\n{}Third.\n", BOX.replace("Brief", "Last"));
    assert_eq!(order(&two), "First. Second. Brief. Third. Last.");
}

#[test]
fn the_style_of_the_box_sends_it_to_the_foot() {
    let kind =
        |kind: &str, more: &str| format!("First.\n\n:::callout{{type=\"{kind}\"{more}}}\nBrief.\n:::\n\nSecond.\n");
    assert_eq!(order(&kind("brief", "")), "First. Second. Brief.");
    assert_eq!(order(&kind("note", "")), "First. Brief. Second.");
    assert_eq!(order(&kind("brief", " placement=\"here\"")), "First. Brief. Second.");
}

#[test]
fn its_words_come_back_to_their_place() {
    let source = format!("# Paper\n\nFirst.\n\n{BOX}Second.\n\n# Other\n\nFourth.\n");
    let book = book(&source);
    let bytes = export(&book);
    let file = WordDocument::open(bytes.clone()).unwrap();
    let same = file.apply(&book).unwrap();
    assert!(!same.changed() && same.diagnostics.is_empty(), "{:?}", same.diagnostics);
    let mut entries = postext_compress::unzip(&bytes, 16 << 20).unwrap();
    let story = entries.iter_mut().find(|e| e.name == b"word/document.xml").unwrap();
    let xml = String::from_utf8(std::mem::take(&mut story.data)).unwrap();
    story.data = xml.replace("Brief.", "Short.").replace("Second.", "Next.").into_bytes();
    let packed: Vec<_> = entries
        .iter()
        .map(|e| postext_compress::ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect();
    let after = WordDocument::open(postext_compress::zip(&packed)).unwrap().apply(&book).unwrap();
    let text = after.document.chapter(0).unwrap().source.text().into_owned();
    assert_eq!(text, source.replace("Brief.", "Short.").replace("Second.", "Next."));
}
