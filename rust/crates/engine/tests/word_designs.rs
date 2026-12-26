//! The designs of headings and parts in editable Word files.
#![cfg(feature = "publication")]
use postext_engine::{Chapter, Document, Format, publication::word::WordDocument};
use serde_json::{Value, json};

struct File {
    body: String,
    styles: String,
    feet: String,
    numbering: String,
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
        let part = |name: &str| -> String {
            let found = parts.iter().filter(|e| e.name.starts_with(name.as_bytes()));
            found.map(|e| String::from_utf8(e.data.clone()).unwrap()).collect()
        };
        let body = part("word/document.xml");
        assert!(!body.contains(":::"));
        File { body, styles: part("word/styles.xml"), feet: part("word/footer"), numbering: part("word/numbering.xml") }
    };
    read(Format::DocxSemantic);
    read(Format::Docx)
}
/// A text element, under another one or at the head of its container.
fn text(id: &str, content: &str, under: Option<&str>) -> Value {
    let anchor =
        under.map_or(json!({"to":"container","edge":"top-left"}), |u| json!({"to":format!("#{u}"),"edge":"below"}));
    json!({"kind":"text","id":id,"content":content,"align":"left","color":{"hex":"#ffffff"},
        "placement":{"anchor":anchor,"size":{"width":"fill"}}})
}
fn colour(id: &str, hex: &str, height: Value) -> Value {
    json!({"kind":"box","id":id,"style":{"backgroundColor":{"hex":hex}},
        "placement":{"anchor":{"to":"bleed","edge":"top-left"},"size":{"width":"fill","height":height}}})
}
/// Headings of the first level that open with a band, and a page of
/// colour for each part.
fn designs() -> Value {
    let mut number = text("number", "PART {partNumber}", None);
    number["fontSize"] = json!({"value":9,"unit":"pt"});
    json!({
        "layout": {"layoutType":"single"},
        "footer": {"elements":[]},
        "colorPalette": [{"id":"band","name":"Band","value":{"hex":"#225588","model":"hex"}}],
        "headings": {"levels":[{"level":1,"advancedDesign":{"enabled":true,"slot":{"elements":[
            colour("ground", "#225588", json!({"to":"#title","edge":"bottom"})),
            text("kicker", "{partTitle}", None),
            text("title", "{titleText}", Some("kicker"))
        ]}}}]},
        "parts": {
            "design": {"elements":[colour("sheet", "#225588", json!("fill")), number, text("name", "{titleText}", Some("number"))]},
            "bodyStyle": {"color":{"hex":"#ffeedd"}}
        }
    })
}
const PARTS: &str = ":::part{number=\"I\" title=\"Tides\"}\nThe sea falls.\n\n1. Curlew\n2. Redshank\n:::\n\n# Mud\n\nText of the chapter.\n\n1. Bill\n\n:::part{number=\"II\" title=\"Reeds\"}\n:::\n\n# Warblers\n\nMore text.";

#[test]
fn a_part_is_a_page_of_colour_with_its_text() {
    let out = file(&book("en", PARTS, designs()));
    let lines = out.lines();
    assert_eq!(lines[..5], ["PART I", "Tides", "The sea falls.", "Curlew", "Redshank"], "{lines:?}");
    // The ground lies behind the text, as wide as the page.
    assert!(out.body.contains(r#"behindDoc="1""#));
    assert!(out.body.contains("ptx:part"));
}

#[test]
fn a_band_at_the_foot_of_a_part_stands_in_the_footer() {
    let mut config = designs();
    let band = json!({"kind":"box","id":"sea","style":{"backgroundColor":{"hex":"#336699"}},
        "placement":{"anchor":{"to":"bleed","edge":"bottom-left"},
            "size":{"width":"fill","height":{"value":30,"unit":"mm"}}}});
    let mut motto = text("motto", "By the water", None);
    motto["placement"]["anchor"] = json!({"to":"container","edge":"bottom-left"});
    motto["placement"]["offset"] = json!({"y":{"value":-2,"unit":"mm"}});
    config["parts"]["design"]["elements"] =
        json!([colour("sheet", "#225588", json!("fill")), band, text("name", "{titleText}", None), motto]);
    let out = file(&book("en", PARTS, config));
    assert!(out.feet.contains("By the water") && out.feet.contains(r#"name="ground 336699""#), "{}", out.feet);
    assert!(!out.body.contains("By the water"));
}

#[test]
fn a_heading_names_the_part_that_it_stands_in() {
    let out = file(&book("en", PARTS, designs()));
    let lines = out.lines();
    let at = |word: &str| lines.iter().position(|l| l == word).unwrap_or_else(|| panic!("{word}: {lines:?}"));
    assert_eq!(lines[at("Mud") - 1], "Tides");
    assert_eq!(lines[at("Warblers") - 1], "Reeds");
    // Both stand on the band.
    assert!(out.body.contains(r#"w:fill="225588""#), "{}", out.body);
}

#[test]
fn numbers_on_a_ground_have_the_ink_of_its_text() {
    let out = file(&book("en", PARTS, designs()));
    // The two of the book, and the ordered one in the ink of the part.
    assert_eq!(out.numbering.matches("<w:abstractNum ").count(), 3);
    assert!(out.numbering.contains(r#"<w:color w:val="FFEEDD"/>"#));
    let used: Vec<_> = out.numbering.split("<w:abstractNumId w:val=\"").skip(1).map(|s| &s[..1]).collect();
    assert_eq!(used, ["2", "1"]);
    assert!(out.body.matches(r#"<w:color w:val="FFEEDD"/>"#).count() >= 3);
}

#[test]
fn the_styles_have_names_of_their_own() {
    let config = json!({
        "colorPalette": [{"id":"band","name":"Band","value":{"hex":"#225588","model":"hex"}}],
        "calloutStyles": [{"id":"note","title":{"color":{"hex":"#225588","paletteId":"band"}}}]
    });
    let source = ":::part{title=\"One\" palette=\"band=#aa0000\"}\n:::\n\n:::callout{type=\"note\" title=\"First\"}\nText.\n:::\n\n:::part{title=\"Two\" palette=\"band=#00aa00\"}\n:::\n\n:::callout{type=\"note\" title=\"Second\"}\nText.\n:::";
    let out = file(&book("en", source, config));
    let names = |key: &str| {
        let mut all: Vec<_> = out.styles.split(key).skip(1).map(|s| s.split('"').next().unwrap()).collect();
        let count = all.len();
        all.sort_unstable();
        all.dedup();
        (count, all.len())
    };
    let (count, own) = names(r#"<w:name w:val=""#);
    assert_eq!(count, own);
    let (count, own) = names(r#" w:styleId=""#);
    assert_eq!(count, own);
}
