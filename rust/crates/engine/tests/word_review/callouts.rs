//! Historical source-bearing properties from the original builders.
use super::{ChangeStatus, Chapter, Document, Value, WordDocument, alter, json, text, visible};

const TITLE: &[u8] = include_bytes!("../../../../migration/openers/preview/callout-title.docx");
const LABEL: &[u8] = include_bytes!("../../../../migration/openers/preview/callout-label.docx");

fn sample(key: &str) -> Document {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-boxes.json")).unwrap();
    Document::book("Survey", "en", vec![Chapter::new("body.md", "", v[key]["markdown"].as_str().unwrap())], json!({}))
        .unwrap()
}

#[test]
fn original_word_fields_cannot_swallow_the_body_or_another_property() {
    for (name, file, needle, property) in [
        ("title", TITLE, "At the bend", "title"),
        ("label", LABEL, "Plan A", "label"),
        ("label", LABEL, "The coast", "title"),
    ] {
        let doc = sample(name);
        let source = text(&doc);
        assert!(WordDocument::open(file.to_vec()).unwrap().apply(&doc).unwrap().changes.is_empty());
        for (next, raw) in
            [("", Some("")), ("A &quot;bay&quot;", Some("A “bay”")), ("A}B", None), ("New *edge*", Some("New *edge*"))]
        {
            let word = visible(file, |xml| {
                xml.replace(&format!(">{needle}<"), &format!(">{next}<")).replace(">After.<", ">Later.<")
            });
            let rev = word.apply(&doc).unwrap();
            let wanted = raw.unwrap_or(needle);
            assert_eq!(
                text(&rev.document),
                source.replace(needle, wanted).replace("After.", "Later."),
                "{name} {needle} {next} {:?}",
                rev.changes
            );
            let chapter = postext_engine::Parser::new().chapter(&rev.document, 0).unwrap();
            let block = chapter.block(1).unwrap();
            assert_eq!(block.attrs[property], wanted);
            assert_eq!(rev.changes.iter().any(|e| e.reason == Some("callout-syntax")), raw.is_none());
            if raw.is_some() {
                assert!(!word.apply(&rev.document).unwrap().changed());
            }
        }
        let word = visible(file, |xml| xml.replace(&format!(">{needle}<"), ">North<").replace(">After.<", ">Later.<"));
        let moved = doc.replace(0, 0..0, "Local 🦉.\n\n").unwrap();
        assert_eq!(
            text(&word.apply(&moved).unwrap().document),
            text(&moved).replace(needle, "North").replace("After.", "Later.")
        );
        for live in [
            source.replace("callout", "paragraphs"),
            source.replace(&format!("{property}="), "note="),
            source.replace("type=", "style="),
            source.replace(&format!("\"{needle}\""), &format!("'{needle}'")),
        ] {
            let current = doc.replace(0, 0..source.len(), &live).unwrap();
            let r = word.apply(&current).unwrap();
            assert_eq!(text(&r.document), live.replace("After.", "Later."));
            assert!(
                r.changes
                    .iter()
                    .any(|e| e.status == ChangeStatus::Conflict && e.reason == Some("changed-since-export"))
            );
        }
    }
}

#[test]
fn an_unverified_word_property_is_read_only() {
    let data = alter(TITLE, |map| {
        let first = &mut map["fragments"][0];
        assert_eq!(first["role"], "body");
        first["role"] = "callout".into();
    });
    let r = visible(&data, |s| s.replace(">Marée.<", ">Sea.<").replace(">After.<", ">Later.<"))
        .apply(&sample("title"))
        .unwrap();
    assert_eq!(text(&r.document), text(&sample("title")).replace("After.", "Later."));
    assert!(r.changes.iter().any(|e| e.reason == Some("ambiguous-callout-map")));
    assert!(r.diagnostics.iter().any(|d| d.code == "docxAmbiguousCallout"));
}

#[test]
fn original_capitals_preserve_the_unedited_part_of_a_title() {
    const FILE: &[u8] = include_bytes!("../../../../migration/openers/preview/callout-caps.docx");
    let cases: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-tabs.json")).unwrap();
    let source = cases["sharp"]["markdown"].as_str().unwrap();
    let doc = Document::book("Survey", "en", vec![Chapter::new("body.md", "", source)], json!({})).unwrap();
    for (after, expected) in
        [("STRAxE COAST", "Straxe coast"), ("STRAßE BAY", "Straße BAY"), ("NORTH", "NORTH"), ("", "")]
    {
        let word = visible(FILE, |xml| xml.replace("STRAßE COAST", after));
        let result = word.apply(&doc).unwrap();
        assert_eq!(text(&result.document), source.replace("Straße coast", expected));
        assert_eq!(result.changes.len(), 1);
        assert!(matches!(result.changes[0].status, ChangeStatus::Applied));
        let local = source.replace("Straße coast", "Local");
        let live = doc.replace(0, 0..source.len(), &local).unwrap();
        let stale = word.apply(&live).unwrap();
        assert_eq!(text(&stale.document), local);
        assert_eq!(stale.changes[0].reason, Some("changed-since-export"));
    }

    // One unrelated character makes this a different rendering.
    // The remaining capitals can no longer prove source ownership.
    let mixed = alter(FILE, |map| {
        let f = map["fragments"].as_array_mut().unwrap().iter_mut().find(|f| f["role"] == "callout").unwrap();
        f["text"] = json!("STRAßE Xoast");
    });
    let word = visible(&mixed, |xml| xml.replace("STRAßE COAST", "SHORE Xoast"));
    let rejected = word.apply(&doc).unwrap();
    assert_eq!(text(&rejected.document), source);
    assert!(rejected.changes.iter().all(|edit| !matches!(edit.status, ChangeStatus::Applied)));
}
