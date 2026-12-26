#![cfg(feature = "publication")]
//! Running heads and feet of the editable Word file.
use postext_engine::{Document, Format};
use serde_json::{Value, json};

struct File(Vec<u8>);

impl File {
    fn new(config: Value, source: &str) -> Self {
        let mut base = json!({
            "page": {"dpi": 72, "width": {"value": 400, "unit": "pt"}, "height": {"value": 600, "unit": "pt"},
                "margins": {"top": {"value": 60, "unit": "pt"}, "bottom": {"value": 60, "unit": "pt"},
                    "left": {"value": 50, "unit": "pt"}, "right": {"value": 50, "unit": "pt"}}},
            "layout": {"layoutType": "single"},
            "header": {"elements": []}, "footer": {"elements": []},
        });
        for (key, value) in config.as_object().unwrap() {
            base[key] = value.clone();
        }
        let doc = Document::markdown(source).with_config(base).unwrap();
        Self(doc.manuscript().unwrap().export(Format::Docx).unwrap().bytes)
    }

    fn part(&self, name: &str) -> String {
        let name = format!("word/{name}");
        let parts = postext_compress::unzip(&self.0, 16 << 20).unwrap();
        String::from_utf8(parts.into_iter().find(|e| e.name == name.as_bytes()).unwrap().data).unwrap()
    }

    /// The part that a section of the story leads to.
    fn band(&self, section: usize, kind: &str, page: &str) -> String {
        let story = self.part("document.xml");
        let own = story.split("<w:sectPr>").nth(section + 1).unwrap().split("</w:sectPr>").next().unwrap();
        let from = format!(r#"<w:{kind}Reference w:type="{page}" r:id="rId"#);
        let id = own.split(&from).nth(1).unwrap_or_else(|| panic!("no {page} {kind} in {own}")).split('"').next();
        let number: String = id.unwrap().chars().filter(char::is_ascii_digit).collect();
        self.part(&format!("{kind}{number}.xml"))
    }

    fn section(&self, section: usize) -> String {
        let story = self.part("document.xml");
        story.split("<w:sectPr>").nth(section + 1).unwrap().split("</w:sectPr>").next().unwrap().to_owned()
    }
}

/// The words of a part, with a bar at each tab stop and a slash between
/// paragraphs.
fn words(xml: &str) -> String {
    let mut out = String::new();
    for (i, p) in xml.split("<w:p>").skip(1).enumerate() {
        out.push_str(if i > 0 { "/" } else { "" });
        for piece in p.split('<') {
            match piece.split_once('>') {
                Some((tag, text)) if tag.starts_with("w:t ") => out.push_str(text),
                Some(("w:tab/", _)) => out.push('|'),
                Some((tag, text)) if tag.starts_with("w:instrText") => out.push_str(&format!("[{}]", text.trim())),
                _ => {}
            }
        }
    }
    out.replace("]1", "]")
}

fn text(id: &str, content: &str, edge: &str, x: f64, y: f64) -> Value {
    json!({"id": id, "kind": "text", "content": content, "fontSize": {"value": 9, "unit": "pt"},
        "placement": {"anchor": {"to": "page", "edge": edge},
            "offset": {"x": {"value": x, "unit": "pt"}, "y": {"value": y, "unit": "pt"}}}})
}

fn with(mut element: Value, more: Value) -> Value {
    for (key, value) in more.as_object().unwrap() {
        element[key] = value.clone();
    }
    element
}

#[test]
fn each_text_is_held_where_the_design_puts_it() {
    let head = json!({"elements": [
        text("folio", "{pageNumber}", "top-right", -50., 20.),
        text("book", "Dawn", "top", 0., 20.),
        text("part", "One", "top-left", 50., 20.),
    ]});
    let foot = json!({"elements": [text("total", "{pageNumber}/{totalPages}", "bottom-right", -40., -20.)]});
    let file = File::new(json!({"header": head, "footer": foot}), "Text.");
    let xml = file.band(0, "header", "default");
    assert_eq!(words(&xml), "One|Dawn|[PAGE]");
    assert!(xml.contains(r#"<w:tab w:val="center" w:pos="3000"/><w:tab w:val="right" w:pos="6000"/>"#), "{xml}");
    assert!(xml.contains(r#"<w:jc w:val="left"/>"#));
    let xml = file.band(0, "footer", "default");
    assert_eq!(words(&xml), "[PAGE]/[NUMPAGES]");
    // Ten points beyond the text, in the margin.
    assert!(xml.contains(r#"w:right="-200""#) && xml.contains(r#"<w:jc w:val="right"/>"#), "{xml}");
    let page = file.section(0);
    assert!(page.contains(r#"w:header="400" w:footer="400""#), "{page}");
}

#[test]
fn texts_hung_from_each_other_stay_together_and_lines_keep_apart() {
    let beside = json!({"placement": {"anchor": {"to": "#folio", "edge": "left-of"},
        "offset": {"x": {"value": -9, "unit": "pt"}}}});
    let head = json!({"elements": [
        text("folio", "{pageNumber}", "top-right", -50., 20.),
        with(text("title", "Dawn", "top", 0., 0.), beside),
        text("second", "Below", "top-left", 50., 38.),
        {"id": "rule", "kind": "rule", "thickness": {"value": 1, "unit": "pt"}, "color": {"hex": "#112233"},
            "placement": {"anchor": {"to": "page", "edge": "top-left"},
                "offset": {"x": {"value": 50, "unit": "pt"}, "y": {"value": 52, "unit": "pt"}},
                "size": {"width": {"value": 300, "unit": "pt"}}}},
    ]});
    let file = File::new(json!({"header": head}), "Text.");
    let xml = file.band(0, "header", "default");
    assert_eq!(words(&xml), "Dawn\u{2003}[PAGE]/Below");
    assert_eq!(xml.matches("<w:tabs>").count(), 0);
    let lines: Vec<_> = xml.split("<w:p>").collect();
    assert!(lines[1].contains(r#"<w:jc w:val="right"/>"#) && !lines[1].contains("pBdr"));
    assert!(lines[2].contains(r#"<w:pBdr><w:bottom w:val="single" w:sz="8""#), "{}", lines[2]);
    assert!(lines[2].contains(r#"w:color="112233""#));
}

#[test]
fn facing_pages_and_openers_have_their_own() {
    let head = json!({"elements": [
        with(text("odd", "Recto {pageNumber}", "top-right", -50., 20.), json!({"parity": "odd", "pages": "body"})),
        with(text("even", "{pageNumber} Verso", "top-left", 50., 20.), json!({"parity": "even", "pages": "body"})),
    ]});
    let foot = json!({"elements": [with(text("f", "{pageNumber}", "bottom", 0., -20.), json!({"pages": "opener"}))]});
    let config = json!({"header": head, "footer": foot,
        "headings": {"levels": [{"level": 1, "breakBefore": {"enabled": true}}]}});
    let file = File::new(config, "# One\n\nText.");
    assert_eq!(words(&file.band(0, "header", "default")), "Recto [PAGE]");
    assert_eq!(words(&file.band(0, "header", "even")), "[PAGE] Verso");
    assert_eq!(words(&file.band(0, "header", "first")), "");
    let foot = file.band(0, "footer", "first");
    assert_eq!(words(&foot), "[PAGE]");
    assert!(foot.contains(r#"<w:jc w:val="center"/>"#));
    assert_eq!(words(&file.band(0, "footer", "default")), "");
    assert!(file.part("settings.xml").contains("evenAndOddHeaders"));
}

#[test]
fn a_named_section_brings_its_own_heads_and_a_part_its_name() {
    let style =
        json!([{"id": "back", "name": "Back", "header": {"elements": [text("own", "Back matter", "top", 0., 20.)]}}]);
    let head = json!({"elements": [text("part", "{partNumber} · {partTitle}", "top", 0., 20.)]});
    let config = json!({"header": head, "headingStyles": style,
        "headings": {"levels": [{"level": 1, "breakBefore": {"enabled": true}}]}});
    let source = ":::part{number=\"II\" title=\"The Sea\"}\n:::\n\n# One\n\nText.\n\n# Notes {style=\"back\"}\n\nEnd.";
    let file = File::new(config, source);
    let story = file.part("document.xml");
    let count = story.matches("<w:sectPr>").count();
    assert_eq!(words(&file.band(count - 1, "header", "default")), "Back matter");
    assert_eq!(words(&file.band(count - 2, "header", "default")), "II · The Sea");
}

#[test]
fn what_stands_outside_the_lines_is_placed_on_the_page() {
    let head = json!({"elements": [
        with(text("note", "Do not write here", "top-left", 5., 200.), json!({"align": "center",
            "placement": {"anchor": {"to": "page", "edge": "top-left"},
                "offset": {"x": {"value": 5, "unit": "pt"}, "y": {"value": 200, "unit": "pt"}},
                "size": {"width": {"value": 40, "unit": "pt"}}}})),
        {"id": "margin", "kind": "rule", "direction": "vertical", "thickness": {"value": 1, "unit": "pt"},
            "color": {"hex": "#FF0000"},
            "placement": {"anchor": {"to": "page", "edge": "top-left"},
                "offset": {"x": {"value": 45, "unit": "pt"}, "y": {"value": 60, "unit": "pt"}},
                "size": {"height": {"value": 480, "unit": "pt"}}}},
    ]});
    let file = File::new(json!({"header": head}), "Text.");
    let xml = file.band(0, "header", "default");
    let frame = r#"<w:framePr w:w="800" w:wrap="around" w:vAnchor="page" w:hAnchor="page" w:x="100" w:y="4000"/>"#;
    assert!(xml.contains(frame), "{xml}");
    assert!(xml.contains(r#"behindDoc="1""#) && xml.contains(r#"cy="6096000""#), "{xml}");
    assert!(xml.contains(r#"<wp:posOffset>571500</wp:posOffset>"#), "{xml}");
}

#[test]
fn an_arabic_book_keeps_the_sides_of_the_page() {
    let head = json!({"elements": [
        text("folio", "{pageNumber}", "top-left", 50., 20.),
        text("title", "ديوان", "top-right", -50., 20.),
    ]});
    let file = File::new(json!({"header": head, "direction": "rtl", "locale": "ar"}), "نص.");
    let xml = file.band(0, "header", "default");
    assert_eq!(words(&xml), "[PAGE]|ديوان");
    assert!(xml.contains(r#"<w:bidi w:val="0"/>"#) && xml.contains("<w:rtl/>"), "{xml}");
    assert!(xml.contains(r#"<w:tab w:val="right" w:pos="6000"/>"#), "{xml}");
}
