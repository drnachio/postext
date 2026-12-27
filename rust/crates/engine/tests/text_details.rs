//! Less common pieces of text read as the original engine reads them, and
//! what the files made of them hold. Their places are in chapter_rules.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::{BlockKind, Chapter, Document, Format, Parser, Snapshot, Source, vdt::LineRole};
use serde_json::{Value, json};

/// The text of every block and the words in bold and in italic.
fn read(markdown: &str, config: Value) -> Vec<(String, String, String)> {
    let parsed = Parser::new().read(0, &Source::new(markdown), &config).unwrap();
    let blocks = parsed.blocks().filter(|b| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_)));
    blocks
        .map(|b| {
            let of = |bold: bool| {
                let runs = b.text.runs().filter(|(s, _)| if bold { s.marks.bold } else { s.marks.italic });
                runs.map(|(_, t)| t).collect::<String>()
            };
            (b.text.value.to_string(), of(true), of(false))
        })
        .collect()
}
fn plain(markdown: &str) -> String {
    read(markdown, json!({})).into_iter().map(|b| b.0).collect::<Vec<_>>().join("|")
}
fn html(view: &Snapshot, format: Format) -> String {
    String::from_utf8(view.export(format).unwrap().bytes).unwrap()
}
fn part(bytes: &[u8], name: &str) -> String {
    let parts = unzip(bytes, 0).unwrap();
    let ends = |n: &[u8]| n.ends_with(name.as_bytes());
    String::from_utf8(parts.into_iter().find(|e| ends(&e.name)).unwrap().data).unwrap()
}
/// Whether the words stand in this order.
fn ordered(text: &str, words: &[&str]) {
    let text = &text[text.find("<body").unwrap()..];
    let at: Vec<_> = words.iter().map(|w| text.find(w).unwrap_or_else(|| panic!("no {w}"))).collect();
    assert!(at.is_sorted(), "{words:?}: {at:?}");
}

#[test]
fn a_backslash_before_a_sign_keeps_it_as_text() {
    assert_eq!(plain("\\\\alpha starts"), "\\\\alpha starts");
    assert_eq!(plain("\\::ref{id=\"x\"} is text"), "::ref{id=\"x\"} is text");
    assert_eq!(plain("a \\:chip[z] b"), "a :chip[z] b");
    assert_eq!(plain("1\\. not an item"), "1. not an item");
    assert_eq!(read("a \\\\*b* c", json!({}))[0], ("a \\b c".into(), "".into(), "b".into()));
    // Two of them divide a title before they escape anything.
    assert_eq!(plain("# 1\\\\. Two"), "1\u{2028}. Two");
}

#[test]
fn the_low_lines_of_an_address_are_part_of_it() {
    let address = "https://e.org/_x_y_";
    assert_eq!(
        read(&format!("see *{address}* now"), json!({}))[0],
        (format!("see {address} now"), "".into(), address.into())
    );
    assert_eq!(read("*a__b__c*", json!({}))[0], ("a__b__c".into(), "".into(), "a__b__c".into()));
    assert_eq!(plain("https://e.org/a_b_c_d"), "https://e.org/a_b_c_d");
}

#[test]
fn an_entry_of_the_index_prints_the_marks_that_are_no_text() {
    let words = ":index[outer :index[inner] text]{term=o} :index[see :ref{id=\"t\"} x] :index[$a$ b]\n\n:::index\n";
    let view = pages::view(words, json!({}), &[]);
    let lines = view.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter());
    let lines: Vec<_> = lines.map(|l| l.line.accessible_text().into_owned()).collect();
    for entry in ["outer :index[inner,", "see :ref{id=\"t\"} x,", "$a$ b,"] {
        assert!(lines.iter().any(|l| l.starts_with(entry)), "no {entry} in {lines:?}");
    }
    // Word gets the same words, with the signs of its fields escaped.
    let book = Document::book("Book", "en", vec![Chapter::new("one.md", "", words)], json!({})).unwrap();
    let story = part(&book.manuscript().unwrap().export(Format::Docx).unwrap().bytes, "word/document.xml");
    assert!(story.contains(r"see \:ref{id=\&quot;t\&quot;} x"), "{story}");
    assert!(story.contains("$a$ b") && !story.contains(['\u{2063}', '\u{fffc}']));
    assert!(!story.contains("Symbols"));
}

#[test]
fn a_verse_keeps_its_spaces_when_asked() {
    let lines = |attrs: &str| {
        let view = pages::view(&format!(":::verse{attrs}\none  two   three\n  a   b\n:::\n"), json!({}), &[]);
        view.pages()
            .flat_map(|p| p.fragments.iter())
            .flat_map(|f| f.lines.iter())
            .map(|l| l.line.runs.last().map_or(0., |r| r.start + r.advance))
            .collect::<Vec<_>>()
    };
    let (kept, plain) = (lines("{keepSpaces}"), lines(""));
    assert_eq!(kept.len(), plain.len());
    assert!(kept[0] > plain[0] + 5., "{kept:?} {plain:?}");
}

#[test]
fn formulas_turned_off_are_text_in_a_table_too() {
    let view = pages::view("| $x^2$ | b |\n| --- | --- |\n| c $a$ | d |\n", json!({"math": {"enabled": false}}), &[]);
    let lines = view.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter());
    let cells: Vec<_> = lines.filter(|l| matches!(l.role, LineRole::Cell(..))).map(|l| l.text().to_owned()).collect();
    assert_eq!(cells, ["$x^2$", "b", "c $a$", "d"]);
}

const NOTES: &str = "---\ntitle: T\ndate: 0000\n---\n\nFirst[^a] words.\n\n[^a]: Note A.\n\nSecond[^b] words.\n\n[^b]: Note B.\n\nClosing words.\n";

#[test]
fn the_notes_of_a_page_are_read_after_its_text() {
    let view = pages::view(NOTES, json!({}), &[]);
    let order = ["First", "Second", "Closing words", "Note A.", "Note B."];
    ordered(&html(&view, Format::Html), &order);
    ordered(&html(&view, Format::HtmlReflowable), &order);
    ordered(&part(&view.export(Format::EpubFixed).unwrap().bytes, "page-0001.xhtml"), &order);
    ordered(&part(&view.export(Format::Epub).unwrap().bytes, "chapter-001.xhtml"), &order);
}

#[test]
fn a_page_does_not_start_at_a_note_that_goes_on() {
    let long = "Many words of a long note that cannot end on its page. ".repeat(40);
    let more = "Words of the text that go on for a while. ".repeat(30);
    let text = format!("First[^a] words.\n\n[^a]: {long}\n\n{more}\n\nClosing words.\n");
    let view = pages::view(&text, json!({}), &[]);
    assert!(view.page_count() > 1);
    let out = html(&view, Format::HtmlReflowable);
    let body = &out[out.find("<main>").unwrap()..];
    let marks: Vec<_> = (1..=view.page_count()).filter_map(|n| body.find(&format!("id=\"page-{n}\""))).collect();
    assert_eq!(marks.len(), view.page_count());
    assert!(marks.is_sorted(), "{marks:?}");
}

#[test]
fn a_year_that_is_no_year_gives_no_date() {
    for (date, written) in
        [("0000", None), ("0", None), ("44", None), ("2001", Some("2001")), ("2020-05-06", Some("2020-05-06"))]
    {
        let view = pages::view(&format!("---\ntitle: T\ndate: {date}\n---\n\nWords.\n"), json!({}), &[]);
        let opf = part(&view.export(Format::Epub).unwrap().bytes, "content.opf");
        let found = opf.split_once("<dc:date>").map(|(_, rest)| &rest[..rest.find('<').unwrap()]);
        assert_eq!(found, written, "{date}");
    }
}

#[test]
fn a_field_that_begins_with_a_sign_of_yaml_is_text() {
    let read = |fields: &str| {
        let mut parser = Parser::new();
        let chapter = parser.read(0, &Source::new(format!("---\n{fields}\n---\nText.")), &json!({})).unwrap();
        chapter.front.metadata.clone()
    };
    for value in [
        "*Emma* revisited",
        "!Viva México!",
        "@home",
        "`code` it's",
        "%x",
        "- a",
        "-",
        "& co",
        "&co 5",
        "? x",
        "| x",
        "> x",
    ] {
        let found = read(&format!("title: {value} # note\nauthors:\n  - {value}\n  - name: {value}\nlang: es"));
        // The mark of a list in a list is not part of its words.
        let item = if value == "- a" { json!(["a"]) } else { json!(value) };
        if value != "-" {
            assert_eq!(found["authors"], json!([item, {"name": value}]), "{value}");
        }
        assert_eq!((&found["title"], &found["lang"]), (&json!(value), &json!("es")), "{value}");
    }
    // A text of more than one line keeps its own signs.
    let found = read("a: |\n  b: *c\n  @d\nq: \"x\n  y: *z\"\nn: 123456789012345678\nt: '*e*'\nx: *f\n---");
    let long = json!({"a": "b: *c\n@d\n", "q": "x y: *z", "n": 123456789012345680_i64, "t": "*e*", "x": "*f"});
    assert_eq!(found, long);
    assert_eq!(read("title: a: b"), json!({}));
}

#[test]
fn an_ideographic_space_beside_a_caesura_is_kept() {
    let of = |line: &str| plain(&format!(":::verse{{keepSpaces}}\n{line}\n:::\n"));
    assert_eq!(of("字\u{3000}  字"), "字\u{3000}  字");
    assert_eq!(of("a  \u{3000}*b*"), "a  \u{3000}b");
    assert_eq!(of("\u{3000}a  b\u{3000}"), "a  b");
}
