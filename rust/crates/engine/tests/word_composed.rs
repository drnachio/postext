//! Composed pages, comics and right-to-left books in editable Word files.
#![cfg(feature = "publication")]
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::{Value, json};

struct File {
    body: String,
    styles: String,
    settings: String,
}
impl File {
    /// The paragraphs, with "/" for a line break.
    fn lines(&self) -> Vec<String> {
        let tree = roxmltree::Document::parse(&self.body).unwrap();
        let paragraphs = tree.descendants().filter(|n| n.tag_name().name() == "p");
        let words = |p: roxmltree::Node<'_, '_>| -> String {
            let runs = p.descendants().filter(|n| n.is_element());
            runs.filter_map(|n| match n.tag_name().name() {
                "t" => n.text(),
                "br" => Some("/"),
                _ => None,
            })
            .collect()
        };
        paragraphs.map(words).filter(|line| !line.trim().is_empty()).collect()
    }
    fn style(&self, name: &str) -> &str {
        let at = self.styles.find(&format!(r#"w:name w:val="{name}""#)).unwrap_or_else(|| panic!("{}", self.styles));
        let rest = &self.styles[at..];
        &rest[..rest.find("</w:style>").unwrap()]
    }
}
fn book(lang: &str, source: &str, config: Value) -> Document {
    Document::book("Book", lang, vec![Chapter::new("one.md", "First", source)], config).unwrap()
}
/// The formatted file. Both files come back without an edit.
fn file(book: &Document) -> File {
    let read = |format| {
        let file = book.manuscript().unwrap().export(format).unwrap();
        assert!(file.diagnostics.iter().all(|d| d.code != "docxSource"), "{:?}", file.diagnostics);
        let revision = WordDocument::open(file.bytes.clone()).unwrap().apply(book).unwrap();
        assert!(!revision.changed() && revision.diagnostics.is_empty(), "{:?}", revision.changes);
        let parts = postext_compress::unzip(&file.bytes, 16 << 20).unwrap();
        let part = |name: &str| {
            let data = &parts.iter().find(|e| e.name == name.as_bytes()).unwrap().data;
            String::from_utf8(data.clone()).unwrap()
        };
        let body = part("word/document.xml");
        assert!(!body.contains(":::"));
        File { body, styles: part("word/styles.xml"), settings: part("word/settings.xml") }
    };
    read(Format::DocxSemantic);
    read(Format::Docx)
}
fn lesson() -> Value {
    json!({
        "layout": {"layoutType":"single"},
        "calloutStyles": [
            {"id":"note","backgroundEnabled":true,"background":{"hex":"#ddeeff"},"border":{"enabled":false}},
            {"id":"head","extends":"note","background":{"hex":"#114466"}}
        ],
        "headingStyles": [{"id":"pale","color":{"hex":"#ffffff"}}],
        "pageTemplates": [{
            "id":"lesson", "header": false,
            "frames": [
                {"name":"title","takes":"h1","style":"head"},
                {"name":"text"},
                {"name":"tip","style":"note"},
                {"name":"answer","optional":true,"height":{"value":24,"unit":"mm"},
                 "rules":{"every":{"value":8,"unit":"mm"},"color":{"hex":"#556677"}}}
            ],
            "decoration": {"elements": [
                {"kind":"box","id":"ground","placement":{"anchor":{"to":"bleed","edge":"top-left"},"size":{"width":"fill","height":"fill"}},
                 "style":{"backgroundColor":{"hex":"#fff0dd"}}},
                {"kind":"text","id":"kicker","content":"{attr.unit}","placement":{"anchor":{"to":"container","edge":"top-left"}}}
            ]}
        }],
        "header": {"elements":[{"kind":"text","id":"h","content":"Running","align":"left"}]}
    })
}

#[test]
fn a_composed_page_is_a_page_with_its_frames_in_order() {
    let source = "Before.\n\n::::page{template=\"lesson\" unit=\"Unit 4\"}\n# Rivers {style=pale}\n\nText of the page.\n\n:::frame{slot=\"tip\"}\nA tip \\\\\non two lines.\n:::\n::::\n\nAfter.";
    let out = file(&book("en", source, lesson()));
    assert_eq!(out.lines(), ["Before.", "Unit 4", "Rivers", "Text of the page.", "A tip/on two lines.", "After."]);
    for tag in ["ptx:composedPage:lesson", "ptx:frame:tip"] {
        assert!(out.body.contains(tag), "{tag}");
    }
    // The band of the title keeps its pale ink, and the page its colour.
    assert!(out.body.contains(r#"w:fill="114466""#) && out.body.contains(r#"<a:srgbClr val="FFF0DD"/>"#));
    assert!(out.style("Postext Page title lesson 1 pale").contains(r#"<w:color w:val="FFFFFF"/>"#));
    assert!(!out.style("Postext Heading pale 1").contains("FFFFFF"));
    // An empty ruled frame leaves its lines.
    assert_eq!(out.body.matches(r#"w:color="556677""#).count(), 6);
    // The page and the text after it have sections of their own.
    assert_eq!(out.body.matches("<w:sectPr>").count(), 3);
}

#[test]
fn a_panel_is_its_picture_and_its_script() {
    let source = ":::page\n::panel\nmaya: Hello there.\ncaption: Later.\nsfx: Boom\n::panel\nleo: Who is it?\n:::";
    let out = file(&book("en", source, json!({"comics":{"cast":[{"id":"leo","name":"Leonor"}]}})));
    assert_eq!(out.lines(), ["Maya: Hello there.", "Later.", "Boom", "Leonor: Who is it?"]);
}

#[test]
fn sides_are_those_that_word_has_in_a_right_to_left_book() {
    let source = "# عنوان\n\nنص الفقرة.\n\n| أ | ب |\n| --- | --- |\n| ج | د |";
    let config = json!({"bodyText":{"textAlign":"left"},"layout":{"direction":"rtl"}});
    let out = file(&book("ar", source, config));
    // "Left" is where a right-to-left paragraph begins, at the right.
    let normal = out.style("Normal");
    assert!(normal.contains("<w:bidi/>") && normal.contains(r#"<w:jc w:val="left"/>"#), "{normal}");
}

#[test]
fn the_paper_has_its_colour_and_headings_their_look() {
    let config = json!({
        "page": {"backgroundColor":{"hex":"#f6f2e8"}},
        "headings": {"levels":[{"level":2,"textTransform":"uppercase","letterSpacing":{"value":1,"unit":"pt"}}]},
        "headingStyles": [{"id":"quiet","fontSize":{"value":31,"unit":"pt"}}]
    });
    let out = file(&book("en", "## One\n\n# Two {style=quiet}\n\nText.", config));
    assert!(out.body.contains(r#"<w:background w:color="F6F2E8"/><w:body>"#));
    assert!(out.settings.contains("<w:displayBackgroundShape/>"));
    let two = out.style("heading 2");
    assert!(two.contains("<w:caps/>") && two.contains(r#"<w:spacing w:val="20"/>"#), "{two}");
    assert!(out.style("Postext Heading quiet 1").contains(r#"<w:sz w:val="62"/>"#));
    assert!(out.body.contains(r#"<w:pStyle w:val="PostextHeadingquiet1"/>"#), "{}", out.body);
}
