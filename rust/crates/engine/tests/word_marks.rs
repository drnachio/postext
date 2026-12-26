//! Highlights, named styles and the marks of East Asian text in editable
//! Word files.
#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, unzip, zip};
use postext_engine::{Chapter, Document, Format, Publication, publication::word::WordDocument};
use serde_json::{Value, json};

fn book(source: &str, locale: &str, config: Value) -> Document {
    Document::book("Book", locale, vec![Chapter::new("one.md", "First", source)], config).unwrap()
}
fn part(file: &Publication, name: &str) -> String {
    let parts = unzip(&file.bytes, 16 << 20).unwrap();
    String::from_utf8(parts.into_iter().find(|e| e.name == name.as_bytes()).unwrap().data).unwrap()
}
/// The story and the styles of a file that comes back without an edit.
fn file(book: &Document, format: Format) -> (Publication, String, String) {
    let file = book.manuscript().unwrap().export(format).unwrap();
    let revision = WordDocument::open(file.bytes.clone()).unwrap().apply(book).unwrap();
    assert!(!revision.changed() && revision.diagnostics.is_empty(), "{:?}", revision.changes);
    let (story, styles) = (part(&file, "word/document.xml"), part(&file, "word/styles.xml"));
    (file, story, styles)
}
/// The properties of the run with these words.
fn run<'a>(story: &'a str, words: &str) -> &'a str {
    let end = story.find(&format!(">{words}</w:t>")).unwrap_or_else(|| panic!("no {words} in {story}"));
    let run = &story[story[..end].rfind("<w:r>").unwrap()..end];
    run.strip_prefix("<w:r><w:rPr>").map_or("", |r| r.split("</w:rPr>").next().unwrap())
}
fn style<'a>(styles: &'a str, id: &str) -> &'a str {
    let rest = styles.split_once(&format!(r#"w:styleId="{id}""#)).unwrap_or_else(|| panic!("no {id}")).1;
    let rest = &rest[..rest.find("</w:style>").unwrap()];
    rest.split_once("<w:rPr>").map_or("", |(_, r)| r.trim_end_matches("</w:rPr>"))
}
fn edited(book: &Document, file: &Publication, from: &str, to: &str) -> String {
    let mut entries = unzip(&file.bytes, 16 << 20).unwrap();
    for e in entries.iter_mut().filter(|e| e.name == b"word/document.xml") {
        let xml = String::from_utf8(std::mem::take(&mut e.data)).unwrap();
        assert!(xml.contains(from), "no {from}");
        e.data = xml.replacen(from, to, 1).into_bytes();
    }
    let entries: Vec<_> = entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect();
    let revision = WordDocument::open(zip(&entries)).unwrap().apply(book).unwrap();
    revision.document.chapter(0).unwrap().source.text().into_owned()
}
fn ink(hex: &str) -> Value {
    json!({"hex": hex, "model": "hex"})
}
fn shade(fill: &str) -> String {
    format!(r#"<w:shd w:val="clear" w:color="auto" w:fill="{fill}"/>"#)
}

const MARKS: &str = "# A :mark[title]{style=\"soft\"}\n\nThe :mark[first] and **:mark[bold]** and :mark[soft]{style=\"soft\"}, \
    :mark[wavy]{style=\"wave\"}, a [:mark[linked]](https://example.com) one, :mark[tinted]{style=\"tint\"} and \
    :span[styled]{style=\"term\"}.\n";

fn marks() -> Document {
    book(
        MARKS,
        "en",
        json!({
        "markStyles": [
            {"id": "pen", "background": ink("#cce8c8"), "color": ink("#1f1c19"), "line": {"position": "through"}},
            {"id": "soft", "background": ink("#ffee00"), "opacity": 50},
            {"id": "wave", "backgroundEnabled": false, "line": {"style": "wavy", "color": ink("#8a3220")}},
            {"id": "tint", "backgroundEnabled": false, "color": ink("#0000ff")}],
        "characterStyles": [{"id": "term", "name": "Key term", "fontWeight": 700, "textTransform": "uppercase",
            "color": ink("#aa0000"), "mark": "wave"}]}),
    )
}

#[test]
fn each_highlight_has_the_look_of_its_own_style() {
    let doc = marks();
    let (out, story, styles) = file(&doc, Format::Docx);
    let mark = r#"<w:rStyle w:val="PostextMark"/>"#;
    // What another style could not take off is on the runs.
    assert_eq!(style(&styles, "PostextMark"), shade("CCE8C8"));
    let pen = r#"<w:strike/><w:color w:val="1F1C19"/>"#;
    assert_eq!(run(&story, "first"), format!("{mark}{pen}"));
    assert_eq!(run(&story, "bold"), format!(r#"{mark}<w:b/><w:bCs/>{pen}"#));
    for soft in ["title", "soft"] {
        assert_eq!(run(&story, soft), format!("{mark}{}", shade("FFF67F")));
    }
    let wave = r#"<w:u w:val="wave" w:color="8A3220"/>"#;
    assert_eq!(run(&story, "wavy"), format!("{mark}{wave}{}", shade("auto")));
    // The style of the run is that of the link.
    assert_eq!(run(&story, "linked"), format!(r#"<w:rStyle w:val="Hyperlink"/>{pen}{}"#, shade("CCE8C8")));
    assert_eq!(run(&story, "styled"), format!(r#"<w:rStyle w:val="PostextCharStyleterm"/>{wave}"#));
    for (from, to) in [("wavy", "wavier"), ("linked", "joined"), ("styled", "named")] {
        let wanted = MARKS.replace(&format!("[{from}]"), &format!("[{to}]"));
        assert_eq!(edited(&doc, &out, &format!(">{from}<"), &format!(">{to}<")), wanted);
    }
}

#[test]
fn a_plain_file_keeps_the_marks_without_their_colours() {
    let doc = marks();
    let (out, story, styles) = file(&doc, Format::DocxSemantic);
    let mark = r#"<w:rStyle w:val="PostextMark"/>"#;
    assert_eq!(style(&styles, "PostextMark"), shade("D9D9D9"));
    assert_eq!(run(&story, "first"), format!("{mark}<w:strike/>"));
    assert_eq!(run(&story, "soft"), mark);
    assert_eq!(run(&story, "tinted"), mark);
    let wave = r#"<w:u w:val="wave"/>"#;
    assert_eq!(run(&story, "wavy"), format!("{mark}{wave}{}", shade("auto")));
    assert_eq!(run(&story, "styled"), format!(r#"<w:rStyle w:val="PostextCharStyleterm"/>{wave}"#));
    assert!(styles.contains(r#"<w:name w:val="Postext Style: Key term"/>"#));
    assert_eq!(style(&styles, "PostextCharStyleterm"), "<w:b/><w:bCs/>");
    let wanted = MARKS.replace("[styled]", "[named]");
    assert_eq!(edited(&doc, &out, ">styled<", ">named<"), wanted);
}

#[test]
fn marks_beside_characters_are_those_of_word_in_both_files() {
    let source = ":dots[強調]と:dots[丸]{style=\"circle\"}と:dots[点]{style=\"dot\" pos=\"under\"}と\
        :sideline[傍線]{style=\"double\"}と:name[山田]と:book[書名]と:ruby[漢字]{rt=\"かんじ\"}です。\n";
    let config = json!({"cjk": {"region": "japan", "annotationColor": ink("#b3261e"), "bookTitleMark": "wavy"},
        "bodyText": {"fontSize": {"value": 9, "unit": "pt"}}});
    let doc = book(source, "ja", config);
    for (format, color, sizes) in
        [(Format::Docx, r#" w:color="B3261E""#, (9, 18)), (Format::DocxSemantic, "", (11, 22))]
    {
        let (out, story, _) = file(&doc, format);
        for (words, shape) in [("強調", "comma"), ("丸", "circle"), ("点", "underDot")] {
            assert_eq!(run(&story, words), format!(r#"<w:em w:val="{shape}"/>"#));
        }
        for (words, line) in [("傍線", "double"), ("山田", "single"), ("書名", "wave")] {
            assert_eq!(run(&story, words), format!(r#"<w:u w:val="{line}"{color}/>"#));
        }
        // A reading of three characters fits over two of twice its size.
        let (small, base) = sizes;
        assert!(story.contains(&format!(
            r#"<w:rubyAlign w:val="distributeSpace"/><w:hps w:val="{small}"/><w:hpsRaise w:val="{base}"/><w:hpsBaseText w:val="{base}"/>"#
        )));
        let reading = run(&story, "かんじ");
        assert!(reading.ends_with(&format!(r#"<w:sz w:val="{small}"/><w:szCs w:val="{small}"/>"#)), "{reading}");
        assert_eq!(reading.contains(r#"<w:color w:val="B3261E"/>"#), !color.is_empty());
        assert_eq!(edited(&doc, &out, ">傍線<", ">傍点<"), source.replace("傍線", "傍点"));
    }
}

#[test]
fn a_clear_band_is_none_and_a_fixed_reading_has_one_size() {
    let pt = |n: f64| json!({"value": n, "unit": "pt"});
    let source =
        "# 見出し:ruby[漢]{rt=\"かん\"}\n\n:mark[透明]と[:mark[鎖]](https://example.com)と:ruby[字]{rt=\"じ\"}。\n";
    let config = json!({"markStyles": [{"id": "a", "opacity": 0}, {"id": "b"}], "bodyText": {"fontSize": pt(10.)},
        "cjk": {"region": "japan", "ruby": {"fontSize": pt(4.)}}});
    let (_, story, styles) = file(&book(source, "ja", config), Format::Docx);
    assert_eq!(style(&styles, "PostextMark"), "");
    assert_eq!(run(&story, "透明"), r#"<w:rStyle w:val="PostextMark"/>"#);
    assert_eq!(run(&story, "鎖"), r#"<w:rStyle w:val="Hyperlink"/>"#);
    assert_eq!(story.matches(r#"<w:hps w:val="8"/>"#).count(), 2, "{story}");
}
