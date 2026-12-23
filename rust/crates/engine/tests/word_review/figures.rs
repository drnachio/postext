//! Use files from the original builders. The current writer cannot
//! produce these ambiguous targets after the repair.
use super::{ChangeStatus, Document, Offset, Value, WordDocument, alter, json, text, visible};
use postext_engine::{Chapter, OpenOptions, ResourceField, ResourceTarget};

const LATE: &[u8] = include_bytes!("../../../../migration/openers/preview/figure-late.docx");
const SAME: &[u8] = include_bytes!("../../../../migration/openers/preview/figure-same.docx");
const CATALOG: &[u8] = include_bytes!("../../../../migration/openers/preview/figure-catalog.docx");

fn book(name: &str) -> Document {
    let source: Value = serde_json::from_str(include_str!("../../../../migration/openers/figure-words.json")).unwrap();
    let mut art = json!({"id":"lamp","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
        "caption":"Catalog entry.","note":"Catalog note.","altText":"Brass lantern",
        "bitmap":{"fileId":"lamp.png","format":"png","width":200,"height":64}});
    art["placement"] = json!({"position":source[name]["position"]});
    let config = json!({"name":"Survey","version":1,"id":"survey","locale":"en","markdown":"body.md",
        "configVersion":postext_engine::CONFIG_VERSION, "config":{},"resources":[art]});
    let chapter = Chapter::new("body.md", "", source[name]["markdown"].as_str().unwrap());
    OpenOptions::default().from_parts(config, vec![chapter], Default::default()).unwrap()
}

fn caption(doc: &Document) -> &str {
    ResourceTarget::new("lamp", ResourceField::Caption).text(doc).unwrap()
}

#[test]
fn old_facsimiles_cannot_apply_a_chapter_change_to_the_catalog() {
    for (name, bytes, original) in [("late", LATE, "river"), ("same", SAME, "entry")] {
        let doc = book(name);
        let clean = WordDocument::open(bytes).unwrap().apply(&doc).unwrap();
        assert!(clean.changes.is_empty() && clean.diagnostics.is_empty());
        // The current manuscript no longer contains the declaration.
        // The export snapshot still does. The independent edit survives.
        let source = text(&doc);
        let start = source.find(":::figure{").unwrap();
        let limit = source[start..].find("\n:::").unwrap() + start + 4;
        let current = doc.replace(0, start..limit, "Picture.").unwrap();
        let package = visible(bytes, |body| body.replacen(original, "ocean", 1).replace("After.", "Later."));
        for base in [&doc, &current] {
            let r = package.apply(base).unwrap();
            assert!(r.changed());
            assert_eq!(caption(&r.document), "Catalog entry.");
            assert_eq!(text(&r.document), text(base).replace("After.", "Later."));
            let rejected = r.changes.iter().find(|e| e.status == ChangeStatus::Rejected).unwrap();
            assert_eq!(rejected.reason, Some("ambiguous-figure-map"));
            assert_eq!((rejected.start, rejected.end), (Offset::ZERO, Offset::ZERO));
            assert!(r.diagnostics.iter().any(|d| d.code == "docxAmbiguousFigure"));
        }
    }
}

#[test]
fn a_forged_chapter_cannot_bypass_the_owner_check() {
    let bad = alter(LATE, |map| {
        let fragments = map["fragments"].as_array_mut().unwrap();
        let caption = fragments.iter_mut().find(|f| f["role"] == "caption").unwrap();
        caption["figureChapter"] = 2.into();
    });
    let package = visible(&bad, |body| body.replace("river", "ocean"));
    assert!(package.apply(&book("late")).is_err());
}

#[test]
fn conflicting_edits_of_a_repeated_catalog_caption_keep_the_original() {
    let doc = book("early");
    for second in ["record", "port"] {
        let edited = visible(CATALOG, |body| body.replacen("entry", "record", 1).replacen("entry", second, 1));
        let r = edited.apply(&doc).unwrap();
        assert_eq!(text(&r.document), text(&doc));
        if second == "record" {
            assert_eq!(caption(&r.document), "Catalog record.");
            assert_eq!(r.changes.len(), 1);
            assert!(r.changed());
        } else {
            assert_eq!(caption(&r.document), caption(&doc));
            assert_eq!(r.changes.len(), 2);
            assert!(
                r.changes
                    .iter()
                    .all(|edit| edit.status == ChangeStatus::Conflict && edit.reason == Some("figure-copies"))
            );
        }
    }
}
