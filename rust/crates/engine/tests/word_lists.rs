//! Contents, indexes, bibliographies, glossaries and citations set as notes
//! in editable Word files.
#![cfg(all(feature = "publication", feature = "csl"))]
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::{Value, json};

const BIB: &str = "\n\n:::references{format=bibtex}\n@book{a, author={Cole, Les}, title={A useful book}, year=2020, publisher={Example Press}}\n@book{b, author={García, Ana and Tan, Wei}, title={The second book}, year=2019, publisher={Publishing House}}\n:::\n";

fn book(source: &str, config: Value) -> Document {
    Document::book("Notebook", "en", vec![Chapter::new("one.md", "First", source)], config).unwrap()
}
/// A part of the file, which comes back without an edit.
fn part(book: &Document, format: Format, name: &str) -> String {
    let out = book.manuscript().unwrap().export(format).unwrap();
    assert!(out.diagnostics.iter().all(|d| d.code != "docxSource"), "{:?}", out.diagnostics);
    let revision = WordDocument::open(out.bytes.clone()).unwrap().apply(book).unwrap();
    assert!(
        !revision.changed() && revision.diagnostics.is_empty(),
        "{:?} {:?}",
        revision.changes,
        revision.diagnostics
    );
    let parts = postext_compress::unzip(&out.bytes, 16 << 20).unwrap();
    let data = &parts.iter().find(|e| e.name == name.as_bytes()).unwrap().data;
    let tree = std::str::from_utf8(data).unwrap();
    let tree = roxmltree::Document::parse(tree).unwrap();
    // Each field that opens closes, and each link leads to a place.
    let kind = |k: &str| {
        tree.descendants().filter(|n| n.attributes().any(|a| a.name() == "fldCharType" && a.value() == k)).count()
    };
    assert_eq!(kind("begin"), kind("end"));
    let named = |tag: &str, attr: &str| -> Vec<String> {
        let all = tree.descendants().filter(|n| n.tag_name().name() == tag);
        all.filter_map(|n| n.attributes().find(|a| a.name() == attr).map(|a| a.value().to_owned())).collect()
    };
    let places = named("bookmarkStart", "name");
    for link in named("hyperlink", "anchor") {
        assert!(places.contains(&link), "{link} leads nowhere");
    }
    String::from_utf8(data.clone()).unwrap()
}
fn body(book: &Document) -> String {
    part(book, Format::Docx, "word/document.xml")
}
fn from<'a>(xml: &'a str, text: &str) -> &'a str {
    &xml[xml.find(text).unwrap_or_else(|| panic!("no {text} in {xml}"))..]
}
fn sections(xml: &str) -> Vec<&str> {
    xml.split("<w:sectPr").skip(1).map(|s| &s[..s.find("</w:sectPr>").unwrap()]).collect()
}

#[test]
fn contents_are_a_field_whose_rows_lead_to_the_headings() {
    let source = ":::toc{levels=\"1-2\"}\n\n# The shore\n\nText.\n\n## Its *birds*\n\nText.\n\n# The hills\n\nText.";
    let book = book(source, json!({}));
    for format in [Format::Docx, Format::DocxSemantic] {
        let xml = part(&book, format, "word/document.xml");
        let toc = from(&xml, "ptx:toc");
        let toc = &toc[..toc.find("</w:sdtContent>").unwrap()];
        assert!(toc.contains(r#"TOC \o "#) && !toc.contains("fldLock"));
        assert_eq!(toc.matches("PAGEREF _Toc").count(), 3);
        assert_eq!(toc.matches(r#"<w:pStyle w:val="TOC1"/>"#).count(), 2);
        assert_eq!(toc.matches(r#"<w:pStyle w:val="TOC2"/>"#).count(), 1);
        assert!(!xml.contains(":::"));
        let styles = part(&book, format, "word/styles.xml");
        assert!(styles.contains(r#"w:styleId="TOC1""#) && styles.contains(r#"w:styleId="TOC2""#));
    }
}
#[test]
fn an_empty_contents_can_still_be_updated() {
    let xml = body(&book(":::toc\n\nNo heading.", json!({})));
    assert!(from(&xml, "ptx:toc").contains(r#"TOC \o "#));
}
#[test]
fn an_index_is_made_of_marks_that_are_not_seen() {
    let source = "Pears:index{term=\"pears\"} and apples:index{term=\"apples\" sub=\"red\"} grow.\n\n:::index\n";
    let xml = body(&book(source, json!({})));
    let index = xml.find("ptx:index").unwrap();
    assert!(xml[..index].contains(r#"XE &quot;pears&quot;"#) || xml[..index].contains(r#"XE "pears""#));
    assert!(xml[..index].contains("apples:red"));
    let list = &xml[index..];
    assert!(list.contains(" INDEX"));
    assert!(list.find("apples").unwrap() < list.find("pears").unwrap());
    assert!(list.contains(r#"<w:pStyle w:val="Index1"/>"#) && list.contains(r#"<w:pStyle w:val="Index2"/>"#));
}
#[test]
fn a_bibliography_lists_the_works_and_not_their_data() {
    let xml = body(&book(&format!("Read [@a] and [@b].{BIB}"), json!({"citations":{"style":"apa"}})));
    assert!(xml.contains("(Cole, 2020)"));
    let list = from(&xml, "ptx:bibliography");
    assert!(list.contains("References") && list.contains("Example Press") && list.contains("García"));
    assert!(list.contains(r#"<w:pStyle w:val="PostextBibliography"/>"#) && !xml.contains("@book"));
}
#[test]
fn a_style_of_notes_puts_its_citations_at_the_foot() {
    let book = book(&format!("Read this[@a] now.{BIB}"), json!({"citations":{"style":"oscola"}}));
    let xml = body(&book);
    assert_eq!(xml.matches("<w:footnoteReference").count(), 1);
    assert!(!xml.contains("[@a]"));
    let notes = part(&book, Format::Docx, "word/footnotes.xml");
    assert!(notes.contains("A Useful Book"));
}
#[test]
fn a_glossary_lists_the_terms_and_not_their_source() {
    let terms = ":::terms\nkern:\n  term: Kerning\n  description: Space between two letters\n:::";
    let xml = body(&book(&format!("Use :gls{{kern}}.\n\n:::glossary\n\n{terms}"), json!({})));
    let list = from(&xml, "ptx:glossary");
    assert!(list.contains("Kerning") && list.contains("Space between two letters"));
    assert!(!xml.contains("description:") && !xml.contains(":::"));
}
#[test]
fn a_heading_gives_its_section_the_columns_of_its_style() {
    let layout = json!({"layout":{"layoutType":"double"},
        "headingStyles":[{"id":"front","layout":{"layoutType":"single"}}]});
    let book = book("# Contents {style=\"front\"}\n\n:::toc\n\n# The shore\n\nText of the shore.", layout);
    let xml = body(&book);
    let front = &xml[..xml.find("Text of the shore.").unwrap()];
    assert!(sections(front).iter().all(|s| !s.contains(r#"w:num="2""#)), "{front}");
    let whole = sections(&xml);
    assert!(whole.iter().any(|s| s.contains(r#"<w:cols w:num="2""#)));
    // The page numbers stand at the edge of the text and not of a column.
    let size = |s: &str, name: &str| -> i64 {
        let s = &from(s, name)[name.len()..];
        s[..s.find('"').unwrap()].parse().unwrap()
    };
    let width = size(whole[0], "<w:pgSz w:w=\"") - size(whole[0], "w:left=\"") - size(whole[0], "w:right=\"");
    let styles = part(&book, Format::Docx, "word/styles.xml");
    let toc = from(&styles, r#"w:styleId="TOC1""#);
    let edge = from(&toc[..toc.find("</w:tabs>").unwrap()], r#"w:leader="dot""#);
    assert!((size(edge, "w:pos=\"") - width).abs() <= 1, "{edge} {width}");
}
#[test]
fn an_equation_that_word_cannot_set_is_still_a_place() {
    let xml = body(&book(
        "See :ref{id=\"eq-odd\"}.\n\n$$\n\\begin{array}{c|c} a & b \\\\ \\hline \\unknown & d \\end{array} \\label{eq-odd}\n$$\n",
        json!({}),
    ));
    assert!(xml.contains("unknown"));
    assert_eq!(xml.matches("<w:hyperlink ").count(), 1);
}
#[test]
fn a_picture_named_by_its_file_is_placed_with_its_caption() {
    let png = include_bytes!("../../../../packages/postext/src/__tests__/raster/fixtures/src.png");
    let manifest = json!({"name":"Pictures","version":1,"id":"pictures","locale":"en","markdown":"body.md",
        "configVersion":postext_engine::CONFIG_VERSION,"config":{},
        "resources":[{"id":"lamp","typeId":"figure","kind":"bitmap","file":"lamp.png","caption":"A lamp"}]});
    let book = postext_engine::OpenOptions::default()
        .from_parts(
            manifest,
            vec![Chapter::new("body.md", "", "Before.\n\n::resource{id=\"lamp\"}\n\nAfter.")],
            [("lamp.png".into(), std::sync::Arc::from(&png[..]))].into_iter().collect(),
        )
        .unwrap();
    for format in [Format::Docx, Format::DocxSemantic] {
        let xml = part(&book, format, "word/document.xml");
        assert!(xml.contains("<w:drawing>") && xml.contains("A lamp") && !xml.contains("::resource"));
    }
}

#[test]
fn a_mark_on_the_line_after_a_paragraph_is_kept() {
    let source =
        "# One\n\nThe tide:index{term=\"tide\"} turns.\n:index{term=\"Ebb\" see=\"tide\"}\n\nMore.\n\n:::index\n:::";
    let xml = body(&book(source, json!({})));
    let marks: Vec<_> = xml.split(" XE ").skip(1).map(|m| m[..m.find('<').unwrap()].replace("&quot;", "")).collect();
    assert_eq!(marks, ["tide ", "Ebb \\t See tide "]);
}
