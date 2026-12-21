//! Division of the book, source identity and transitions back to normal flow.
use postext_engine::{
    Chapter, Document, Edit, Engine, Rect, Snapshot,
    vdt::{BlankReason, Decoration, LineRole},
};
use serde_json::{Value, json};
use std::sync::Arc;

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (name, data) in [
        ("EB Garamond", include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice()),
        ("EB Garamond", include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice()),
        ("Open Sans", include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf").as_slice()),
        ("Open Sans", include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf").as_slice()),
    ] {
        engine.register_font(name, data).unwrap();
    }
    engine
}
fn pt(n: usize) -> Value {
    json!({"unit":"pt","value":n})
}
fn settings() -> Value {
    json!({"page":{"width":pt(360),"height":pt(246),"dpi":72,
        "margins":{"top":pt(18),"right":pt(18),"bottom":pt(18),"left":pt(18)}},
        "layout":{"layoutType":"double"},
        "header":{"elements":[]},"footer":{"elements":[{"kind":"text","id":"running","content":"{pageNumber}/{totalPages} {partNumber} {partTitle}"}]},
        "parts":{"margins":{"top":pt(60),"right":pt(24),"bottom":pt(12),"left":pt(30)}},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":pt(12),"lineHeight":pt(16),
            "firstLineIndent":pt(0),"textAlign":"left","hyphenation":{"enabled":false}}})
}
fn book(text: &str) -> Document {
    Document::markdown(text).with_config(settings()).unwrap()
}
fn body(v: &Snapshot) -> Vec<&str> {
    v.pages()
        .flat_map(|p| {
            p.lines().filter_map(|(f, l)| {
                (p.part_opener().is_none_or(|part| f.block != part.block) && l.role == LineRole::Body)
                    .then_some(l.text())
            })
        })
        .collect()
}
fn footer(v: &Snapshot, n: usize) -> &str {
    let page = v.page(n).unwrap();
    page.decorations
        .iter()
        .zip(page.decoration_sources.iter())
        .find_map(|(dec, origin)| match (dec, origin) {
            (Decoration::Text(l), postext_engine::vdt::DecorationSource::Footer(_)) => Some(l.text()),
            _ => None,
        })
        .unwrap()
}
fn fresh(e: &Engine, v: &Snapshot) {
    let built = e.compose(v.document()).unwrap();
    assert_eq!(v.page_number_restarts(), built.page_number_restarts());
    assert_eq!(v.diagnostics(), built.diagnostics());
    assert!(v.pages().eq(built.pages()));
}

#[test]
fn the_title_is_relative_to_the_fence_and_shared_with_its_running_marks() {
    let source = "Preface 🦉.\n\n:::part{number=\" III \" title=\"  River 🦉 flows  \" style=blue palette=\"band=#BAD; bad=abcd, other: 0077AA band:#abc12388\"}\n:::\n\nFinal.";
    let engine = engine();
    let mut s = engine.session(book(source)).unwrap();
    let old = s.compose().unwrap();
    assert_eq!(old.page_count(), 4);
    let p = old.page(2).unwrap();
    assert_eq!(p.content, Rect::new(30., 60., 306., 174.));
    assert_eq!(p.columns.len(), 1);
    let op = p.part_opener().unwrap();
    assert_eq!(&*op.number, "III");
    assert_eq!(&*op.title, "River 🦉 flows");
    assert_eq!(op.style.as_deref(), Some("blue"));
    assert_eq!(op.palette.len(), 2);
    assert_eq!(&*op.palette["band"], "#abc12388");
    assert_eq!(&*op.palette["other"], "#0077aa");
    assert!(old.part_title_source(0).is_none());
    for page in [1, 2, 3] {
        assert!(Arc::ptr_eq(p.part.as_ref().unwrap(), old.page(page).unwrap().part.as_ref().unwrap()));
        assert_eq!(old.page(page).unwrap().part_opener().is_some(), page == 2);
        let source_range = old.part_title_source(page).unwrap();
        assert_eq!(&source[source_range.bytes()], "River 🦉 flows");
        assert_eq!(source_range.start.utf16, source[..source_range.start.utf8].encode_utf16().count());
    }
    assert_eq!(old.page(1).unwrap().blank_reason, Some(BlankReason::Parity));
    assert_eq!(footer(&old, 1), "2/4 III River 🦉 flows");
    let change = s.edit(Edit::new(&old, 0, 0..7, "First preface")).unwrap();
    let moved = &change.snapshot;
    assert_eq!(moved.part_title_source(3).unwrap().start.utf8, old.part_title_source(3).unwrap().start.utf8 + 6);
    assert!(Arc::ptr_eq(&old.retain_page(2).unwrap(), &moved.retain_page(2).unwrap()));
    fresh(&engine, moved);
    let update = s.edit(Edit::new(moved, 0, moved.part_title_source(2).unwrap().bytes(), "Gardens")).unwrap();
    for page in 1..4 {
        assert!(update.damage.iter().any(|d| d.page == page));
        assert!(footer(&update.snapshot, page).ends_with("III Gardens"));
    }
    assert_eq!(footer(&old, 3), "4/4 III River 🦉 flows");
    fresh(&engine, &update.snapshot);
}

#[test]
fn empty_dividers_hold_folios_without_a_trailing_leaf() {
    let e = engine();
    let divider = ":::part{number=\"4\"}\n:::";
    let source = format!("One.\n\n:::numbering{{startAt=13 format=upper-roman}}\n\n{divider}\n\n{divider}");
    let v = e.compose(&book(&source)).unwrap();
    assert_eq!(v.pages().map(|p| &*p.label).collect::<Vec<_>>(), ["1", "2", "XIII", "XIV", "XV"]);
    assert_eq!(v.page_number_restarts(), [2]);
    for n in [2, 4] {
        assert!(v.page(n).unwrap().part_opener().is_some());
        assert_eq!(&source[v.part_title_source(n).unwrap().bytes()], ":::part{number=\"4\"}");
    }
    let v = e.compose(&book(&format!(":::numbering{{start=13}}\n\n{divider}"))).unwrap();
    assert_eq!(v.page_count(), 1);
    assert_eq!(&*v.page(0).unwrap().label, "1");
}

#[test]
fn hidden_parts_wait_for_following_content_and_never_split_a_column_run() {
    let e = engine();
    for page in ["false", "No", "OFF", "0"] {
        let v = e
            .compose(&book(&format!(
                "One.\n\n:::part{{number=I title=\"Water\" page=\"{page}\"}}\nNot printed.\n:::\n\nTwo."
            )))
            .unwrap();
        assert_eq!(v.page_count(), 1);
        assert_eq!(body(&v), ["One.", "Two."]);
        let p = v.page(0).unwrap();
        assert_eq!(p.columns[1].fragments.len(), 1);
        assert!(p.part_opener().is_none());
        assert_eq!(footer(&v, 0), "1/1 I Water");
    }
    let v = e.compose(&book("One.\n\n:::part{title=\"Later\" page=false}\n:::")).unwrap();
    assert!(v.page(0).unwrap().part.is_none());
}

#[test]
fn a_part_uses_one_unbalanced_frame_then_returns_to_the_book() {
    let e = engine();
    let paragraphs = (1..=13).map(|i| format!("Paragraph {i}.")).collect::<Vec<_>>();
    let v =
        e.compose(&book(&format!(":::part{{title=\"Source\"}}\n{}\n:::\n\nFinal.", paragraphs.join("\n\n")))).unwrap();
    assert_eq!(v.page_count(), 3);
    let opener = v.page(0).unwrap();
    assert_eq!(opener.columns[0].flow_bounds.height, 174.);
    assert_eq!(opener.columns[0].fragments.len(), 10);
    let rest = v.page(1).unwrap();
    assert_eq!(rest.columns[0].fragments.len(), 2);
    assert_eq!(rest.columns[1].fragments.len(), 1);
    assert_eq!(rest.columns[0].flow_bounds.height, 32.);
    assert_eq!(body(&v)[..13], paragraphs);
    assert_eq!(body(&v)[13], "Final.");
}

#[test]
fn manual_breaks_keep_capacity_and_automatic_boundaries_use_the_last_grid_row() {
    let e = engine();
    for n in [1, 2, 7, 13, 14, 25] {
        let prefix = "Text.\n\n".repeat(n);
        for (marker, height) in [(":::pagebreak", 210.), (":::part{title=\"End\"}\n:::", n.div_ceil(2) as f64 * 16.)] {
            let v = e.compose(&book(&format!("{prefix}{marker}"))).unwrap();
            assert_eq!(v.page(0).unwrap().columns[0].flow_bounds.height, height);
            assert_eq!(v.page(0).unwrap().columns[1].flow_bounds.height, height);
            assert_eq!(body(&v).len(), n);
        }
    }
}

#[test]
fn a_divider_in_a_later_chapter_restores_the_original_body_and_list_style() {
    let e = engine();
    let mut cfg = settings();
    cfg["parts"]["bodyStyle"] = json!({"fontFamily":"Open Sans","fontSize":pt(15),"lineHeight":pt(19),
        "numberColor":{"hex":"#006677"},"orderedLists":{"numberFormat":"upper-roman","separator":")"}});
    let source = ":::part{title=\"The valley\"}\n1. A list\n2. Another item\n:::\n\n1. Last";
    let d = Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("one.md", "One", "Preamble."), Chapter::new("two.md", "Two", source)],
        cfg,
    )
    .unwrap();
    let v = e.compose(&d).unwrap();
    assert_eq!(v.part_title_source(2).unwrap().chapter, 1);
    let labels: Vec<_> =
        v.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.role == LineRole::Marker).map(|(_, l)| l.text()).collect();
    assert_eq!(labels, ["I)", "II)", "1."]);
    let h: Vec<_> = v
        .pages()
        .flat_map(|p| p.lines())
        .filter(|(f, l)| matches!(f.role, postext_engine::vdt::Role::ListItem(_)) && l.role == LineRole::Body)
        .map(|(_, l)| l.bounds.height)
        .collect();
    assert_eq!(h, [19., 19., 16.]);
}
