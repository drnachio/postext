//! Fixed exports before and after the writer recorded direct italic.
use super::{ChangeStatus, Chapter, Document, Value, WordDocument, alter, json, text, visible};

const BOX: &[u8] = include_bytes!("../../../../migration/openers/preview/italic-box.docx");
const LINK: &[u8] = include_bytes!("../../../../migration/openers/preview/italic-link.docx");

fn sample(key: &str) -> Document {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-proofs.json")).unwrap();
    Document::book("Study", "en", vec![Chapter::new("body.md", "", v[key]["markdown"].as_str().unwrap())], json!({}))
        .unwrap()
}

fn run(xml: &str, word: &str, update: impl FnOnce(&str) -> String) -> String {
    let end = xml.find(&format!(">{word}</w:t>")).unwrap();
    let start = xml[..end].rfind("<w:r>").unwrap();
    let props = &xml[start..end];
    assert!(!props.contains("</w:r>"));
    let changed = update(props);
    assert_ne!(changed, props);
    format!("{}{}{}", &xml[..start], changed, &xml[end..])
}

fn markup(xml: &str, word: &str, tag: &str) -> String {
    run(xml, word, |r| r.replace("</w:rPr>", &format!("{tag}</w:rPr>")))
}

#[test]
fn older_upright_emphasis_survives_review_and_unrelated_edits() {
    let original = sample("italicBox");
    let source = text(&original);
    assert!(WordDocument::open(BOX.to_vec()).unwrap().apply(&original).unwrap().changes.is_empty());
    let result =
        visible(BOX, |xml| xml.replace("coast", "shore").replace("After.", "Later.")).apply(&original).unwrap();
    assert_eq!(text(&result.document), source.replace("coast", "shore").replace("After.", "Later."));
    assert_eq!(result.changes.len(), 2);
    assert!(result.changes.iter().all(|e| e.status == ChangeStatus::Applied));
    let clear = visible(BOX, |xml| markup(xml, "Both", r#"<w:i w:val="0"/>"#)).apply(&original).unwrap();
    assert_eq!(text(&clear.document), source.replace("***Both***", "**Both**"));
}

#[test]
fn a_new_map_distinguishes_direct_italic_from_an_inherited_face() {
    let original = sample("italicBox");
    let source = text(&original);
    // Word omitted the direct italic from a word that the export
    // recorded as both bold and italic. The bold must remain.
    let bytes = alter(BOX, |raw| {
        let f = &mut raw["fragments"][1]["formats"][5];
        assert_eq!(f["flags"], "bi");
        f["sourceItalic"] = json!(true);
    });
    let r = WordDocument::open(bytes).unwrap().apply(&original).unwrap();
    assert_eq!(text(&r.document), source.replace("***Both***", "**Both**"));
    let bytes = alter(BOX, |raw| {
        let f = &mut raw["fragments"][1]["formats"][5];
        f["flags"] = json!("b");
        f["sourceItalic"] = json!(true);
    });
    let unchanged = visible(&bytes, |xml| markup(xml, "Both", "<w:i/>")).apply(&original).unwrap();
    assert!(unchanged.changes.is_empty());
}

#[test]
fn a_styled_link_can_inherit_italic_without_adding_stars() {
    let original = sample("link");
    let word = visible(LINK, |xml| {
        run(xml, "the", |r| {
            r.replace(r#"<w:rStyle w:val="PostextFaceS"/>"#, r#"<w:rStyle w:val="Style9"/><w:i/><w:iCs/>"#)
        })
    });
    assert!(word.apply(&original).unwrap().changes.is_empty());
}

#[test]
fn direct_addition_is_distinct_from_a_broken_range() {
    let original = sample("link");
    let source = text(&original);
    for (tag, sign) in [("<w:i/>", "*"), ("<w:b/>", "**")] {
        let word = visible(LINK, |xml| markup(xml, "After.", tag));
        let result = word.apply(&original).unwrap();
        assert_eq!(text(&result.document), source.replace("After.", &format!("{sign}After.{sign}")));
        assert!(word.apply(&result.document).unwrap().changes.iter().all(|c| c.status != ChangeStatus::Applied));
    }
    let bytes = alter(LINK, |raw| raw["fragments"][1]["formats"][0]["end"] = json!(99999));
    assert!(WordDocument::open(bytes).unwrap().apply(&original).is_err());
}
