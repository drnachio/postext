#![cfg(feature = "publication")]
use postext_engine::{
    CancellationToken,
    publication::idml::{
        Code, Document,
        import::{Conditions, Layout, Options, Severity},
    },
};

fn fixture(name: &str) -> Document {
    let base = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../packages/postext-idml/src/__fixtures__");
    let file = if name == "reference" { base } else { base.join("corpus") };
    Document::read(&std::fs::read(file.join(format!("{name}.idml"))).unwrap()).unwrap()
}
fn review() -> Options {
    Options {
        hidden_layers: true,
        hidden_objects: true,
        pasteboard: true,
        non_printing: true,
        conditions: Conditions::All,
        reject_changes: true,
        ..Default::default()
    }
}

#[test]
fn infer_layout_and_respect_manual_choices_without_mutating_the_source() {
    use Layout::*;
    for (name, expected, share, coverage, following) in [
        ("reference", Pages, 90, "2 of 4", 67),
        ("anchored", Flow, 99, "2 of 2", 100),
        ("book-flow", Flow, 99, "12 of 15", 100),
        ("cjk-rtl", Pages, 60, "1 of 2", 100),
        ("links-notes", Pages, 95, "1 of 3", 100),
        ("magazine-pages", Flow, 91, "3 of 4", 100),
        ("styles", Pages, 100, "1 of 1", 100),
        ("tables", Pages, 100, "1 of 1", 100),
    ] {
        let doc = fixture(name);
        let before = doc.clone();
        let plan = doc.plan_import(&Options::default()).unwrap();
        assert_eq!(plan.layout, expected, "{name}");
        let facts = format!(
            "its longest story holds {share}% of the text, runs over {coverage} pages, and {following}% of its frames follow the margins"
        );
        assert!(plan.reason.contains(&facts), "{name}: {}", plan.reason);
        assert!(plan.main_story().is_some());
        for t in plan.stories() {
            assert_eq!(plan.thread(&t.story.id).unwrap().story.id, t.story.id);
            assert_eq!(plan.paragraphs(&t.story.id).unwrap(), &*t.paragraphs);
        }
        for layout in [Pages, Flow] {
            let mode = Options { layout: Some(layout), ..Default::default() };
            assert_eq!(doc.plan_import(&mode).unwrap().layout, layout);
        }
        assert_eq!(doc, before, "{name}");
    }
}
#[test]
fn hidden_content_path_text_and_preempted_planning() {
    let doc = fixture("reference");
    let a = doc.plan_import(&Options::default()).unwrap();
    let b = doc.plan_import(&review()).unwrap();
    assert_eq!(b.stories().len(), a.stories().len() + 4);
    let warnings = a.findings();
    assert_eq!(warnings[0].id, "textOnPath");
    assert_eq!(warnings[0].severity, Severity::Loss);
    assert_eq!(warnings[0].examples, ["Text on a path"]);
    for key in ["hiddenLayers", "hiddenObjects", "nonPrinting", "pasteboard"] {
        assert!(warnings.iter().any(|f| f.id == key && f.count == 1));
        assert!(b.findings().iter().all(|f| f.id != key));
    }
    let token = CancellationToken::new();
    token.cancel();
    assert_eq!(doc.plan_import_with(&review(), &token).err().unwrap().code, Code::Cancelled);
}
