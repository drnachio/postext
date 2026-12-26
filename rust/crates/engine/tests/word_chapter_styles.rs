#![cfg(feature = "publication")]
//! Chapters in a chapter style in the editable Word files.
use postext_compress::{ZipEntryInput, unzip, zip};
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::{Value, json};

const TEXT: &str = "Typesetting is the composition of text by means of arranging physical type.";

fn pt(value: f64) -> Value {
    json!({"value": value, "unit": "pt"})
}

fn sources() -> [String; 5] {
    [
        format!("# One\n\n{TEXT}\n\n- A point\n"),
        format!(
            ":::part{{number=\"I\" title=\"Appendices\" style=\"appendix\"}}\n:::\n\n# Two\n\n{TEXT}[^n]\n\n- A point\n\nSome `code`.\n\n# More\n\nWords.\n\n[^n]: A note.\n"
        ),
        format!("# Three\n\n{TEXT}\n"),
        format!(":::part{{number=\"II\" title=\"Back\" page=false}}\n:::\n\n# Four\n\n{TEXT}\n"),
        format!("---\nchapterStyle: appendix\n---\n# Five\n\n{TEXT}\n"),
    ]
}

fn book(styles: Value) -> Document {
    let title = json!({"id": "title", "kind": "text", "content": "{chapterTitle}", "fontSize": pt(9.),
        "placement": {"anchor": {"to": "page", "edge": "top-left"}, "offset": {"x": pt(50.), "y": pt(30.)}}});
    let config = json!({
        "page": {"dpi": 72, "width": pt(400.), "height": pt(600.),
            "margins": {"top": pt(60.), "bottom": pt(60.), "left": pt(50.), "right": pt(50.)}},
        "layout": {"layoutType": "single"},
        "headings": {"levels": [{"level": 1, "numbered": false, "breakBefore": {"enabled": false}}]},
        "bodyText": {"fontSize": pt(10.), "firstLineIndent": pt(0.)},
        "header": {"elements": [title]}, "footer": {"elements": []},
        "chapterStyles": styles,
    });
    let names = ["one", "two", "three", "four", "five"];
    let chapters = names.iter().zip(sources()).map(|(n, text)| Chapter::new(format!("{n}.md"), *n, text)).collect();
    Document::book("Notebook", "en", chapters, config).unwrap()
}

fn appendix() -> Value {
    json!([{"id": "appendix", "name": "Appendix", "config": {
        "page": {"margins": {"left": pt(20.), "right": pt(20.)}},
        "layout": {"layoutType": "double"},
        "bodyText": {"fontSize": pt(8.)},
        "unorderedLists": {"bulletChar": "+"},
    }}])
}

fn export(book: &Document, format: Format) -> Vec<u8> {
    book.manuscript().unwrap().export(format).unwrap().bytes
}

fn part(bytes: &[u8], name: &str) -> String {
    let parts = unzip(bytes, 16 << 20).unwrap();
    String::from_utf8(parts.into_iter().find(|e| e.name == name.as_bytes()).unwrap().data).unwrap()
}

/// The story of a chapter, up to the next one.
fn chapter(story: &str, n: usize) -> &str {
    let names = ["one", "two", "three", "four", "five"];
    let at = |n: usize| {
        names.get(n).and_then(|name| story.find(&format!(r#"w:name="chapter_{name}"#))).unwrap_or(story.len())
    };
    &story[at(n)..at(n + 1)]
}

/// The file with its story changed, and without its map when `bare`.
fn edited(bytes: &[u8], bare: bool, f: impl Fn(String) -> String) -> Vec<u8> {
    let mut entries = unzip(bytes, 16 << 20).unwrap();
    entries.retain(|e| !bare || !e.name.starts_with(b"customXml/"));
    let story = entries.iter_mut().find(|e| e.name == b"word/document.xml").unwrap();
    story.data = f(String::from_utf8(std::mem::take(&mut story.data)).unwrap()).into_bytes();
    zip(&entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect::<Vec<_>>())
}

#[test]
fn a_chapter_has_the_section_and_the_styles_of_its_chapter_style() {
    let bytes = export(&book(appendix()), Format::Docx);
    let story = part(&bytes, "word/document.xml");
    for n in 0..5 {
        let own = chapter(&story, n);
        let section = own.rsplit("<w:sectPr>").next().unwrap();
        // The chapter after the part of the appendix is in it too.
        let dressed = matches!(n, 1 | 2 | 4);
        assert_eq!(own.contains(r#"<w:cols w:num="2""#), dressed, "columns of {n}: {section}");
        assert_eq!(section.contains(r#"w:left="400""#), dressed, "margins of {n}: {section}");
        assert_eq!(own.contains(r#"<w:pStyle w:val="NormalCs1"/>"#), dressed, "styles of {n}");
        assert_eq!(own.contains("Cs1\""), dressed, "styles of {n}");
        // Every paragraph of the chapter names its style.
        if dressed {
            let bare = own.split("<w:p>").skip(1).filter(|p| !p.starts_with("<w:pPr><w:pStyle ")).count();
            assert_eq!(bare, 0, "{own}");
            assert!(!own.contains("<w:p/>"));
        }
    }
    assert!(part(&bytes, "word/footnotes.xml").contains(r#"<w:pStyle w:val="FootnoteTextCs1"/>"#));
}

#[test]
fn only_the_styles_that_differ_are_its_own() {
    let bytes = export(&book(appendix()), Format::Docx);
    let sheet = part(&bytes, "word/styles.xml");
    let style = |id: &str| {
        let xml = sheet.split("<w:style ").find(|s| s.contains(&format!(r#"w:styleId="{id}""#)));
        xml.map(str::to_owned)
    };
    let own = style("NormalCs1").unwrap();
    assert!(own.contains(r#"<w:name w:val="Normal (Appendix)"/>"#) && own.contains(r#"<w:sz w:val="16"/>"#), "{own}");
    assert!(!own.contains("w:default"));
    let heading = style("Heading1Cs1").unwrap();
    assert!(heading.contains(r#"<w:basedOn w:val="NormalCs1"/>"#), "{heading}");
    assert!(heading.contains(r#"<w:next w:val="NormalCs1"/>"#), "{heading}");
    assert_eq!(sheet.matches(r#"w:default="1""#).count(), 1);
    // A character style that says the same is the one of the book.
    assert!(style("FootnoteReferenceCs1").is_none());
    let mut names: Vec<_> =
        sheet.split(r#"<w:name w:val=""#).skip(1).map(|s| s.split('"').next().unwrap().to_lowercase()).collect();
    let all = names.len();
    names.sort();
    names.dedup();
    assert_eq!(names.len(), all);
    roxmltree::Document::parse(&sheet).unwrap();
}

#[test]
fn its_lists_and_running_heads_are_its_own() {
    let bytes = export(&book(appendix()), Format::Docx);
    let story = part(&bytes, "word/document.xml");
    let lists = part(&bytes, "word/numbering.xml");
    let bullet = |n: usize| {
        let id = chapter(&story, n).split(r#"<w:numId w:val=""#).nth(1).unwrap().split('"').next().unwrap();
        let own = lists.split(&format!(r#"<w:num w:numId="{id}"><w:abstractNumId w:val=""#)).nth(1).unwrap();
        let kind = own.split('"').next().unwrap();
        let kind = lists.split(&format!(r#"<w:abstractNum w:abstractNumId="{kind}">"#)).nth(1).unwrap();
        kind.split(r#"<w:lvlText w:val=""#).nth(1).unwrap().split('"').next().unwrap().to_owned()
    };
    assert_eq!((bullet(0).as_str(), bullet(1).as_str()), ("•", "+"));
    // Word finds the title of a page by the name of its style.
    let small = json!([{"id": "appendix", "name": "Appendix", "config": {"bodyText": {"fontSize": pt(8.)}}}]);
    let bytes = export(&book(small), Format::Docx);
    let story = part(&bytes, "word/document.xml");
    let refs = chapter(&story, 1).rsplit("<w:sectPr>").next().unwrap();
    let id = refs.split(r#"<w:headerReference w:type="default" r:id="rIdHdr"#).nth(1).unwrap();
    let head = part(&bytes, &format!("word/header{}.xml", id.split('"').next().unwrap()));
    assert!(head.contains("heading 1 (Appendix)"), "{}", head.split("Ignorable").last().unwrap());
}

#[test]
fn a_chapter_style_that_changes_no_text_adds_no_styles() {
    let two = json!([{"id": "appendix", "config": {"layout": {"layoutType": "double"}}}]);
    let bytes = export(&book(two), Format::Docx);
    assert!(part(&bytes, "word/document.xml").contains(r#"w:num="2""#));
    assert!(!part(&bytes, "word/styles.xml").contains("Cs1"));
    // One that no chapter names leaves the file as it was.
    let without = export(&book(json!([])), Format::Docx);
    let unused = export(&book(json!([{"id": "other", "config": {"bodyText": {"fontSize": pt(8.)}}}])), Format::Docx);
    for name in ["word/document.xml", "word/styles.xml", "word/numbering.xml"] {
        assert_eq!(part(&without, name), part(&unused, name));
    }
    // The manuscript has the design of no chapter style.
    let bytes = export(&book(appendix()), Format::DocxSemantic);
    assert!(!part(&bytes, "word/document.xml").contains(r#"w:num="2""#));
    assert!(!part(&bytes, "word/styles.xml").contains("(Appendix)"));
}

#[test]
fn an_edit_comes_back_to_its_chapter() {
    let book = book(appendix());
    let texts = |d: &Document| (0..5).map(|n| d.chapter(n).unwrap().source.text().into_owned()).collect::<Vec<_>>();
    for format in [Format::Docx, Format::DocxSemantic] {
        let bytes = export(&book, format);
        for bare in [false, true] {
            for (from, to) in [("Typesetting", "Typesetting"), ("Typesetting", "Type setting")] {
                let file = edited(&bytes, bare, |xml| xml.replace(from, to));
                let mut file = WordDocument::open(file).unwrap();
                if bare {
                    file.recover(&book).unwrap().expect("a map");
                }
                let after = file.apply(&book).unwrap();
                assert!(after.diagnostics.is_empty(), "{:?}", after.diagnostics);
                let expected: Vec<_> = sources().iter().map(|s| s.replace(from, to)).collect();
                assert_eq!(texts(&after.document), expected);
            }
        }
    }
}
