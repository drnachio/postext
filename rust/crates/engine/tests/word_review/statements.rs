//! Pre-#2650 facsimiles with repeated first and last caret positions.
use super::{ChangeStatus, Chapter, Document, Value, WordDocument, alter, json, text, visible};

const RUN: &[u8] = include_bytes!("../../../../migration/openers/preview/statement-run.docx");
const LIST: &[u8] = include_bytes!("../../../../migration/openers/preview/statement-runList.docx");
const MARK: &[u8] = include_bytes!("../../../../migration/openers/preview/statement-markEmoji.docx");
const BOTH: &[u8] = include_bytes!("../../../../migration/openers/preview/statement-runProof.docx");

fn sample(key: &str) -> Document {
    let v: Value = serde_json::from_str(include_str!("../../../../migration/openers/word-tabs.json")).unwrap();
    Document::book("Survey", "en", vec![Chapter::new("body.md", "", v[key]["markdown"].as_str().unwrap())], json!({}))
        .unwrap()
}

#[test]
fn old_generated_bookends_are_protected_and_the_body_remains_editable() {
    for (name, bytes, label, old, new) in [
        ("run", RUN, "Lemma\u{a0}1", "Inside", "Within"),
        ("runList", LIST, "Lemma\u{a0}1", "Inside", "Within"),
        ("markEmoji", MARK, "✓", "🦉", "🍋"),
        ("runProof", BOTH, "Proof", "Inside", "Within"),
    ] {
        let original = sample(name);
        let source = text(&original);
        assert!(WordDocument::open(bytes.to_vec()).unwrap().apply(&original).unwrap().changes.is_empty());
        for value in ["", "New", &format!("New {label}"), &format!("{label}!")] {
            let word = visible(bytes, |xml| xml.replace(&format!(">{label}<"), &format!(">{value}<")));
            let out = word.apply(&original).unwrap();
            assert_eq!(source, text(&out.document), "{name} {value}");
            assert!(!out.changes.is_empty());
            assert!(out.changes.iter().all(|e| e.status == ChangeStatus::Rejected && e.reason == Some("generated")));
        }
        let live = original.replace(0, 0..0, "Before 🐚.\n\n").unwrap();
        let word = visible(bytes, |xml| xml.replace(&format!(">{label}<"), ">Changed<").replace(old, new));
        let out = word.apply(&live).unwrap();
        assert_eq!(text(&out.document), text(&live).replace(old, new), "{name}");
        assert!(out.changes.iter().any(|e| e.status == ChangeStatus::Applied));
        assert!(out.changes.iter().any(|e| e.reason == Some("generated")));
        assert_eq!(text(&word.apply(&out.document).unwrap().document), text(&out.document), "{name}");
    }
}

#[test]
fn only_a_confirmed_terminal_spacer_can_point_into_a_scalar() {
    let doc = sample("markEmoji");
    for key in ["kind", "at", "end"] {
        let bytes = alter(MARK, |map| {
            let tab = &mut map["fragments"][1]["atoms"][0];
            tab[key] = if key == "kind" { json!("footnote") } else { json!(0) };
        });
        assert!(WordDocument::open(bytes).unwrap().apply(&doc).is_err());
    }
}

#[test]
fn new_detached_bookmarks_report_the_rejection_and_apply_the_body_edit() {
    use postext_engine::{Engine, Format};
    let mut engine = Engine::new();
    engine
        .register_font(
            "EB Garamond",
            include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
        )
        .unwrap();
    let source = text(&sample("runList"));
    let cfg = json!({"calloutStyles":[{"id":"card","numbering":{"label":"Lemma"}}]});
    let doc = Document::book("Survey", "en", vec![Chapter::new("body.md", "", source.as_str())], cfg).unwrap();
    let file = engine.compose(&doc).unwrap().export(Format::DocxFacsimile).unwrap();
    let reviewed = visible(&file.bytes, |xml| xml.replace("Lemma", "Claim").replace("Inside.", "Outside."));
    let out = reviewed.apply(&doc).unwrap();
    assert_eq!(text(&out.document), source.replace("Inside.", "Outside."));
    assert!(out.diagnostics.iter().any(|d| d.code == "docxGeneratedReview"));
    assert_eq!(out.changes.len(), 1);
    assert_eq!(out.changes[0].status, ChangeStatus::Applied);
}
