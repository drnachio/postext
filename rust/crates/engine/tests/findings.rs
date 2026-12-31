//! What a composition reports about a book, and how it says it.
use postext_engine::{
    Chapter, Document, Engine, Snapshot,
    quality::{Finding, describe},
};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
/// Sentences of the engine of 1.x. See `migration/findings/wording.ts`.
const WORDING: &str = include_str!("../../../migration/findings/wording.json");

fn view(chapters: &[&str], config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let chapters = chapters.iter().enumerate().map(|(i, &s)| Chapter::new(format!("{i}.md"), "Chapter", s)).collect();
    engine.compose(&Document::book("Test", "en", chapters, config).unwrap()).unwrap()
}
fn of<'a>(list: &'a [Finding], kind: &str) -> Vec<&'a Finding> {
    list.iter().filter(|f| f.kind() == kind).collect()
}

#[test]
fn every_kind_reads_as_in_1_x() {
    let samples: Vec<Value> = serde_json::from_str(WORDING).unwrap();
    assert!(samples.len() > 600);
    // The ten unworded 1.x findings have their own checked messages.
    // Keep every original input and compare the other messages as before.
    let supplied: Value =
        serde_json::from_str(include_str!("../../../migration/findings/native-wording.json")).unwrap();
    let mut expanded = 0;
    // 1.x says that a frame cuts the rest, and both engines print it.
    let told = |s: &Value| s["text"].as_str().unwrap().replace("rest is cut at the", "rest is printed past the");
    let found = samples.iter().filter(|s| {
        let kind = s["finding"]["kind"].as_str().unwrap();
        let actual = describe(&s["finding"]);
        if let Some(message) = supplied[kind].as_str() {
            assert!(told(s).starts_with(&format!("Warning \"{kind}\"")));
            expanded += 1;
            actual != message
        } else {
            actual != told(s)
        }
    });
    let wrong: Vec<_> = found.map(|s| describe(&s["finding"])).collect();
    assert_eq!(expanded, 10);
    assert!(wrong.is_empty(), "{wrong:#?}");
}

#[test]
fn a_setting_that_nothing_reads_is_named() {
    let say = |kind: &str, path: &str, value: &str, used: &str, suggestion: &str| {
        describe(&json!({"kind": kind, "path": path, "value": value, "used": used, "suggestion": suggestion}))
    };
    let text = say("unknownConfigValue", "conditions.active", "techer", "", "teacher");
    assert!(
        text.starts_with("conditions.active: \"techer\" cannot be used here") && text.contains("teacher"),
        "{text}"
    );
    let text = say("unknownConfigValue", "production.versions[0].isbn", "badText", "", "");
    assert_eq!(text, "production.versions[0].isbn: has a value of the wrong kind — left out");
    let text = say("pdfConformanceConflict", "pdfGenerator.conformance", "pdf-a4", "pdf-ua1", "pdfA4WithUa1");
    assert!(text.contains("pdf-ua1 is kept and pdf-a4 is left out"), "{text}");
}

#[test]
fn findings_know_their_chapter_and_place() {
    let v = view(&["# One\n\nWords.", "# Two\n\n😀 Words.\n\n:::nothing\n\nMore."], json!({}));
    let list = v.findings();
    let found = of(&list, "unknownDirective");
    assert_eq!(found.len(), 1, "{list:?}");
    let f = found[0];
    assert_eq!((f.chapter, f.page(), f.is_note()), (Some(1), Some(2), false));
    // UTF-16 units: the face takes two.
    assert_eq!(f.details["sourceStart"], 18);
    assert!(f.message().starts_with("Unknown directive \":::nothing\""), "{}", f.message());
    // The tree of a whole book keeps the fields of 1.x alone.
    let tree = v.document_tree();
    assert!(!tree.to_string().contains("chapterIndex"));
}

#[test]
fn a_design_tells_the_words_it_cannot_print() {
    let mm = |value: f64| json!({"value": value, "unit": "mm"});
    let text = |id: &str, content: &str, overflow: &str| {
        json!({"kind": "text", "id": id, "content": content, "overflow": overflow,
            "placement": {"anchor": {"to": "slot", "edge": "top-left"}, "offset": {"x": mm(0.), "y": mm(0.)},
                "size": {"width": mm(20.), "height": "auto"}}})
    };
    let long = "A title far too long for its narrow box";
    let body = "\n\nA paragraph.".repeat(120);
    let v = view(
        &[&format!("# {long}{body}\n\n# Short{body}")],
        json!({"footer": {"elements": []}, "header": {"elements": [
            text("cut", "{chapterTitle}", "ellipsis-end"), text("wrapped", "{chapterTitle}", "wrap")]}}),
    );
    assert!(v.page_count() > 3);
    let list = v.design_text_notices();
    assert_eq!(list.len(), 1, "{list:?}");
    assert_eq!((list[0].slot, list[0].element.as_deref()), ("header", Some("cut")));
    assert_eq!((list[0].cut.text.as_ref(), list[0].cut.mode.code()), (long, "ellipsis-end"));
    let findings = v.findings();
    let message = of(&findings, "designTextTruncated")[0].message();
    assert!(message.contains(long) && message.contains("ends in an ellipsis"), "{message}");
}

#[test]
fn characters_and_formulas_a_book_cannot_set_are_reported() {
    let v = view(&["# One\n\nWords with 漢字 in them.\n\nThen $\\nosuch{x}$ here."], json!({}));
    let missing = v.missing_characters();
    assert_eq!(missing.len(), 1, "{missing:?}");
    assert_eq!((missing[0].family.as_ref(), missing[0].characters.as_slice()), ("EB Garamond", &['漢', '字'][..]));
    assert_eq!((missing[0].count, missing[0].page), (2, 0));
    assert!(missing[0].source.is_some());
    let tree = v.document_tree();
    let at = tree["contentWarnings"].as_array().unwrap().iter().find(|w| w["kind"] == "glyphFallbackAt").unwrap();
    let block = &tree["pages"][0]["columns"][0]["blocks"][1];
    assert!(at["blockId"].is_string());
    assert_eq!(at["blockId"], block["id"]);
    let silent = view(&["Also 漢字."], json!({"debug":{"warnings":{"missingFont":false}}}));
    assert!(!silent.missing_characters().is_empty());
    assert!(
        silent.document_tree()["contentWarnings"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|w| !matches!(w["kind"].as_str(), Some("glyphFallbackAt" | "glyphFallback")))
    );
    let formulas = v.formula_notices();
    assert_eq!(formulas.len(), 1, "{formulas:?}");
    assert_eq!((formulas[0].problem.code(), formulas[0].name.as_str()), ("macroUnknown", "\\nosuch"));
    let complete = view(&["# One\n\nWords alone."], json!({}));
    assert!(complete.missing_characters().is_empty() && complete.formula_notices().is_empty());
}

#[test]
fn vowel_marks_are_compared_with_the_line_above() {
    const ARABIC: &[u8] = include_bytes!("../../../../apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf");
    let compose = |words: &str, height: f64| {
        let mut engine = Engine::new();
        engine.register_font("Amiri", ARABIC).unwrap();
        let text = format!("# ا\n\nا\n\n{}", words.repeat(40));
        let config = json!({"bodyText": {"fontFamily": "Amiri", "lineHeight": {"value": height, "unit": "em"}},
            "headings": {"fontFamily": "Amiri"}, "header": {"elements": []}, "footer": {"elements": []}});
        let chapter = Chapter::new("a.md", "ا", &*text);
        (engine.compose(&Document::book("T", "ar", vec![chapter], config).unwrap()).unwrap(), text)
    };
    let (v, text) = compose("سَعْيٍ إِلَىٰ سَيَّافٍ ", 1.1);
    let found = v.vowel_notices();
    // The paragraph is told once for each of the two columns, at its first line there.
    assert_eq!(found.iter().filter(|n| n.page == 0).count(), 2, "{found:?}");
    let first = &found[0];
    assert!(first.needed_em > first.pitch_em, "{first:?}");
    let start = first.source.unwrap().start.utf8;
    assert!(text[start..].starts_with('س') && start >= "# ا\n\nا\n\n".len());
    assert!(compose("سَعْيٍ إِلَىٰ سَيَّافٍ ", 3.).0.vowel_notices().is_empty());
    assert!(compose("سعي إلى سياف ", 1.1).0.vowel_notices().is_empty());
}

#[test]
fn a_drawn_title_may_begin_with_any_letter() {
    let element = json!({"kind": "text", "id": "t", "content": "{titleText}", "overflow": "wrap",
        "placement": {"anchor": {"to": "slot", "edge": "top-left"},
            "offset": {"x": {"value": 0, "unit": "mm"}, "y": {"value": 0, "unit": "mm"}},
            "size": {"width": "fill", "height": "auto"}}});
    let config = json!({"headings": {"levels": [{"level": 1, "advancedDesign": true,
        "designSlot": {"elements": [element]}}]}});
    let v = view(&["# Ébano y ñandú\n\nWords."], config);
    assert!(v.document_tree().to_string().contains("Ébano"));
}
