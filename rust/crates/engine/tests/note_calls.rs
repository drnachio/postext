//! The call of a note reads as a call only in the running text. A cell, a
//! caption, a title and the words of a design keep what the author wrote, and
//! no mark of the engine reaches a page or a file.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::{Format, Inline, Parser, Snapshot};
use serde_json::{Value, json};

const NOTES: &str = "\n\nThe last call.[^z]\n\n[^n]: The first note.\n\n[^z]: The last note.\n";

fn markup(kind: &str) -> Value {
    let zero = pages::px(0.);
    json!({"id":"t","kind":"text","inlineMarks":true,"content":format!("{kind}[^n] words"),"fontFamily":"EB Garamond",
        "fontSize":pages::px(12.),"placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":zero,"y":zero}}})
}

fn table() -> Value {
    json!({"id":"t1","typeId":"table","kind":"table","createdAt":0,"updatedAt":0,"caption":"Cap[^n] here","note":"Under[^z] it",
        "table":{"model":{"columnCount":2,"headerRowCount":1,"rows":[[{"content":"Head[^n]"},{"content":"Two"}],
            [{"content":"cell[^n]\nrow[^z]"},{"content":"*em*[^n]"}]]}}})
}

/// Every place, with the words that a page shows for it.
fn places() -> Vec<(&'static str, Snapshot, Vec<&'static str>)> {
    let view = |text: &str, config: Value, more: &[Value]| pages::view(&format!("{text}{NOTES}"), config, more);
    let call = "A call.[^n]\n\n";
    vec![
        (
            "cell",
            view(&format!("{call}| Head[^n] | B |\n|---|---|\n| one[^n] | b[^other] |"), json!({}), &[]),
            vec!["Head[^n]", "one[^n]", "b[^other]"],
        ),
        (
            "resource",
            view(&format!("{call}See :ref{{id=\"t1\"}}."), json!({}), &[table()]),
            vec!["Cap[^n] here", "Under[^z] it", "Head[^n]", "cell[^n]", "row[^z]", "em[^n]"],
        ),
        (
            "box",
            view(&format!("{call}:::callout{{title=\"Box[^n] title\"}}\nInside.\n:::"), json!({}), &[]),
            vec!["Box[^n] title"],
        ),
        ("heading", view(&format!("# Bees[^n] fly\n\n{call}"), json!({}), &[]), vec!["Bees[^n] fly"]),
        ("foot", view(call, json!({"footer":{"elements":[markup("Foot")]}}), &[]), vec!["Foot[^n] words"]),
        // The label of a chip ends at the first bracket.
        ("chip", view(&format!("{call}A :chip[Chip[^n]] here."), json!({}), &[]), vec!["Chip[^n"]),
        (
            "label",
            view(
                &format!("{call}:::figure{{resource=\"bee\"}}\n::label[Wing[^n]]{{at=\"20% 30%\"}}\n:::"),
                json!({}),
                &[],
            ),
            vec!["Wing[^n]"],
        ),
    ]
}

/// A mark that the reader leaves in the text for its own use.
fn internal(text: &str) -> Option<char> {
    text.chars().find(|c| ('\u{e000}'..='\u{f8ff}').contains(c))
}

fn texts(name: &str, bytes: Vec<u8>) -> Vec<(String, String)> {
    if !bytes.starts_with(b"PK") {
        return vec![(name.to_owned(), String::from_utf8(bytes).unwrap())];
    }
    let parts = unzip(&bytes, 0).unwrap().into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data));
    let written = |name: &str| [".xhtml", ".xml", ".css", ".opf", ".svg", ".rels"].iter().any(|e| name.ends_with(e));
    parts
        .filter(|(n, _)| written(n))
        .map(|(n, data)| (format!("{name} {n}"), String::from_utf8(data).unwrap()))
        .collect()
}

/// The characters between the tags.
fn words(xml: &str) -> String {
    let mut inside = false;
    let shown = |c: &char| {
        inside = *c == '<' || inside && *c != '>';
        !inside && *c != '>'
    };
    xml.chars().filter(shown).collect()
}

#[test]
fn snippets_keep_a_call_as_written() {
    let config = Value::Null;
    for raw in ["one[^n]", "[^a.b:c]", "x [^é1] y"] {
        for text in [Parser::cell(raw, &config), Parser::snippet(raw, &config)] {
            assert_eq!(text.value.as_ref(), raw);
            assert_eq!(text.original(raw.len().min(4)), Some(raw.len().min(4)));
        }
    }
    // The marks around it are still read, and `^` opens a superscript.
    assert_eq!(Parser::cell("*a*[^n] **b**", &config).value.as_ref(), "a[^n] b");
    for (raw, shown, raised) in
        [("two[^n] and[^z]", "two[n] and[z]", "n] and["), ("*x*[^n] ^2^", "x[^n] 2", "2"), ("a~n ~2~", "a~n 2", "2")]
    {
        let text = Parser::cell(raw, &config);
        assert_eq!(text.value.as_ref(), shown);
        let mark = text.spans.iter().find(|s| matches!(s.role, Inline::Mark(_))).unwrap();
        assert_eq!(&text.value[mark.range.clone()], raised);
    }
}

#[test]
fn every_format_shows_a_call_outside_the_text_as_written() {
    for (place, view, expected) in places() {
        assert!(!view.diagnostics().iter().any(|d| d.code.starts_with("glyphFallback")), "{place}");
        for format in [
            Format::Html,
            Format::HtmlReflowable,
            Format::Epub,
            Format::EpubFixed,
            Format::Docx,
            Format::DocxSemantic,
            Format::DocxFacsimile,
            Format::Bits,
            Format::Idml,
            Format::Pef,
        ] {
            // Of these only the marks are looked for.
            let other = [Format::DocxFacsimile, Format::Bits, Format::Idml, Format::Pef].contains(&format);
            let mut all = String::new();
            for (name, text) in texts(&format!("{place} {format:?}"), view.export(format).unwrap().bytes) {
                assert_eq!(internal(&text), None, "{name}");
                assert!(!text.contains("&#xE1A6;"), "{name}");
                all += &words(&text);
            }
            for shown in &expected {
                // The other files have no running feet, or have them as drawings.
                if !other && (format == Format::Docx || place != "foot") {
                    assert!(all.contains(shown), "{place} {format:?} lacks {shown}: {all}");
                }
            }
        }
    }
}

#[test]
fn the_notes_of_the_text_keep_their_numbers_and_ways_back() {
    for (place, view, _) in places() {
        let notes: Vec<_> = view.pages().flat_map(|p| p.notes().map(|n| n.lines[0].text().to_owned())).collect();
        assert_eq!(notes, ["1\u{2002}The first note.", "2\u{2002}The last note."], "{place}");
        let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap();
        let calls = html.matches("role=\"doc-noteref\"").count();
        let back = html.matches("role=\"doc-backlink\"").count();
        assert_eq!((calls, back), (2, 2), "{place}");
    }
}
