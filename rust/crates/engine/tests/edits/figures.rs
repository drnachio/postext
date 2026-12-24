//! The last citation can fill the page that would otherwise receive
//! the illustration. The whole source through that anchor stays put.
use super::{CancellationToken, Chapter, Document, Edit, Error, Reflow, Snapshot, compare};
use postext_engine::OpenOptions;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

fn text() -> Value {
    serde_json::from_str::<Value>(include_str!("../../../../migration/composed/reflow.json")).unwrap()["text"].take()
}

fn book(config: &Value, n: usize, columns: usize, slot: &str, extra: &str) -> Document {
    let text = text();
    let unit = ["port", "old", "dawn"].map(|k| text[k].as_str().unwrap()).join("\n\n");
    let mut raw = std::iter::repeat_n(unit.as_str(), n).collect::<Vec<_>>().join("\n\n");
    match extra {
        "note" => raw.push_str("[^n]"),
        "break" => raw.push_str("\n\n:::pagebreak"),
        "heading" => raw.push_str("\n\n## El barco"),
        _ => (),
    }
    let mut config = config.clone();
    config["page"]["height"]["value"] = json!(176);
    if columns == 2 {
        config["layout"]["layoutType"] = json!("double");
        config["page"]["width"]["value"] = json!(332);
    }
    let mut catalog = Vec::new();
    for key in ["ship", "pier"].into_iter().take(1 + usize::from(extra == "pair")) {
        catalog.push(json!({"id":key,"kind":"svg","typeId":"figure",
            "svg":{"fileId":"ship.svg","width":100,"height":14},"placement":{"position":slot}}));
        raw.push_str(&format!("\n\n::resource{{id=\"{key}\"}}"));
    }
    raw.push_str("\n\nPor la mañana.");
    if extra == "note" {
        raw.push_str("\n\n[^n]: En la costa.")
    }
    let manifest = json!({"name":"Puerto","version":1,"id":"puerto","configVersion":29,
        "locale":"es","markdown":"one.md","config":config,"resources":catalog});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='14'/>";
    let files = BTreeMap::from([("ship.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", raw)], files).unwrap()
}

fn assert_slots(v: &Snapshot, slots: &[(usize, usize, f64)]) {
    assert!(v.statistics().converged);
    assert!(!v.diagnostics().iter().any(|d| d.code == "float-convergence"));
    let mut figures = v.pages().flat_map(|p| p.floats().map(move |f| (p, f)));
    for (i, &(page, column, y)) in slots.iter().enumerate() {
        let (p, f) = figures.next().unwrap();
        assert_eq!((p.index, f.column), (page, column));
        assert_eq!(f.anchor.as_deref(), Some(["ship", "pier"][i]));
        assert!((f.bounds.y - y).abs() < 0.00001);
        assert!((f.bounds.height - 44.41).abs() < 0.00001);
        assert_eq!(v.locations(f.block)[0].page, page);
        assert_eq!(v.anchor(f.anchor.as_deref().unwrap()), Some(f.block));
        assert!(p.fragments.iter().all(|other| other.block == f.block || !other.bounds.intersects(f.bounds)));
    }
    assert!(figures.next().is_none());
}

#[test]
fn an_anchor_has_priority_over_its_own_float_and_the_next_one() {
    let (engine, config) = super::rejoin::setup();
    for position in ["auto", "top", "bottom"] {
        let top = if position == "bottom" { 115.59 } else { 16. };
        for columns in [1, 2] {
            let view = engine.compose(&book(&config, 8, columns, position, "")).unwrap();
            let page = 4 / columns;
            assert_eq!(view.page_count(), page + 1);
            assert_slots(&view, &[(page, 0, top)]);
            assert_eq!(view.page(page - 1).unwrap().lines().last().unwrap().1.text(), "Por la mañana.");
            let view = engine.compose(&book(&config, 8, columns, position, "pair")).unwrap();
            let second = (if columns == 1 { 5 } else { 2 }, columns - 1, top);
            assert_eq!(view.page_count(), second.0 + 1);
            assert_slots(&view, &[(page, 0, top), second]);
        }
    }
}

#[test]
fn nearby_slots_respect_a_footnote_heading_and_manual_break() {
    let (engine, config) = super::rejoin::setup();
    for (groups, extra, page, y) in
        [(7, "", 3, 112.), (9, "", 4, 112.), (8, "heading", 4, 80.), (8, "break", 4, 16.), (8, "note", 4, 64.)]
    {
        let view = engine.compose(&book(&config, groups, 1, "top", extra)).unwrap();
        assert_slots(&view, &[(page, 0, y)]);
        if extra == "note" {
            let p = view.page(page).unwrap();
            assert!(!p.note_areas.is_empty());
            assert!(p.lines().any(|(_, l)| l.text().contains("costa")));
        }
    }
}

#[test]
fn cancelled_and_reversed_edits_retain_the_correct_anchor_and_figure() {
    let (engine, config) = super::rejoin::setup();
    let doc = book(&config, 8, 1, "auto", "pair");
    let mut session = engine.session(doc).unwrap();
    let initial = session.compose().unwrap();
    let text = text();
    let old = text["old"].as_str().unwrap();
    let new = text["new"].as_str().unwrap();
    let at = initial.document().chapter(0).unwrap().source.text().match_indices(old).nth(2).unwrap().0;
    let token = CancellationToken::new();
    let cancel = session.edit_with(Edit::new(&initial, 0, at..at + old.len(), new), &token, |event| {
        if event.page.is_some_and(|p| p.index == 4) {
            token.cancel()
        }
    });
    assert_eq!(cancel.unwrap_err(), Error::Cancelled);
    assert_eq!(session.document().revision(), initial.revision());
    let mut view = initial.clone();
    for (from, to) in [(old, new), (new, old)] {
        let update = session.edit(Edit::new(&view, 0, at..at + from.len(), to)).unwrap();
        assert_eq!(update.reflow, Reflow::Publication);
        view = update.snapshot;
        assert_slots(&view, &[(4, 0, 16.), (5, 0, 16.)]);
        compare(&engine, &view);
    }
    assert!(view.pages().eq(initial.pages()));
}

#[test]
fn legends_and_cells_follow_the_numbers_they_cite() {
    let engine = super::engine();
    let picture = |id: &str, caption: &str| {
        json!({"id":id,"kind":"svg","typeId":"figure","caption":caption,
            "svg":{"fileId":"ship.svg","width":100,"height":14}})
    };
    let cell = |text: &str| json!({"content":text});
    let catalog = json!([
        picture("late", "A late one."),
        picture("ship", "A ship."),
        picture("pier", "Not as :ref{#ship}."),
        {"id":"count","kind":"table","typeId":"table","caption":"Beside :ref{#ship}.","note":"From :ref{#ship}.",
            "table":{"model":{"rows":[[cell("Head"),cell("As in :ref{#ship}")]],"headerRowCount":0}}}
    ]);
    let manifest = json!({"name":"Port","version":2,"id":"port","configVersion":29,"locale":"en","config":{},
        "chapters":[{"file":"0.md","title":""},{"file":"1.md","title":""}],"resources":catalog});
    let first = "The port is old. See :ref{#ship} there.";
    let chapters = [first, "The pier is new. See :ref{#pier} and :ref{#count}."];
    let chapters = chapters.iter().enumerate().map(|(i, s)| Chapter::new(format!("{i}.md"), "", *s)).collect();
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='14'/>";
    let files = BTreeMap::from([("ship.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    let doc = OpenOptions::default().from_parts(manifest, chapters, files).unwrap();
    let mut session = engine.session(doc).unwrap();
    let texts = |v: &Snapshot| {
        let lines = v.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter());
        lines.map(|l| l.line.text.to_string()).collect::<Vec<_>>().join(" ")
    };
    let mut view = session.compose().unwrap();
    assert_eq!(texts(&view).matches("Fig.\u{a0}1").count(), 5, "{}", texts(&view));
    // Another figure comes first, and then goes away.
    let at = first.find(" See").unwrap();
    let word = " First :ref{#late}.";
    for (range, new, ship) in [(at..at, word, "Fig.\u{a0}2"), (at..at + word.len(), "", "Fig.\u{a0}1")] {
        view = session.edit(Edit::new(&view, 0, range, new)).unwrap().snapshot;
        assert_eq!(texts(&view).matches(ship).count(), 5, "{}", texts(&view));
        compare(&engine, &view);
    }
}
