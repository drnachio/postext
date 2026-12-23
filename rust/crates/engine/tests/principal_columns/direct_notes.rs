//! A short note stays with its caller without evicting earlier paragraphs.
use super::{book, engine};
use postext_engine::Edit;

fn story(n: usize, caller: &str, tail: usize, second: bool) -> String {
    let mut body = (1..=n).map(|i| format!("Bay {i}.\n\n")).collect::<String>();
    body.push_str(caller);
    for i in 1..=tail {
        body.push_str(&format!("\n\nHill {i}."));
    }
    body.push_str("\n\n[^n]: At the coast.");
    if second {
        body.push_str("\n\n[^m]: An older note.");
    }
    body
}

#[test]
fn the_eighth_paragraph_stays_when_the_ninth_takes_a_note() {
    let e = engine();
    for layout in ["single", "double", "multiple"] {
        for (caller, pair) in [("Road[^n].", false), ("Road[^n] near the sea[^m].", true)] {
            let d = book(layout, true, &story(8, caller, 12, pair));
            let v = e.compose(&d).unwrap();
            let p = v.page(0).unwrap();
            assert_eq!(p.columns[0].used, 104., "{layout}");
            let (page, slot) = if layout == "single" { (1, 0) } else { (0, 1) };
            let p = v.page(page).unwrap();
            assert_eq!(p.note_areas.len(), 1);
            assert_eq!(p.note_areas[0].column, slot);
            if !pair {
                assert_eq!(p.columns[slot].used, 91.);
            }
            assert!(p.fragments[p.columns[slot].fragments[0]].lines[0].text().starts_with("Road1"));
        }
    }
}

#[test]
fn a_terminal_call_preserves_the_eighth_row_after_an_insertion() {
    let e = engine();
    let d = book("double", true, &story(7, "Road[^n].", 0, false));
    let mut session = e.session(d).unwrap();
    let before = session.compose().unwrap();
    let v = session.edit(Edit::new(&before, 0, 0..0, "New context.\n\n")).unwrap().snapshot;
    let p = v.page(0).unwrap();
    assert_eq!(p.columns[0].used, 104.);
    assert_eq!(p.columns[1].used, 13.);
    assert_eq!(p.note_areas.len(), 1);
    assert_eq!(p.note_areas[0].column, 1);
    let restored = session.edit(Edit::new(&v, 0, 0..14, "")).unwrap().snapshot;
    for state in [&before, &restored] {
        assert_eq!(state.page(0).unwrap().columns[0].used, 91.);
        assert_eq!(state.page(0).unwrap().note_areas[0].column, 1);
    }
}

#[test]
fn the_common_closing_cut_can_reach_below_the_foot_of_one_column() {
    use postext_engine::{Chapter, Document};
    let mut cfg = book("multiple", true, "").config().clone();
    cfg["headings"]["balancing"]["enabled"] = true.into();
    for (count, used, limits) in [(8, [91., 91., 91.], [91., 91., 91.]), (9, [104., 91., 91.], [104., 102.5, 104.])] {
        let text = story(count, "Road[^n].", 12, false);
        let doc = Document::book("Foot", "en", vec![Chapter::new("x.md", "", text)], cfg.clone()).unwrap();
        let s = engine().compose(&doc).unwrap();
        assert_eq!(s.page_count(), 1);
        let p = s.page(0).unwrap();
        assert_eq!(p.note_areas.len(), 1);
        assert_eq!(p.note_areas[0].column, 1);
        for (c, slot) in p.columns.iter().enumerate() {
            assert_eq!(slot.used, used[c]);
            assert_eq!(slot.flow_bounds.height, limits[c]);
        }
    }
}

#[test]
fn the_exchange_baseline_remembers_the_measured_row_before_a_vertical_cut() {
    use postext_engine::{Chapter, Document};
    let mut cfg = book("double", true, "").config().clone();
    cfg["page"]["height"] = serde_json::json!({"value":540,"unit":"pt"});
    cfg["page"]["width"] = serde_json::json!({"value":162,"unit":"pt"});
    cfg["layout"]["writingMode"] = "vertical-rl".into();
    let text = "The last light shone across the bay. ".repeat(24);
    let doc = Document::book("Turned", "en", vec![Chapter::new("x.md", "", text)], cfg).unwrap();
    let s = engine().compose(&doc).unwrap();
    let p = s.page(0).unwrap();
    let first = &p.fragments[0];
    let fragment = &p.fragments[1];
    let row = &fragment.lines[0];
    assert_eq!(fragment.first_line, first.lines.len());
    assert_eq!(fragment.first_line, 9);
    let y = fragment.first_line as f64 * row.line.height;
    let base = row.line.alphabetic_baseline();
    let expected = (y + base) - y;
    assert_ne!(expected, base);
    assert_eq!(row.exchange_baseline(s.fonts()), expected);
    assert_eq!(row.baseline(), row.bounds.x + row.line.baseline);
    let local = postext_engine::PlacedLine::new(row.bounds, row.line.clone(), row.role);
    for i in 0..row.line.glyphs.len() {
        assert_eq!(row.glyph_origin(i), local.glyph_origin(i));
    }
}
