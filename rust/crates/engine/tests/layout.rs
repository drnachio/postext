use postext_engine::{
    BlockId, CancellationToken, Chapter, Document, Engine, Error, Page, Position, Snapshot, Stage,
    vdt::{LineRole, PageRole, Role},
};
use serde_json::{Value, json};
use std::sync::Arc;
const BUNDLE: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine
}
fn book(s: &str, config: Value) -> Document {
    Document::book("Test", "en", vec![Chapter::new("x.md", "Chapter", s)], config).unwrap()
}

#[test]
fn standalone_bundle_has_native_fonts_tables_images_and_named_references() {
    let engine = Engine::new();
    let document = engine.open(BUNDLE).unwrap();
    assert_eq!(document.chapter_count(), 2);
    let result = engine.compose(&document).unwrap();
    assert!(result.statistics().converged);
    assert_eq!(result.fonts().len(), 3);
    assert!(engine.fonts().is_empty());
    assert_eq!(result.pages().flat_map(Page::images).count(), 1);
    let table = result.pages().flat_map(Page::tables).next().unwrap();
    assert_eq!((table.rows, table.columns, table.cells.len()), (3, 2, 6));
    assert!(table.cells[..2].iter().all(|cell| cell.header));
    assert!(table.cells.iter().all(|cell| table.bounds.expand(0.01).contains(cell.bounds.center())));
    let lines: Vec<_> = result.pages().flat_map(Page::lines).map(|(_, line)| line.text()).collect();
    let text = lines.join(" ");
    assert!(text.contains("Chapter 1 Dusk"));
    assert!(text.contains("Chapter 2 Night"));
    assert!(text.contains("17:00") && text.contains("21:30"));
    assert!(!text.contains('\u{2063}'));
    assert!(result.anchor("lantern").is_some());
    assert!(result.anchor("hours").is_some());
    assert!(!result.diagnostics().iter().any(|d| d.code == "unresolved-reference"));
    let other = Document::markdown("An independent book.");
    assert!(matches!(engine.compose(&other), Err(Error::MissingFont(_))));
}

#[test]
fn native_page_breaks_and_page_labels_follow_physical_order() {
    let source = "One.\n\n:::pagebreak\n\nTwo.\n\n:::pagebreak\n\nThree.";
    let engine = engine();
    let document = book(
        source,
        json!({"layout":{"layoutType":"single"},"page":{"pageNumbering":{"format":"lower-roman","startAt":3},"binding":"right"}}),
    );
    let view = engine.compose(&document).unwrap();
    assert_eq!(view.page_count(), 3);
    assert_eq!(view.pages().map(|p| &*p.label).collect::<Vec<_>>(), ["iii", "iv", "v"]);
    assert_eq!(view.spread_count(), 2);
    assert_eq!(view.spread(0).unwrap().left.unwrap().index, 0);
    assert_eq!(view.spread(1).unwrap().right.unwrap().index, 1);
    assert!(view.spread(2).is_none());
    let pos = Position::new(0, source.find("Two").unwrap());
    let id = view.block_at(pos).unwrap();
    assert_eq!(id, BlockId { chapter: 0, index: 2 });
    assert_eq!(view.locations(id).len(), 1);
    assert_eq!(view.locations(id)[0].page, 1);
    let f = view.fragment(view.locations(id)[0]).unwrap();
    let line = &f.lines[0];
    assert_eq!(&source[view.line_source(f, line).unwrap().bytes()], "Two.");
    assert_eq!(view.window(1..usize::MAX).count(), 2);
}

#[test]
fn balanced_columns_anchors_and_blank_pages() {
    let markdown = "# Open\n\nText.\n\n# Close\n\nMore.";
    let view = engine().compose(&book(markdown, json!({"layout":{"layoutType":"single"}}))).unwrap();
    assert_eq!(view.page_count(), 3);
    assert_eq!(view.page(1).unwrap().role, PageRole::Blank);
    assert_eq!(view.locations(view.anchor("close").unwrap())[0].page, 2);
    let s = (0..6).map(|n| format!("Paragraph {n}.")).collect::<Vec<_>>().join("\n\n");
    let result = engine().compose(&Document::markdown(s)).unwrap();
    assert_eq!(result.page(0).unwrap().columns.iter().map(|c| c.fragments.len()).collect::<Vec<_>>(), [3, 3]);
}

#[test]
fn callback_can_cancel_after_a_provisional_page_without_a_partial_commit() {
    let engine = engine();
    let mut session = engine.session(Document::markdown("A.\n\n:::pagebreak\n\nB.")).unwrap();
    let old = session.compose().unwrap();
    let first = old.retain_page(0).unwrap();
    let token = CancellationToken::new();
    let sender = token.clone();
    let mut events = vec![];
    let result = session.compose_with(&token, |event| {
        events.push(event.stage);
        if let Some(page) = event.page {
            assert_eq!(page.index, 0);
            sender.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(Arc::ptr_eq(&first, &session.snapshot().unwrap().retain_page(0).unwrap()));
    assert!(!events.contains(&Stage::Complete));
    let current = session.compose().unwrap();
    assert!(current.pages().eq(old.pages()));
    fn shareable<T: Send + Sync>() {}
    shareable::<Snapshot>();
    shareable::<Engine>();
}
#[test]
fn notes_table_and_contents_are_independently_addressable() {
    let source =
        ":::toc\n\n# Intro\n\nRead this.[^n]\n\n[^n]: A note.\n\n| Title | Value |\n| --- | ---: |\n| A | 123 |\n";
    let view = engine().compose(&Document::markdown(source)).unwrap();
    assert!(view.statistics().converged);
    assert_eq!(view.statistics().passes, 2);
    assert!(view.pages().flat_map(|p| p.fragments.iter()).any(|f| matches!(f.role, Role::Note(_))));
    assert!(view.pages().flat_map(Page::tables).any(|t| t.rows == 2 && t.columns == 2));
    assert!(
        view.pages().flat_map(Page::lines).any(|(_, l)| l.role == LineRole::Generated && l.text().contains("Intro"))
    );
}
#[test]
fn resource_policy_and_limits_are_enforced() {
    let mut e = engine();
    e.options_mut().max_pages = 1;
    let input = Document::markdown("A.\n\n:::pagebreak\n\nB.");
    assert!(matches!(e.compose(&input), Err(Error::Limit("pages"))));
    e.options_mut().strict_fonts = true;
    let b = book("Testing.", json!({"bodyText":{"fontFamily":"Unknown"}}));
    assert!(matches!(e.compose(&b), Err(Error::MissingFont(_))));
    assert!(e.open([0xff, 0xff].as_slice()).is_err());
}

#[test]
fn switching_markers_keeps_adjacent_items_on_successive_baselines() {
    let source = "- The first\n- The second\n\n1. A title\n2. A value\n\nDone.";
    let view = engine().compose(&book(source, json!({"layout":{"layoutType":"single"}}))).unwrap();
    let fragments = &view.page(0).unwrap().fragments;
    assert_eq!(fragments.len(), 5);
    for pair in fragments[..4].windows(2) {
        let step = pair[1].bounds.y - pair[0].bounds.y;
        assert!((step - view.styles().body.text.leading).abs() < 1e-6);
    }
    assert!(fragments[4].bounds.y - fragments[3].bounds.y > view.styles().body.text.leading);
}
