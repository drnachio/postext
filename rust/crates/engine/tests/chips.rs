use postext_engine::{Chapter, Command, Document, Engine, Owner, Position, Selection, Snapshot};
use serde_json::{Value, json};
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
fn view(markdown: &str, styles: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    let doc =
        Document::book("Book", "en-us", vec![Chapter::new("source.md", "", markdown)], json!({"chipStyles":styles}))
            .unwrap();
    engine.compose(&doc).unwrap()
}
fn fields() -> Value {
    json!([{"id":"answer","minWidth":{"value":60,"unit":"pt"},"borderRadius":0,"backgroundEnabled":false}])
}
#[test]
fn the_box_advances_as_one_source_range_and_does_not_require_a_private_glyph() {
    let raw = "Écrire :chip[ ]{style=\"answer\" field=\"answer\"} here.";
    let v = view(raw, fields());
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    let run = l.line.runs.iter().find(|r| r.chip.is_some()).unwrap();
    let chip = run.chip.as_ref().unwrap();
    assert_eq!(chip.field.as_deref(), Some("answer"));
    assert!(chip.label.is_none());
    assert!((chip.width - 250.).abs() < 1e-8);
    assert!((run.advance - chip.width).abs() < 1e-8);
    assert_eq!(l.line.missing_glyphs(), 0);
    assert!(!v.diagnostics().iter().any(|d| d.code == "missing-glyphs"));
    let from = raw.find(":chip").unwrap();
    let to = raw.find('}').unwrap() + 1;
    let rects = v.highlights(&[Selection::new(Position::new(0, from), Position::new(0, to))]).unwrap();
    assert_eq!(rects.len(), 1);
    assert!((rects[0].bounds.width - chip.width).abs() < 1e-7, "{rects:?}");
    assert_eq!(rects[0].source.bytes(), from..to);
}
#[test]
fn labels_replay_as_glyphs_inside_the_rounded_border() {
    let v = view("Text :chip[Hello]{style=\"badge\"} next.", json!([{"id":"badge","minWidth":200,"borderRadius":12}]));
    let mut label = String::new();
    let mut curves = 0;
    let mut chips = 0;
    let mut inside = false;
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Push(g) if matches!(g.owner, Owner::Chip(..)) => {
                chips += 1;
                inside = true
            }
            Command::Path(postext_engine::Path::Contours(p), _) if inside => curves += p.len(),
            Command::Glyphs(r) => {
                assert!(!r.text.contains('\u{e1a0}'));
                if inside && label.len() < 5 {
                    label.push_str(r.text)
                }
            }
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert_eq!((label.as_str(), chips), ("Hello", 1));
    assert!(curves >= 8);
}
#[test]
fn empty_catalog_keeps_the_label_without_a_box() {
    let v = view("One :chip[plain] and :chip[one more].", json!([]));
    let chips = v
        .page(0)
        .unwrap()
        .lines()
        .flat_map(|(_, l)| l.line.runs.iter().filter_map(|r| r.chip.as_ref()))
        .collect::<Vec<_>>();
    assert_eq!(chips.len(), 2);
    assert_eq!(chips[1].text(), "one more");
    assert_eq!((chips[0].style.as_ref(), chips[0].border, chips[0].background.a), ("", 0., 0));
}
#[test]
fn a_wrapping_answer_form_preserves_all_fields() {
    let raw = std::iter::repeat_n("Answer :chip[ ]{field=\"q\"}", 27).collect::<Vec<_>>().join(" ");
    let v = view(&raw, fields());
    let lines = v.pages().flat_map(|p| p.lines()).collect::<Vec<_>>();
    assert!(lines.len() > 3);
    assert_eq!(lines.iter().flat_map(|(_, l)| l.line.runs.iter()).filter(|r| r.chip.is_some()).count(), 27);
}

#[test]
fn repeated_labels_share_shaping_and_keep_different_field_names() {
    let v = view(
        r#":chip[OK]{style="badge"} :chip[OK]{style="badge"} :chip[OK]{style="badge" field="x"}"#,
        json!([{"id":"badge"}]),
    );
    let chips: Vec<_> =
        v.page(0).unwrap().lines().flat_map(|(_, l)| l.line.runs.iter().filter_map(|r| r.chip.as_ref())).collect();
    assert_eq!(chips.len(), 3);
    assert_eq!(chips[0].text(), chips[1].text());
    assert_eq!(chips[0].field, None);
    assert_eq!(chips[2].field.as_deref(), Some("x"));
    assert!(std::sync::Arc::ptr_eq(&chips[0].label.as_ref().unwrap().line, &chips[1].label.as_ref().unwrap().line));
}
