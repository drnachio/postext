//! A direct child counts once in the parent, but a split through it
//! reopens every frame and keeps the original measured lines.
use super::{
    Edit, Value, book, id, json,
    proofs::{engine, input},
    resources::settings,
};
use postext_engine::Snapshot;

fn style(keep: bool) -> Value {
    let mut cfg = settings();
    cfg["page"]["height"]["value"] = json!(175);
    let list = cfg["calloutStyles"].as_array_mut().unwrap();
    list[0]["keepTogether"] = json!(false);
    let mut nested = list[0].clone();
    nested["id"] = json!("inner");
    nested["keepTogether"] = json!(keep);
    list.push(nested);
    cfg
}

fn wrap(body: &str) -> String {
    format!(":::callout{{type=\"inner\"}}\n{body}\n:::")
}

fn verses(n: usize) -> String {
    (1..=n).map(|i| format!("Verse {i}.")).collect::<Vec<_>>().join("\n\n")
}

fn check(v: &Snapshot, page: usize, first: usize, last: bool, height: f64) {
    let fragments = &v.page(page).unwrap().fragments;
    let (parent, outer) = fragments.iter().enumerate().find(|(_, f)| f.block == id(1)).unwrap();
    let inner = &fragments[parent + 1];
    assert_eq!(inner.block, id(2));
    assert_eq!(inner.parent, Some(parent));
    let inside = inner.callout.as_ref().unwrap();
    let frame = outer.callout.as_ref().unwrap();
    assert_eq!(frame.children, parent + 1..inside.children.end);
    assert_eq!(inside.children.start, parent + 2);
    assert_eq!(outer.bounds.height, height);
    assert_eq!(inner.bounds.height, height - 21.);
    assert_eq!(frame.body, inner.bounds);
    for f in [outer, inner] {
        assert_eq!((f.first_line, f.last), (first, last));
        assert_eq!(v.fragment_source(f), v.source(f.block));
    }
    for f in &fragments[inside.children.clone()] {
        assert_eq!(f.parent, Some(parent + 1));
        assert_eq!(f.bounds.x, inside.body.x);
    }
}

#[test]
fn a_split_inside_a_child_reopens_both_frames_after_an_edit() {
    let e = engine();
    let src = input(&wrap(&verses(7)));
    let mut session = e.session(book(&src, style(false))).unwrap();
    let a = session.compose().unwrap();
    check(&a, 0, 0, false, 102.);
    check(&a, 1, 5, true, 66.);
    let at = src.find("Verse").unwrap();
    let insert = "New context.\n\n";
    let b = session.edit(Edit::new(&a, 0, at..at, insert)).unwrap().snapshot;
    check(&b, 0, 0, false, 114.);
    check(&b, 1, 6, true, 66.);
    let fresh = e.compose(&book(&src.replacen("Verse", &format!("{insert}Verse"), 1), style(false))).unwrap();
    for (a, b) in b.pages().zip(fresh.pages()) {
        assert_eq!(a.fragments, b.fragments);
    }
    let back = session.edit(Edit::new(&b, 0, at..at + insert.len(), "")).unwrap().snapshot;
    check(&back, 0, 0, false, 102.);
    check(&back, 1, 5, true, 66.);
    check(&a, 0, 0, false, 102.);
    let kept = e.compose(&book(&src, style(true))).unwrap();
    assert_eq!(kept.locations(id(2)).len(), 1);
    check(&kept, 1, 0, true, 126.);
}

#[test]
fn each_continuation_checks_the_remaining_child_against_a_full_column() {
    let e = engine();
    let src = input(&wrap(&verses(35)));
    let kept = e.compose(&book(&src, style(true))).unwrap();
    check(&kept, 0, 0, false, 114.);
    check(&kept, 3, 20, false, 126.);
    check(&kept, 4, 27, true, 138.);
    assert_eq!(kept.diagnostic_count(), 1);
    assert_eq!(kept.diagnostic_callout(0).unwrap().overflow_px, 3.);
    let split = e.compose(&book(&src, style(false))).unwrap();
    check(&split, 4, 27, false, 114.);
    check(&split, 5, 33, true, 66.);
    assert_eq!(split.diagnostic_count(), 0);
}

#[test]
fn only_the_frame_being_split_owns_the_minimum() {
    let e = engine();
    let src = input(&wrap(&verses(15)));
    for (index, first, penultimate, last) in [(0, 13, 126., 66.), (1, 11, 102., 90.)] {
        let mut cfg = style(false);
        cfg["calloutStyles"][index]["splitMinLines"] = json!(4);
        let v = e.compose(&book(&src, cfg)).unwrap();
        check(&v, 1, 6, false, penultimate);
        check(&v, 2, first, true, last);
    }
}

#[test]
fn nested_text_and_footnote_stay_with_their_own_slice() {
    let body = format!("{}End.[^n]", "At sea the rowers sang. ".repeat(120));
    let src = format!("{}\n\n[^n]: A note.", input(&wrap(&wrap(&body))));
    let mut cfg = style(false);
    cfg["page"]["height"]["value"] = json!(275);
    let v = engine().compose(&book(&src, cfg)).unwrap();
    let child = v.locations(id(4));
    assert!(child.len() > 2);
    let mut first = 0;
    for (i, &here) in child.iter().enumerate() {
        let line = v.fragment(here).unwrap();
        assert_eq!(line.first_line, first);
        first += line.lines.len();
        let last = i + 1 == child.len();
        assert_eq!(line.last, last);
        let p = v.page(here.page).unwrap();
        assert_eq!(p.notes().count(), usize::from(last));
        let mut f = line;
        for index in (1..=3).rev() {
            f = &p.fragments[f.parent.unwrap()];
            assert_eq!(f.block, id(index));
            assert_eq!(f.first_line, line.first_line);
            assert_eq!(f.last, last);
        }
        assert!(f.parent.is_none());
    }
    assert_eq!(v.reading_order().filter(|i| i.id == id(4)).count(), 1);
}
