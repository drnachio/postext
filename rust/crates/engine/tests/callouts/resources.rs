//! Inline resources use the typography and margins of their nearest box.
use super::{
    Edit, Value, book, json,
    proofs::{config, engine, input},
};
use postext_engine::{Snapshot, vdt::Object};

const GRID: &str = "| East | West |\n| --- | --- |\n| Bay | Bar |";

fn settings() -> Value {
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
