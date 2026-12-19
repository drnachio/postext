use postext_engine::{
    Chapter, Document, Engine, Inline,
    vdt::{Object, Role},
};
use serde_json::json;
const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
#[test]
fn retain_captions_cells_and_resolved_references_before_line_breaks() {
    let e = Engine::new();
    let s = e.compose(&e.open(BOOK).unwrap()).unwrap();
    let items: Vec<_> = s.reading_order().collect();
    assert!(items.windows(2).all(|p| p[0].id <= p[1].id));
    let image = items.iter().find(|i| matches!(i.first.role, Role::Figure)).unwrap();
    assert_eq!(image.first.caption.as_ref().unwrap().value.as_ref(), "Figure\u{a0}1.1. The lantern by the door.");
    let table = items.iter().find(|i| matches!(i.first.role, Role::Table)).unwrap();
    let Some(Object::Table(t)) = table.first.object.as_deref() else { panic!() };
    assert_eq!(t.cells[0].content.as_ref(), "Season");
    assert!(t.cells[0].header);
    let links: Vec<_> = items
        .iter()
        .filter_map(|i| i.text)
        .flat_map(|t| t.runs())
        .filter(|(s, _)| matches!(s.role, Inline::Reference(_)))
        .map(|(_, text)| text)
        .collect();
    assert!(links.contains(&"Fig.\u{a0}1.1"));
    assert_eq!(items.iter().filter(|i| matches!(i.first.role, Role::Heading(1))).count(), 2);
}
#[test]
fn read_a_split_paragraph_once_including_utf16_and_combining_marks() {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    let text = "One **word** cafe\u{301} and emoji 🌳. ".repeat(120);
    let d=Document::book("Reading","en",vec![Chapter::new("x.md","Chapter",text)],json!({"page":{"width":{"value":8,"unit":"cm"},"height":{"value":10,"unit":"cm"}},"layout":{"layoutType":"single"}})).unwrap();
    let s = e.compose(&d).unwrap();
    assert!(s.page_count() > 1);
    let items: Vec<_> = s.reading_order().collect();
    assert_eq!(items.len(), 1);
    let t = items[0].text.unwrap();
    let mut full = String::new();
    for (span, value) in t.runs() {
        assert_eq!(value.encode_utf16().count(), span.range.len());
        full.push_str(value)
    }
    assert_eq!(full, t.value.as_ref());
    assert_eq!(full.matches('🌳').count(), 120);
    assert_eq!(s.resolved_text(items[0].id), Some(t));
}
