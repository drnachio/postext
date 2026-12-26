#![cfg(feature = "publication")]
//! The macros of a book in the outputs that write its formulas again.
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::json;

const SOURCE: &str = "# Chance\n\nHere $\\E(x)$ is small.\n\n$$\\Var(x) = \\abs{y}$$\n";

fn book() -> Document {
    let config = json!({"math": {"macros": {
        "E": "\\operatorname{E}", "Var": "\\operatorname{Var}", "abs": "\\left\\lvert #1\\right\\rvert"
    }}});
    Document::book("Notes", "en", vec![Chapter::new("one.md", "One", SOURCE)], config).unwrap()
}

fn story(bytes: &[u8]) -> String {
    let parts = postext_compress::unzip(bytes, 16 << 20).unwrap();
    String::from_utf8(parts.into_iter().find(|e| e.name == b"word/document.xml").unwrap().data).unwrap()
}

#[test]
fn word_sets_the_formulas_that_use_them() {
    let book = book();
    for format in [Format::Docx, Format::DocxSemantic] {
        let file = book.manuscript().unwrap().export(format).unwrap();
        assert!(file.diagnostics.iter().all(|d| d.code != "docxTexSource"), "{:?}", file.diagnostics);
        let xml = story(&file.bytes);
        assert_eq!(xml.matches("<m:oMath>").count(), 2);
        assert!(!xml.contains("\\E") && !xml.contains("\\Var"));
        // The source keeps the macros.
        let back = WordDocument::open(file.bytes).unwrap().apply(&book).unwrap();
        assert!(!back.changed() && back.changes.is_empty());
    }
}

#[test]
fn an_article_does_not_need_them() {
    let file = book().manuscript().unwrap().export(Format::Jats).unwrap();
    let xml = String::from_utf8_lossy(&file.bytes);
    assert!(!xml.contains("\\Var") && !xml.contains("\\abs"), "{xml}");
    assert!(file.diagnostics.iter().all(|d| d.code != "mathTexOnly"), "{:?}", file.diagnostics);
}
