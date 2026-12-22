//! A composed fence owns the recovered flow even without a usable template.
use postext_engine::{Chapter, Document, Edit, Engine, Error, Result, Snapshot};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PAGE: &str = "::::page{template=p}\nThe harbour.\n::::";

fn engine() -> Result<Engine> {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE)?;
    Ok(engine)
}
fn book(text: &str, templates: Value, double: bool) -> Result<Document> {
    Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("one.md", "", text)],
        json!({"pageTemplates":templates,"layout":{"layoutType":if double{"double"}else{"single"}},
      "bodyText":{"fontFamily":"EB Garamond","lineHeight":{"value":40,"unit":"px"},
      "hyphenation":{"enabled":false}}}),
    )
}
fn text_pages(v: &Snapshot) -> Vec<String> {
    v.pages().map(|p| p.lines().map(|(_, l)| l.text()).collect::<String>()).collect()
}
fn template(flow: bool) -> Value {
    json!([{"id":"p","frames":[{"name":"story","flow":flow,"width":{"value":620,"unit":"px"},
        "height":{"value":320,"unit":"px"}}]}])
}
#[test]
fn separate_invalid_pages_without_inserting_delimiter_sheets() -> Result<()> {
    let e = engine()?;
    for templates in [json!([]), json!([{"id":"p","extends":"q"},{"id":"q","extends":"p"}])] {
        let text = format!("Before.\n\n{PAGE}\n\n{PAGE}\n\nAfter.");
        let v = e.compose(&book(&text, templates.clone(), false)?)?;
        assert_eq!(text_pages(&v), ["Before.", "The harbour.", "The harbour.", "After."]);
        assert!(v.pages().all(|p| p.composed.is_none()));
        if templates.as_array().unwrap().is_empty() {
            assert_eq!(v.diagnostics().iter().filter(|d| d.code == "templateUnknown").count(), 2);
        }
        let empty = "::::page{template=p}\n\n::::";
        let text = format!("Before.\n\n{empty}\n\nAfter.");
        let v = e.compose(&book(&text, templates.clone(), false)?)?;
        assert_eq!(text_pages(&v), ["Before.", "After."]);
        let text = format!("Before.\n\n:::pagebreak\n\n{PAGE}\n\n:::pagebreak\n\nAfter.");
        let v = e.compose(&book(&text, templates, false)?)?;
        assert_eq!(text_pages(&v), ["Before.", "The harbour.", "After."]);
    }
    Ok(())
}

#[test]
fn unassigned_text_ends_before_the_next_body_and_survives_undo() -> Result<()> {
    let e = engine()?;
    for templates in [json!([]), template(false), template(true)] {
        let original = format!("Before.\n\n{PAGE}");
        let mut session = e.session(book(&original, templates.clone(), false)?)?;
        let mut current = session.compose()?;
        let first = current.clone();
        let at = original.len();
        let more = "\n\nLater in the story.";
        let n = if templates.pointer("/0/frames/0/flow") == Some(&Value::Bool(false)) { 3 } else { 2 };
        assert_eq!(current.page_count(), n);
        for _ in 0..2 {
            current = session.edit(Edit::new(&current, 0, at..at, more))?.snapshot;
            assert_eq!(current.page_count(), n + 1);
            let fresh = e.compose(current.document())?;
            assert!(current.pages().eq(fresh.pages()));
            assert_eq!(current.diagnostics(), fresh.diagnostics());
            assert_eq!(text_pages(&current)[n], "Later in the story.");
            current = session.edit(Edit::new(&current, 0, at..at + more.len(), ""))?.snapshot;
            assert!(current.pages().eq(first.pages()));
            assert_eq!(current.diagnostics(), first.diagnostics());
        }
    }
    Ok(())
}

#[test]
fn the_final_fence_does_not_consume_the_page_limit() -> Result<()> {
    let mut e = engine()?;
    e.options_mut().max_pages = 1;
    let v = e.compose(&book(PAGE, json!([]), false)?)?;
    assert_eq!(text_pages(&v), ["The harbour."]);
    let text = format!("{PAGE}\n\nAfter.");
    assert!(matches!(e.compose(&book(&text, json!([]), false)?), Err(Error::Limit("pages"))));
    e.options_mut().max_pages = 2;
    let v = e.compose(&book(PAGE, template(false), false)?)?;
    assert_eq!(text_pages(&v), ["", "The harbour."]);
    assert!(v.page(0).unwrap().composed.is_some());
    assert!(v.page(1).unwrap().composed.is_none());
    Ok(())
}

#[test]
fn a_sheet_closes_the_preceding_band_and_keeps_both_columns() -> Result<()> {
    let e = engine()?;
    let text = format!("Before.\n\n{PAGE}\n\nAfter.");
    for templates in [json!([]), template(false), template(true)] {
        let v = e.compose(&book(&text, templates, true)?)?;
        for p in v.pages().filter(|p| p.composed.is_none()) {
            assert_eq!(p.columns.len(), 2);
            // The column with text keeps its occupied height. The
            // untouched neighbour ends at the same physical coordinate.
            let first = &p.columns[0];
            assert_eq!(first.flow_bounds.height, 40.);
            assert_eq!(first.used, 40.);
            assert_eq!(first.flow_bounds.bottom(), p.columns[1].flow_bounds.bottom());
            assert_eq!(p.fragments[first.fragments[0]].lines[0].bounds.y, first.flow_bounds.y);
            assert_eq!(p.columns[0].fragments.len(), 1);
            assert!(p.columns[1].fragments.is_empty());
        }
    }
    Ok(())
}
