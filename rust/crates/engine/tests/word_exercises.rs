//! Exercises in editable Word files: what a pupil reads, what a teacher
//! reads, and what comes back from an edit.
#![cfg(feature = "publication")]
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::{Value, json};

fn book(source: &str, config: Value) -> Document {
    Document::book("Workbook", "en", vec![Chapter::new("one.md", "First", source)], config).unwrap()
}
/// The paragraphs of the file. It comes back without an edit.
fn lines(book: &Document) -> Vec<String> {
    let mut out = vec![];
    for format in [Format::DocxSemantic, Format::Docx] {
        let file = book.manuscript().unwrap().export(format).unwrap();
        assert!(file.diagnostics.iter().all(|d| d.code != "docxSource"), "{:?}", file.diagnostics);
        let revision = WordDocument::open(file.bytes.clone()).unwrap().apply(book).unwrap();
        assert!(!revision.changed() && revision.diagnostics.is_empty(), "{:?}", revision.changes);
        let parts = postext_compress::unzip(&file.bytes, 16 << 20).unwrap();
        let data = &parts.iter().find(|e| e.name == b"word/document.xml").unwrap().data;
        let xml = std::str::from_utf8(data).unwrap();
        assert!(!xml.contains(":::"));
        let tree = roxmltree::Document::parse(xml).unwrap();
        out = tree.descendants().filter(|n| n.tag_name().name() == "p").map(words).collect();
    }
    out.retain(|line| !line.trim().is_empty());
    out
}
fn words(p: roxmltree::Node<'_, '_>) -> String {
    let runs = p.descendants().filter(|n| n.is_element());
    runs.filter_map(|n| match n.tag_name().name() {
        "t" => n.text(),
        "tab" if n.parent().is_some_and(|p| p.tag_name().name() == "r") => Some("\t"),
        _ => None,
    })
    .collect()
}
fn teacher() -> Value {
    json!({"exercises":{"edition":"teacher"}})
}

#[test]
fn a_pupil_gets_blanks_and_a_teacher_the_answers() {
    let source = ":::exercise{type=\"gaps\"}\nComplete.\n\nThe sky is [[azure]] and [[was|(is)]] wide.\n\n- A [[violet]] flower.\n\n| Colour | Word |\n| --- | --- |\n| red | [[crimson]] |\n:::";
    let pupil = lines(&book(source, json!({}))).join("\n");
    for answer in ["azure", "violet", "crimson"] {
        assert!(!pupil.contains(answer), "{pupil}");
    }
    assert!(pupil.contains("The sky is ______") && pupil.contains("(was / is) wide."), "{pupil}");
    let own = lines(&book(source, teacher())).join("\n");
    assert!(own.contains("The sky is azure and"), "{own}");
}
#[test]
fn options_and_statements_have_something_to_tick() {
    let source = ":::exercise{type=\"choice\"}\nWhich?\n\n- [ ] One\n- [x] Two\n:::\n\n:::exercise{type=\"truefalse\"}\nTrue?\n\n- [x] Water is wet.\n:::";
    let pupil = lines(&book(source, json!({})));
    assert!(pupil.contains(&"a)\tOne".to_owned()) && pupil.contains(&"b)\tTwo".to_owned()), "{pupil:?}");
    let statement = pupil.iter().find(|l| l.contains("Water is wet.")).unwrap();
    assert_eq!(statement.matches('□').count(), 2, "{statement}");
    let own = lines(&book(source, teacher()));
    assert!(own.iter().any(|l| l.contains("Water is wet.") && l.contains('✓')), "{own:?}");
}
#[test]
fn both_columns_of_a_match_have_a_name_of_their_own() {
    let source = ":::exercise{type=\"match\"}\nJoin.\n\n- Whale -> calf\n- Seal -> pup\n- Turtle -> hatchling\n:::";
    let all = lines(&book(source, json!({"exerciseStyles":[{"id":"exercise","options":{"labels":"none"}}]})));
    assert!(all.iter().any(|l| l.starts_with("1. Whale")) && all.iter().any(|l| l.starts_with("a) ")), "{all:?}");
}
#[test]
fn solutions_print_where_the_book_puts_them() {
    let source = "# One\n\n:::exercise{type=\"gaps\"}\nThe sky is [[azure]].\n\n:::solution\nLook up.\n:::\n:::\n\nAfter.\n\n# Two\n\nEnd.";
    let at = |all: &[String], text: &str| all.iter().position(|l| l.contains(text));
    let none = lines(&book(source, json!({})));
    assert!(at(&none, "azure").is_none() && at(&none, "Look up.").is_none());
    let late = lines(&book(source, json!({"exercises":{"solutions":{"placement":"chapterEnd"}}})));
    let key = at(&late, "azure").unwrap();
    assert!(at(&late, "After.").unwrap() < key && key < at(&late, "End.").unwrap(), "{late:?}");
    assert!(at(&late, "Look up.").is_some());
    let line = source.replace("End.", ":::solutions\n\nEnd.");
    let there = lines(&book(&line, json!({"exercises":{"solutions":{"placement":"directive"}}})));
    assert!(at(&there, "Two").unwrap() < at(&there, "azure").unwrap(), "{there:?}");
}
#[test]
fn puzzles_and_answer_lines_are_tables_and_rules() {
    let source = ":::exercise{type=\"wordsearch\"}\nFind.\n\n- reef\n- tide\n:::\n\n:::exercise{type=\"open\" lines=3}\nWhy?\n:::\n\n:::exercise{type=\"arithmetic\"}\nWork.\n\n- 12 + 30\n:::";
    let book = book(source, json!({}));
    let all = lines(&book);
    assert!(all.iter().filter(|l| l.chars().count() == 1).count() >= 16, "{all:?}");
    assert!(all.contains(&"1. 12 + 30 = ________".to_owned()), "{all:?}");
    let file = book.manuscript().unwrap().export(Format::Docx).unwrap();
    let parts = postext_compress::unzip(&file.bytes, 16 << 20).unwrap();
    let data = &parts.iter().find(|e| e.name == b"word/document.xml").unwrap().data;
    let xml = std::str::from_utf8(data).unwrap();
    assert_eq!(xml.matches("<w:between ").count(), 3);
    assert_eq!(xml.matches("ptx:exercise").count(), 3);
}

#[test]
fn an_exercise_keeps_its_cells_and_only_the_teacher_sees_the_answer() {
    let source = ":::exercise\nFill the column.\n\n| Country | Capital |\n| --- | --- |\n| France | [[Paris]] |\n| Italy | In **[[Rome]]** now |\n\nSpain has [[Madrid]].\n:::";
    for (cfg, shown) in [
        (json!({}), false),
        (teacher(), true),
        (json!({"exercises":{"edition":"teacher","digital":{"keys":"omit"}}}), false),
    ] {
        let doc = book(source, cfg);
        for f in [Format::DocxSemantic, Format::Docx] {
            let file = doc.manuscript().unwrap().export(f).unwrap();
            assert!(file.diagnostics.iter().all(|d| d.code != "docxPipeTable"), "{:?}", file.diagnostics);
            let revision = WordDocument::open(file.bytes.clone()).unwrap().apply(&doc).unwrap();
            assert!(
                revision.changes.is_empty() && revision.diagnostics.is_empty(),
                "{:?} {:?}",
                revision.changes,
                revision.diagnostics
            );
            let parts = postext_compress::unzip(&file.bytes, 16 << 20).unwrap();
            let data = &parts.iter().find(|e| e.name == b"word/document.xml").unwrap().data;
            let tree = roxmltree::Document::parse(std::str::from_utf8(data).unwrap()).unwrap();
            let row =
                tree.descendants().find(|n| n.tag_name().name() == "tr" && words(*n).starts_with("France")).unwrap();
            let cells: Vec<_> = row.children().filter(|n| n.tag_name().name() == "tc").map(words).collect();
            assert_eq!(cells.len(), 2);
            assert_eq!(cells[1].contains("Paris"), shown, "{cells:?}");
            let text = words(tree.root_element());
            assert!(!text.contains("[["), "{text}");
            for answer in ["Paris", "Rome", "Madrid"] {
                assert_eq!(text.contains(answer), shown, "{text}");
            }
            assert!(text.contains("In ") && text.contains(" now"), "{text}");
        }
    }
}

#[test]
fn editing_beside_a_table_gap_keeps_the_markdown_answer() {
    let src = ":::exercise\n| State | Capital |\n| --- | --- |\n| France | In [[Paris]] now. |\n| Italy | In [[Rome]] now. |\n:::";
    let doc = book(src, json!({}));
    for f in [Format::DocxSemantic, Format::Docx] {
        let bytes = doc.manuscript().unwrap().export(f).unwrap().bytes;
        let mut entries = postext_compress::unzip(&bytes, 16 << 20).unwrap();
        let data = &mut entries.iter_mut().find(|e| e.name == b"word/document.xml").unwrap().data;
        let xml = std::str::from_utf8(data).unwrap().replace(">France</w:t>", ">Gaul</w:t>").replacen(
            ">In </w:t>",
            ">Near </w:t>",
            1,
        );
        *data = xml.into_bytes();
        let zip: Vec<_> = entries
            .iter()
            .map(|e| postext_compress::ZipEntryInput {
                name: &e.name,
                data: &e.data,
                level: 0,
                dos_time: 0,
                dos_date: 0,
            })
            .collect();
        let update = WordDocument::open(postext_compress::zip(&zip)).unwrap().apply(&doc).unwrap();
        let expected = src.replace("France", "Gaul").replace("In [[Paris]]", "Near [[Paris]]");
        assert_eq!(update.document.chapter(0).unwrap().source.text(), expected, "{:?}", update.changes);
    }
}
