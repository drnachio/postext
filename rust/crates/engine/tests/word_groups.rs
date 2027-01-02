//! Scopes, room and small objects of the text in editable Word files.
#![cfg(feature = "publication")]
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::{Value, json};

fn book(source: &str, config: Value) -> Document {
    Document::book("Notebook", "en", vec![Chapter::new("one.md", "First", source)], config).unwrap()
}
fn part(book: &Document, format: Format, name: &str) -> String {
    let out = book.manuscript().unwrap().export(format).unwrap();
    assert!(out.diagnostics.iter().all(|d| d.code != "docxSource"), "{:?}", out.diagnostics);
    // The file comes back without an edit.
    let revision = WordDocument::open(out.bytes.clone()).unwrap().apply(book).unwrap();
    assert!(!revision.changed() && revision.diagnostics.is_empty(), "{:?}", revision.changes);
    let parts = postext_compress::unzip(&out.bytes, 16 << 20).unwrap();
    let data = &parts.iter().find(|e| e.name == name.as_bytes()).unwrap().data;
    roxmltree::Document::parse(std::str::from_utf8(data).unwrap()).unwrap();
    String::from_utf8(data.clone()).unwrap()
}
fn body(book: &Document) -> String {
    part(book, Format::Docx, "word/document.xml")
}
fn at(xml: &str, text: &str) -> usize {
    xml.find(text).unwrap_or_else(|| panic!("no {text}"))
}

#[test]
fn a_passage_takes_its_style_and_shows_no_fence() {
    let book = book(
        "Before.\n\n:::paragraphs{style=\"verso\"}\nA quiet line.\n\n- An item.\n:::\n\nAfter.",
        json!({"paragraphStyles":[{"id":"verso","name":"The verso","textAlign":"center","italic":true,
            "hangingIndent":{"value":10,"unit":"pt"},"indent":{"value":5,"unit":"pt"}}]}),
    );
    let xml = body(&book);
    assert!(!xml.contains(":::"));
    let group = &xml[at(&xml, "ptx:paragraphs:verso")..at(&xml, "After.")];
    assert!(group.contains(r#"<w:pStyle w:val="PostextParaverso"/>"#));
    assert!(group.contains(r#"<w:jc w:val="center"/>"#));
    assert!(group.contains("</w:sdtContent></w:sdt>"));
    let styles = part(&book, Format::Docx, "word/styles.xml");
    let style = &styles[at(&styles, r#"w:styleId="PostextParaverso""#)..];
    let style = &style[..at(style, "</w:style>")];
    assert!(style.contains(r#"<w:ind w:left="300" w:hanging="200"/>"#), "{style}");
    assert!(style.contains("<w:contextualSpacing/>") && style.contains(r#"<w:i w:val="1"/>"#));
}
#[test]
fn room_and_data_are_not_reading_matter() {
    let xml = body(&book(
        "One.\n\n:::space{lines=2}\n\n:::references{format=bibtex}\n@book{a, title={Hidden}}\n:::\n\n:::solution\nSecret.\n:::\n\nTwo.",
        json!({}),
    ));
    assert!(xml.contains("ptx:space") && xml.contains("Two."));
    assert!(!xml.contains("Hidden") && !xml.contains("Secret") && !xml.contains(":::"));
}
#[test]
fn columns_of_a_box_are_a_table_and_those_of_the_text_a_group() {
    let columns = ":::columns{count=2}\nLeft.\n\nRight.\n:::";
    let boxed = body(&book(&format!(":::callout\n{columns}\n:::"), json!({"calloutStyles":[{"id":"a"}]})));
    let group = &boxed[at(&boxed, "ptx:columns")..];
    let (left, right) = (at(group, "Left."), at(group, "Right."));
    assert!(group[left..right].contains("</w:tc><w:tc>"));
    let free = body(&book(columns, json!({})));
    assert!(free.contains("ptx:columns") && !free.contains("<w:tbl>"));
}
#[test]
fn a_part_breaks_the_page_once_and_prints_nothing_without_its_page() {
    let source = ":::part{number=\"I\" title=\"The shore\"}\nIts words.\n:::\n\nAfter.";
    let xml = body(&book(source, json!({"parts":{"page":true}})));
    assert_eq!(xml.matches(r#"<w:pStyle w:val="PostextPart"/>"#).count(), 2);
    assert_eq!(xml.matches(r#"<w:pageBreakBefore w:val="0"/>"#).count(), 1);
    assert!(at(&xml, "The shore") < at(&xml, "Its words."));
    let none = body(&book(source, json!({"parts":{"page":false}})));
    assert!(!none.contains("The shore") && !none.contains("Its words.") && none.contains("After."));
    for (attr, enabled) in [("off", true), ("NO", true), ("0", true), ("true", false)] {
        let text = source.replace("number=", &format!("page={attr} number="));
        let doc = book(&text, json!({"parts":{"page":enabled}}));
        for format in [Format::Docx, Format::DocxSemantic] {
            let xml = part(&doc, format, "word/document.xml");
            assert!(!xml.contains("Its words.") && xml.contains("After."), "{attr} {enabled} {format:?}");
        }
    }
}
#[test]
fn labels_and_samples_are_characters_or_bordered_runs() {
    let chips = json!({"chipStyles":[
        {"id":"key","background":{"hex":"#112233"},"borderRadius":{"value":2,"unit":"pt"}},
        {"id":"round","borderRadius":{"value":2,"unit":"em"},"backgroundEnabled":false}]});
    let source = "A :chip[Esc key]{style=\"key\"}, :chip[B]{style=\"round\"} and :swatch{color=\"#ff0000\"}.";
    let book = book(source, chips);
    let xml = body(&book);
    assert!(xml.contains("\u{a0}Esc\u{a0}key\u{a0}") && xml.contains("Ⓑ"));
    assert!(xml.contains(r#"<w:color w:val="FF0000"/>"#) && xml.contains("■") && !xml.contains("[swatch]"));
    let plain = part(&book, Format::DocxSemantic, "word/document.xml");
    assert!(plain.contains("■") && !plain.contains("FF0000"));
    let styles = part(&book, Format::Docx, "word/styles.xml");
    assert!(styles[at(&styles, "PostextChipkey")..].contains(r#"w:fill="112233""#));
}

#[test]
fn the_tables_of_an_arabic_story_keep_the_first_column_on_the_right() {
    let source = "| First | Next |\n|---|---|\n| One | Two |\n\n:::callout\n:::columns{count=2}\nBefore.\n\nAfter.\n:::\n:::\n\n:::strip{split=\"* | *\"}\n::panel\nANNA: A.\n::panel\nANNA: B.\n:::";
    for direction in ["rtl", "ltr"] {
        let doc = book(source, json!({"direction":direction,"calloutStyles":[{"id":"a"}]}));
        let xml = body(&doc);
        let tree = roxmltree::Document::parse(&xml).unwrap();
        let mut grids = 0;
        for table in tree.descendants().filter(|n| n.tag_name().name() == "tbl") {
            let child = |name: &str| table.children().find(|c| c.tag_name().name() == name).unwrap();
            let columns = child("tblGrid").children().filter(|c| c.tag_name().name() == "gridCol").count();
            if columns > 1 {
                let rtl = child("tblPr").children().any(|c| c.tag_name().name() == "bidiVisual");
                assert_eq!(rtl, direction == "rtl");
                grids += 1;
            }
        }
        assert_eq!(grids, 3);
        for (one, two) in [(">First<", ">Next<"), (">Before.<", ">After.<"), (">A.<", ">B.<")] {
            assert!(at(&xml, one) < at(&xml, two));
        }
    }
}

#[test]
fn label_tabs_mirror_left_and_right_with_the_box_in_an_arabic_story() {
    let source = ":::callout{type=\"b\" label=\"نص\"}\nهذا نص عربي داخل الإطار.\n:::";
    for (side, start) in [("left", true), ("start", true), ("right", false), ("end", false)] {
        let config = json!({"direction":"rtl","calloutStyles":[{"id":"b","name":"B","backgroundEnabled":true,
            "label":{"position":format!("top-{side}"),"background":{"hex":"#aa0000","model":"hex"},"inset":{"value":4,"unit":"mm"}}}]});
        let xml = body(&book(source, config));
        let tag = &xml[..at(&xml, ">نص<")];
        let label = &tag[tag.rfind("<w:p>").unwrap()..];
        let edge = if start { "left" } else { "right" };
        assert!(label.contains(&format!("w:{edge}=\"227\"")), "{side}: {label}");
    }
}
