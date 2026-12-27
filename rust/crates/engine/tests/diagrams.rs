//! One diagram drawn by itself.
#![cfg(feature = "publication")]
use postext_engine::{
    Chapter, Color, Document, Engine, Format,
    diagrams::{DiagramSlot, DiagramSource, DrawOptions, SheetOptions},
};
use serde_json::json;

const WIDE: &str = "flowchart LR
  A[Start] --> B{Signed in?}
  B -- yes --> C[Dashboard]
  B -- no --> D[Login form] --> E[Check password] --> F[Send code] --> G[Verify code] --> C
";

fn engine() -> Engine {
    let mut engine = Engine::new();
    let face: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    engine.register_font("EB Garamond", face).unwrap();
    engine
}

fn book(text: &str) -> Document {
    Document::book("Book", "en", vec![Chapter::new("ch.md", "", text)], json!({})).unwrap()
}

fn problems(drawing: &postext_engine::diagrams::DiagramDrawing) -> Vec<&str> {
    drawing.findings.iter().filter_map(|f| f.details["problem"].as_str()).collect()
}

#[test]
fn the_diagrams_of_a_book_are_found_where_they_are_written() {
    let text = format!(
        "# Auth\n\nBefore.\n\n```mermaid {{#fig:login caption=\"Signing in\" width=50%}}\n{WIDE}```\n\n```dot\ndigraph {{ a -> b }}\n```\n"
    );
    let book = book(&text);
    let found = book.diagrams().unwrap();
    assert_eq!(found.len(), 2);
    assert_eq!((&*found[0].id, found[0].format(), found[0].line), ("fig:login", "mermaid", 6));
    assert_eq!(found[0].caption(), Some("Signing in"));
    assert_eq!((found[1].format(), found[1].line), ("dot", 13));
    let drawing = engine().draw_diagram(&book, &found[0], &DrawOptions::default()).unwrap();
    assert!((drawing.room - drawing.column / 2.).abs() < 1e-9);
    assert_eq!(drawing.slot, DiagramSlot::Column);
}

#[test]
fn a_drawing_has_the_size_and_the_findings_of_the_book() {
    let engine = engine();
    let text = format!("```mermaid {{#a}}\n{WIDE}```\n");
    let book = book(&text);
    let source = &book.diagrams().unwrap()[0];
    let alone = engine.draw_diagram(&book, source, &DrawOptions::default()).unwrap();
    let whole = engine.compose(&book).unwrap();
    let told: Vec<_> = whole.findings().into_iter().filter(|f| f.kind() == "diagram").map(|f| f.message()).collect();
    assert!(!told.is_empty() && told.len() == alone.findings.len());
    // The words end with a place in the book, which a drawing has not.
    assert!(alone.findings.iter().zip(&told).all(|(a, b)| b.starts_with(&a.message())));
    let page = whole.pages().flat_map(|p| p.reading_fragments()).find_map(|(_, f)| match f.object.as_deref() {
        Some(postext_engine::vdt::Object::Image(i)) => Some(i.bounds),
        _ => None,
    });
    let bounds = page.unwrap();
    let (w, h) = alone.size();
    assert!((bounds.width - w).abs() < 1e-6 && (bounds.height - h).abs() < 1e-6);
}

#[test]
fn the_room_the_fit_and_the_moves_can_be_tried() {
    let engine = engine();
    let book = book("Text.");
    let source = DiagramSource::new("wide", "mermaid", WIDE).unwrap();
    let draw = |options: DrawOptions| engine.draw_diagram(&book, &source, &options).unwrap();
    let column = draw(DrawOptions::default());
    assert!(column.scale < 1. && problems(&column).contains(&"scaled"));
    let page = draw(DrawOptions { slot: Some(DiagramSlot::Page), ..Default::default() });
    assert!(page.scale > column.scale);
    let own = draw(DrawOptions { fit: Some(false), ..Default::default() });
    assert_eq!(own.scale, 1.);
    let nudge = [("B".to_owned(), (0., 2.)), ("Gone".to_owned(), (1., 1.))].into();
    let moved = draw(DrawOptions { nudge, ..Default::default() });
    assert!(problems(&moved).contains(&"staleHint"));
    assert_ne!(moved.svg, column.svg);
}

#[test]
fn a_source_that_is_not_read_leaves_an_empty_box() {
    let source = DiagramSource::new("bad", "mermaid", "not a diagram").unwrap();
    let engine = engine();
    let drawing = engine.draw_diagram(&book("Text."), &source, &DrawOptions::default()).unwrap();
    assert!(drawing.failed);
    assert_eq!(problems(&drawing).len(), 1);
    assert_eq!(engine.diagram_sheet(&drawing, &SheetOptions::default()).unwrap().page_count(), 1);
    assert!(DiagramSource::new("a", "klingon", "").is_none());
}

#[test]
fn a_sheet_is_the_drawing_and_its_padding() {
    let engine = engine();
    let source = DiagramSource::new("a \"b\"}", "dot", "digraph { a -> b }").unwrap();
    let drawing = engine.draw_diagram(&book("Text."), &source, &DrawOptions::default()).unwrap();
    let options = SheetOptions { padding: 12., ground: Some(Color::rgb(255, 0, 0)) };
    let sheet = engine.diagram_sheet(&drawing, &options).unwrap();
    assert_eq!(sheet.page_count(), 1);
    let (w, h) = drawing.size();
    let page = sheet.page(0).unwrap().bounds;
    assert!((page.width - w - 24.).abs() < 1e-6 && (page.height - h - 24.).abs() < 0.02);
    assert!(sheet.diagnostics().is_empty(), "{:?}", sheet.diagnostics());
    if cfg!(feature = "publication") {
        assert!(sheet.export(Format::Svg).unwrap().bytes.starts_with(b"<svg"));
    }
}
