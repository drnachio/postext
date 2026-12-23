use postext_engine::{Chapter, Document, Edit, Engine, Page, Snapshot, vdt::ReferenceKind};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine
}
fn book(s: &str, locale: &str, policy: Value) -> Document {
    Document::book(
        "Test",
        locale,
        vec![Chapter::new("x.md", "Chapter", s)],
        json!({"locale":locale,"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "headings":{"levels":[{"level":1,"numberingTemplate":"{1}."},{"level":2,"numberingTemplate":"{1}.{2}"}]},
        "crossRefs":policy}),
    )
    .unwrap()
}
fn lines(view: &Snapshot) -> String {
    view.pages().flat_map(Page::lines).map(|(_, l)| l.text()).collect::<Vec<_>>().join("\n")
}

#[test]
fn forward_destinations_have_numbers_titles_and_converged_page_labels() {
    let source = "# Book {#root}\n\nSee :ref{id=\"sec:river\"} and :ref{id=\"river\" style=title}.\n\n:ref{id=\"name\"} on :ref{id=\"name\" style=page} (:ref{id=river style=pageNumber}).\n\n:::pagebreak\n\n## Rivers {#river}\n\nThe [Delta]{#name}.";
    let view = engine().compose(&book(source, "en", json!({}))).unwrap();
    assert!(view.statistics().converged && view.statistics().passes >= 2);
    assert_eq!(
        lines(&view),
        "1. Book\nSee section\u{a0}1.1 and Rivers.\nDelta on p.\u{a0}2 (2).\n1.1 Rivers\nThe Delta."
    );
    let section = view.reference_target("#sec:river").unwrap();
    assert_eq!(section.kind, ReferenceKind::Heading(2));
    assert_eq!(&*section.number, "1.1");
    assert_eq!(&*section.title, "Rivers");
    assert_eq!(view.anchor("river"), Some(section.block));
    assert_eq!(view.anchor("rivers"), Some(section.block));
    assert_eq!(view.locations(section.block)[0].page, 1);
    assert_eq!(view.reference_target("name").unwrap().kind, ReferenceKind::Anchor);
    assert!(view.reference_target("#missing").is_none());
    assert_eq!(view.reference_targets().count(), view.anchors().count());
}

#[test]
fn localized_labels_overrides_and_already_worded_numbers() {
    let source = "# Book {#root}\n\n## River {#river}\n\n:ref{id=root case=upper} / :ref{id=river case=capitalize}.";
    let view = engine().compose(&book(source, "es", json!({}))).unwrap();
    assert!(lines(&view).contains("CAPÍTULO\u{a0}1 / Sección\u{a0}1.1."), "{}", lines(&view));
    let view = engine().compose(&book(source, "en", json!({"chapter":"Part {n}","section":"Para."}))).unwrap();
    assert!(lines(&view).contains("PART 1 / Para.\u{a0}1.1."));
    let view = engine().compose(&book(source, "en", json!({"defaultStyle":"number"}))).unwrap();
    assert!(lines(&view).contains("1 / 1.1."));
    let custom=Document::book("Test","en",vec![Chapter::new("a.md","Book",source)],
        json!({"headings":{"levels":[{"level":1,"numberingTemplate":"Part {1}."},{"level":2,"numberingTemplate":"Section {1}.{2}:"}]}})).unwrap();
    let view = engine().compose(&custom).unwrap();
    assert!(lines(&view).contains("Part 1 / Section 1.1."));
}

#[test]
fn rewriting_a_heading_updates_forward_references_and_retains_the_original_snapshot() {
    let source = ":ref{id=where style=title}\n\n## Blue {#where}";
    let engine = engine();
    let mut session = engine.session(book(source, "en", json!({}))).unwrap();
    let base = session.compose().unwrap();
    let pos = source.find("Blue").unwrap();
    let now = session.edit(Edit::new(&base, 0, pos..pos + 4, "Red")).unwrap().snapshot;
    assert_eq!(&*base.reference_target("where").unwrap().title, "Blue");
    assert!(base.anchor("blue").is_some());
    assert!(now.anchor("blue").is_none());
    assert_eq!(&*now.reference_target("where").unwrap().title, "Red");
    assert_eq!(lines(&base).lines().next(), Some("Blue"));
    assert_eq!(lines(&now).lines().next(), Some("Red"));
    let clean = engine.compose(now.document()).unwrap();
    assert!(clean.reference_targets().eq(now.reference_targets()));
    assert!(clean.pages().eq(now.pages()));
}

#[test]
fn a_literal_prefix_beats_an_alias_and_duplicate_ids_preserve_the_first_destination() {
    let source = "The [first]{#a} and [exact]{#sec:a}.\n\n# Twice {#a}\n\n:ref{id=\"sec:a\"} and :ref{id=\"a\"}.";
    let view = engine().compose(&book(source, "en", json!({}))).unwrap();
    assert_eq!(&*view.reference_target("sec:a").unwrap().title, "exact");
    assert_eq!(&*view.reference_target("a").unwrap().title, "first");
    assert!(lines(&view).ends_with("exact and first."));
    assert!(view.diagnostics().iter().any(|d| d.code == "duplicate-anchor"));
}

#[test]
fn explicit_heading_and_inline_ids_take_precedence_over_generated_slugs() {
    let source = "# Coast\n\n:ref{id=coast style=title}.\n\n## North {#coast}\n\n# South\n\nA [local name]{#south}.";
    let engine = engine();
    let mut session = engine.session(book(source, "en", json!({}))).unwrap();
    let view = session.compose().unwrap();
    let coast = view.reference_target("coast").unwrap();
    assert_eq!(coast.kind, ReferenceKind::Heading(2));
    assert_eq!(&*coast.title, "North");
    assert_eq!(view.anchor("north"), view.anchor("coast"));
    assert_eq!(&*view.reference_target("south").unwrap().title, "local name");
    assert!(!view.diagnostics().iter().any(|d| d.code == "duplicate-anchor"));
    assert!(lines(&view).contains("\nNorth.\n"));

    let marker = " {#coast}";
    let a = source.find(marker).unwrap();
    let changed = session.edit(Edit::new(&view, 0, a..a + marker.len(), "")).unwrap().snapshot;
    assert_eq!(&*changed.reference_target("coast").unwrap().title, "Coast");
    assert_ne!(changed.anchor("north"), changed.anchor("coast"));
    let fresh = engine.compose(changed.document()).unwrap();
    assert!(fresh.pages().eq(changed.pages()));
    assert_eq!(fresh.anchor("coast"), changed.anchor("coast"));
}
