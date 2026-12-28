//! Braille of whole books beside that of 1.x: blank lines, references,
//! citations and numbers.
#![cfg(feature = "publication")]

use postext_engine::{Chapter, Document, publication::braille::ascii};
use serde_json::{Value, json};

fn pages(source: &str, config: Value) -> Vec<Vec<String>> {
    let book = Document::book("Book", "en", vec![Chapter::new("a.md", "", source)], config).unwrap();
    let edition = book.manuscript().unwrap().braille(&Default::default()).unwrap();
    // The first page has the title. The last line of each one has its number.
    let page = |p: &Vec<String>| p[..p.len() - 1].iter().map(|l| ascii(l)).collect();
    edition.pages[1..].iter().map(page).collect()
}
fn text(source: &str, config: Value) -> String {
    pages(source, config).concat().join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn text_without_cells_leaves_a_blank_line() {
    // A paragraph is indented, so its empty line counts at the top too.
    let page = pages("字。\n\nOne\n\n字\n\n字\n\nTwo", json!({})).remove(0);
    let written = page.iter().rposition(|l| !l.is_empty()).unwrap();
    assert_eq!(page[..=written], ["", "  ,ONE", "", "", "  ,TWO"]);
    // A heading of the first level is centred, and without cells it is not set.
    let page = pages("# 字\n\nOne", json!({})).remove(0);
    assert_eq!(page[0], "  ,ONE");
}

#[test]
fn a_title_without_cells_keeps_its_place_over_the_author() {
    let source = "---\ntitle: 字\nauthor: Ann\n---\n\nOne";
    let book = Document::book("Book", "en", vec![Chapter::new("a.md", "", source)], json!({})).unwrap();
    let edition = book.manuscript().unwrap().braille(&Default::default()).unwrap();
    let rows: Vec<_> = edition.pages[0][..4].iter().map(|l| ascii(l).trim().to_owned()).collect();
    assert_eq!(rows, ["", "", ",ANN", ""]);
}

#[test]
fn a_reference_reads_as_in_print_and_never_names_a_print_page() {
    let source = "# One {#one}\n\n## Two {#two}\n\nSee :ref{id=\"two\"}, :ref{id=\"two\" style=number}, \
        :ref{id=\"two\" style=title}, :ref{id=\"two\" style=page} and :ref{id=\"one\" text=\"here\"}.";
    let config = json!({"headings":{"levels":[{"level":1,"numberingTemplate":"{1}"},
        {"level":2,"numberingTemplate":"{1}.{2}"}]}});
    let out = text(source, config);
    assert!(out.ends_with(",SEE SECTION #A4A1 #A4A1 ,TWO1 ,TWO AND HERE4"), "{out}");
}

#[test]
fn a_citation_in_a_cell_stands_as_written() {
    let source = "---\nbibliography: refs.bib\n---\n\n| A | B |\n|---|---|\n| @ann2020 | [@bob] |";
    let out = text(source, json!({}));
    assert!(out.contains("@AANN#BJBJ ,B3 .<@ABOB.>"), "{out}");
}

#[test]
fn a_heading_keeps_its_citation_and_a_note_after_a_key_is_no_locator() {
    let out = text("# See @ann [@bob]\n\nBy @ann [^1] or @ann [] here.\n\n[^1]: Note", json!({}));
    assert!(out.contains(",SEE @AANN .<@ABOB.>"), "{out}");
    assert!(out.contains(",BY @AANN \"<#A\"> OR @AANN .<.> HERE4"), "{out}");
    assert!(out.contains("\"<#A\"> ,NOTE"), "{out}");
}

#[test]
fn a_reading_begins_at_the_brace_next_to_its_characters() {
    let out = text("a {b=\"{漢|x}\" c", json!({}));
    assert!(!out.contains("X"), "{out}");
}
