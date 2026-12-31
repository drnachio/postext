//! Inline resources use the typography and margins of their nearest box.
use super::{
    Edit, Value, book, json,
    proofs::{config, engine, input},
};
use postext_engine::{Snapshot, vdt::Object};

const GRID: &str = "| East | West |\n| --- | --- |\n| Bay | Bar |";

pub(super) fn settings() -> Value {
    let mut cfg = config(400, "");
    let style = cfg["calloutStyles"][0].as_object_mut().unwrap();
    style.remove("numbering");
    for key in ["marginTop", "marginBottom"] {
        style.insert(key.into(), json!({"value":6,"unit":"pt"}));
    }
    cfg
}

fn table(view: &Snapshot) -> (f64, f64) {
    let page = view.page(0).unwrap();
    let (f, t) = page
        .fragments
        .iter()
        .find_map(|f| match f.object.as_deref()? {
            Object::Table(t) => Some((f, t)),
            _ => None,
        })
        .unwrap();
    assert!(page.fragments[f.parent.unwrap()].callout.is_some());
    assert_eq!(f.bounds, t.bounds);
    (t.bounds.y, t.bounds.height)
}

fn top(view: &Snapshot, text: &str) -> f64 {
    view.page(0).unwrap().lines().find(|(_, l)| l.text() == text).unwrap().1.bounds.y
}

#[test]
fn the_line_gap_is_optional_and_never_replaces_authored_margins() {
    let e = engine();
    let src = input(&format!("Before.\n\n{GRID}\n\nBeyond."));
    let start = src.find(GRID).unwrap();
    let extra = "More.\n\n";
    for (mode, margin, y, next, after) in [
        ("around", 0, 74., 125., 152.),
        ("above", 0, 74., 113., 140.),
        ("disabled", 0, 62., 101., 128.),
        ("disabled", 19, 81., 139., 176.),
        ("around", 19, 81., 139., 176.),
    ] {
        let mut cfg = settings();
        if mode == "disabled" {
            cfg["layout"]["inlineResourceGapInBoxes"] = json!(false);
        } else {
            cfg["layout"]["inlineResourceGap"] = json!(mode);
        }
        cfg["calloutStyles"][0]["body"]["paragraphSpacing"] = json!({"value":margin,"unit":"pt"});
        let mut session = e.session(book(&src, cfg)).unwrap();
        let initial = session.compose().unwrap();
        assert_eq!(table(&initial), (y, 39.));
        assert_eq!(top(&initial, "Beyond."), next);
        assert_eq!(top(&initial, "After."), after);
        let changed = session.edit(Edit::new(&initial, 0, start..start, extra)).unwrap().snapshot;
        assert_eq!(table(&changed), (y + 12. + f64::from(margin), 39.));
        let fresh = e.compose(changed.document()).unwrap();
        assert!(changed.pages().eq(fresh.pages()));
        assert_eq!(changed.diagnostics(), fresh.diagnostics());
        let reverted = session.edit(Edit::new(&changed, 0, start..start + extra.len(), "")).unwrap().snapshot;
        assert!(reverted.pages().eq(initial.pages()));
        assert_eq!(reverted.diagnostics(), initial.diagnostics());
    }
}

#[test]
fn outer_margins_collapse_and_the_inner_leading_controls_rows_and_gaps() {
    let e = engine();
    let mut cfg = settings();
    let single = e.compose(&book(&input(GRID), cfg.clone())).unwrap();
    assert_eq!(table(&single), (50., 39.));
    assert_eq!(single.page(0).unwrap().fragments[1].bounds.height, 60.);
    let body = format!("Before.\n\n{GRID}\n\nBeyond.");
    cfg["calloutStyles"][0]["body"]["lineHeight"] = json!({"value":17,"unit":"pt"});
    let outer = e.compose(&book(&input(&body), cfg.clone())).unwrap();
    assert_eq!(table(&outer), (84., 49.));
    assert_eq!(top(&outer, "Beyond."), 150.);
    let mut inner = cfg["calloutStyles"][0].clone();
    inner["id"] = json!("inner");
    inner["body"]["lineHeight"]["value"] = json!(15);
    cfg["calloutStyles"].as_array_mut().unwrap().push(inner);
    let nested = e.compose(&book(&input(&format!(":::callout{{type=\"inner\"}}\n{body}\n:::")), cfg)).unwrap();
    assert_eq!(table(&nested), (92., 45.));
    assert_eq!(top(&nested, "Beyond."), 152.);
}

fn overflow(view: &Snapshot, src: &str, page: usize, excess: f64) {
    let findings = view.diagnostics();
    // The test face lacks the owl. Verify that even an earlier
    // unrelated warning leaves the sparse lookup at the right index.
    let index = usize::from(src.starts_with('🦉'));
    if index == 1 {
        assert_eq!(findings[0].code, "missing-glyphs");
        assert_eq!(view.diagnostic_callout(0), None);
    }
    assert_eq!(findings.len(), index + 1, "{src} {findings:?}");
    let issue = &findings[index];
    assert_eq!(issue.code, "calloutOverflow");
    assert_eq!(issue.page, Some(page));
    let source = issue.source.unwrap();
    let start = src.find(":::callout").unwrap();
    let end = src.rfind(":::").unwrap() + 3;
    assert_eq!(source.bytes(), start..end);
    assert_eq!(source.start.utf16, src[..start].encode_utf16().count());
    assert_eq!(source.end.utf16, src[..end].encode_utf16().count());
    assert_eq!(view.diagnostic(index).as_ref(), Some(issue));
    assert_eq!(view.diagnostic_line(index), None);
    let extra = view.diagnostic_callout(index).unwrap();
    assert_eq!(extra.column, 0);
    assert_eq!(extra.overflow_px, excess);
    assert!(view.diagnostic_callout(index + 1).is_none());
}

#[test]
fn no_legal_cut_reports_the_whole_source_and_keeps_both_minima() {
    let e = engine();
    let src = input("One.\n\nTwo.\n\nThree.");
    let mut cfg = settings();
    cfg["page"]["height"]["value"] = json!(93);
    cfg["calloutStyles"][0]["keepTogether"] = json!(false);
    let mut session = e.session(book(&src, cfg)).unwrap();
    let initial = session.compose().unwrap();
    overflow(&initial, &src, 1, 4.);
    assert_eq!(initial.page(1).unwrap().fragments[0].bounds.height, 57.);
    let at = src.find("Three.").unwrap();
    let insert = "More.\n\n";
    let next = session.edit(Edit::new(&initial, 0, at..at, insert)).unwrap().snapshot;
    assert_eq!(next.diagnostic_count(), 0);
    assert_eq!(next.diagnostic_callout(0), None);
    for page in [1, 2] {
        assert_eq!(next.page(page).unwrap().fragments[0].bounds.height, 45.);
    }
    let fresh = e.compose(next.document()).unwrap();
    assert!(next.pages().eq(fresh.pages()));
    assert_eq!(next.diagnostics(), fresh.diagnostics());
    let last = session.edit(Edit::new(&next, 0, at..at + insert.len(), "")).unwrap().snapshot;
    overflow(&last, &src, 1, 4.);
    let edited = session.edit(Edit::new(&last, 0, 0..0, "🦉 ")).unwrap().snapshot;
    overflow(&edited, &format!("🦉 {src}"), 1, 4.);
    overflow(&initial, &src, 1, 4.);
}

#[test]
fn only_the_unsplittable_remainder_overflows_even_when_keep_is_requested() {
    let e = engine();
    let text = (1..=18).map(|i| format!("Line {i}.")).collect::<Vec<_>>().join("\n\n");
    let src = input(&text);
    for keep in [false, true] {
        let mut cfg = settings();
        cfg["page"]["height"]["value"] = json!(127);
        cfg["calloutStyles"][0]["keepTogether"] = json!(keep);
        cfg["calloutStyles"][0]["splitMinLines"] = json!(5);
        let view = e.compose(&book(&src, cfg)).unwrap();
        overflow(&view, &src, 3, 30.);
        let boxes: Vec<_> = view
            .pages()
            .flat_map(|p| p.fragments.iter())
            .filter(|f| f.callout.is_some())
            .map(|f| f.bounds.height)
            .collect();
        assert_eq!(boxes, [81., 81., 117.]);
    }
}

#[test]
fn a_box_with_a_single_line_uses_the_same_tolerance_as_a_split_box() {
    let e = engine();
    let src = input("One.");
    for (height, warn) in [(73., false), (72.995, false), (72.98, true)] {
        let mut cfg = settings();
        cfg["page"]["height"]["value"] = json!(height);
        let view = e.compose(&book(&src, cfg)).unwrap();
        if warn {
            overflow(&view, &src, 1, 73. - height);
        } else {
            assert!(view.diagnostics().is_empty());
        }
    }
}

/// A float bypasses the inline row cutter. If its keep prevents any
/// split, report the actual excess on the face where the box landed.
#[test]
fn an_unsplittable_float_reports_its_excess_and_an_edit_clears_it() {
    let e = engine();
    let src = input("One.\n\nTwo.\n\nThree.");
    // The text frame runs from y=20 to y=73. The bottom slot also
    // reserves five points between the box and the foot of the column.
    for (placement, y, excess) in [("top", 20., 4.), ("auto", 20., 4.), ("bottom", 11., 9.)] {
        let mut cfg = settings();
        cfg["page"]["height"]["value"] = json!(93);
        cfg["calloutStyles"][0]["placement"] = json!(placement);
        cfg["calloutStyles"][0]["splitMinLines"] = json!(500);
        let mut session = e.session(book(&src, cfg)).unwrap();
        let initial = session.compose().unwrap();
        let on = initial.pages().find(|p| p.fragments.iter().any(|f| f.callout.is_some())).unwrap();
        let placed = on.fragments.iter().find(|f| f.callout.is_some()).unwrap();
        assert!(placed.floating, "{placement} {on:?}");
        assert_eq!(placed.bounds.height, 57.);
        assert_eq!(placed.bounds.y, y);
        overflow(&initial, &src, on.index, excess);
        let last = "\n\nThree.";
        let at = src.find(last).unwrap();
        let next = session.edit(Edit::new(&initial, 0, at..at + last.len(), "")).unwrap().snapshot;
        assert_eq!(next.diagnostic_count(), 0, "{placement} {:?}", next.diagnostics());
        assert_eq!(next.diagnostics(), e.compose(next.document()).unwrap().diagnostics());
        let again = session.edit(Edit::new(&next, 0, at..at, last)).unwrap().snapshot;
        overflow(&again, &src, on.index, excess);
        assert_eq!(initial.diagnostics(), again.diagnostics());
        assert!(initial.pages().eq(again.pages()));
    }
}
