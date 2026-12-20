//! Stack fitting uses template order. A reserved empty slot has a
//! minimum size even when it has no story, glyphs or source range.
use postext_engine::{Chapter, ComposedFrame, Document, Edit, Engine, Session, Snapshot};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn px(value: impl Into<Value>) -> Value {
    json!({"unit":"px","value":value.into()})
}

fn stack(height: f64, members: &[(usize, Value)], reverse: bool) -> Session {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    let mut names = vec![];
    let mut frames = vec![];
    let mut stories = vec![];
    for (i, (n, options)) in members.iter().enumerate() {
        let name = char::from(b'a' + i as u8).to_string();
        let mut frame = options.clone();
        frame["name"] = json!(name);
        frames.push(frame);
        if *n > 0 {
            let words = (1..=*n).map(|k| format!("{name}{k}")).collect::<Vec<_>>().join("  \n");
            stories.push(format!(":::frame{{slot={name}}}\n{words}\n:::"));
        }
        names.push(name);
    }
    if reverse {
        stories.reverse();
    }
    let source = format!("::::page{{template=p}}\n{}\n::::", stories.join("\n\n"));
    let group = json!({"name":"stack","kind":"stack","gap":px(12),"frames":names,
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(119),"y":px(83)},
            "size":{"width":px(650),"height":px(height)}}});
    let config = json!({
        "page":{"width":px(1200),"height":px(1560)},"header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"single"},
        "bodyText":{"textAlign":"left","fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
            "firstLineIndent":px(0),"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","groups":[group],"frames":frames}]
    });
    engine.session(Document::book("Atlas", "en", vec![Chapter::new("x.md", "", source)], config).unwrap()).unwrap()
}
fn frame<'a>(v: &'a Snapshot, page: usize, name: &str) -> &'a ComposedFrame {
    v.page(page).unwrap().composed.as_ref().unwrap().frame(name).unwrap()
}
fn metrics(v: &Snapshot, name: &str) -> (f64, f64, f64, f64) {
    let f = frame(v, 0, name);
    (f.rect.y, f.rect.height, f.scale, f.overflow)
}
fn reserved(n: usize, h: i32) -> (usize, Value) {
    (n, json!({"height":px(h)}))
}

#[test]
fn redistribution_changes_prior_boxes_but_visits_each_scale_only_in_template_order() {
    for reverse in [false, true] {
        let v = stack(442., &[reserved(1, 169), (5, json!({})), reserved(1, 169)], reverse).compose().unwrap();
        assert_eq!(metrics(&v, "a"), (83., 104., 1., 65.));
        assert_eq!(metrics(&v, "b"), (199., 210., 1., 0.));
        assert_eq!(metrics(&v, "c"), (421., 104., 0.9, 65.));
        assert_eq!(v.diagnostics().iter().filter(|d| d.code == "frame-overflow").count(), 2);
    }
}
#[test]
fn weights_priorities_and_pins_determine_the_available_height() {
    let first = (1, json!({"height":px(182),"shrink":2}));
    let second = (1, json!({"height":px(182),"shrink":1}));
    let target = (5, json!({}));
    let v = stack(430., &[first.clone(), target.clone(), second.clone()], false).compose().unwrap();
    assert_eq!(metrics(&v, "a"), (83., 70., 0.9, 112.));
    assert_eq!(metrics(&v, "c"), (387., 126., 0.9, 56.));
    let mut late = second;
    late.1["priority"] = json!(3);
    let v = stack(430., &[first, target, late], false).compose().unwrap();
    assert!((metrics(&v, "a").1 - 37.8).abs() < 1e-8);
    assert!((metrics(&v, "c").1 - 158.2).abs() < 1e-8);
    let pin = |h: i32| (1, json!({"pin":true,"height":px(h)}));
    let v = stack(367., &[pin(113), reserved(1, 169), (2, json!({})), pin(141)], false).compose().unwrap();
    assert_eq!(metrics(&v, "b"), (236., 118., 1., 51.));
    assert_eq!(metrics(&v, "c"), (366., 84., 1., 0.));
}
#[test]
fn a_box_can_grow_before_shrinking_text_and_the_foot_has_a_half_pixel_tolerance() {
    let growing = (4, json!({"height":px(92),"maxHeight":px(236)}));
    let v = stack(299., &[growing, (2, json!({}))], false).compose().unwrap();
    assert_eq!(metrics(&v, "a"), (83., 168., 1., 0.));
    assert_eq!(metrics(&v, "b"), (263., 84., 1., 0.));
    for h in [265., 264.77, 264.5] {
        let v = stack(h, &[reserved(1, 169), (2, json!({}))], false).compose().unwrap();
        assert_eq!(metrics(&v, "a"), (83., 169., 1., 0.));
        assert_eq!(metrics(&v, "b"), (264., 84., 1., 0.));
    }
}
#[test]
fn an_edit_that_squeezes_an_empty_slot_emits_the_same_warning_as_fresh_layout() {
    let make = |n| stack(180., &[(n, json!({"fit":{"shrinkText":false}})), reserved(0, 126)], false);
    let mut session = make(1);
    let old = session.compose().unwrap();
    assert_eq!(metrics(&old, "b"), (137., 126., 1., 0.));
    let p = old.frame_source(0, "a").unwrap().start.utf8;
    let update = session.edit(Edit::new(&old, 0, p..p + 2, "a1  \na2")).unwrap();
    let fresh = make(2).compose().unwrap();
    assert_eq!(metrics(&fresh, "b"), (179., 84., 1., 42.));
    assert!(frame(&fresh, 0, "b").fragments.is_empty());
    assert_eq!(fresh.diagnostics().iter().filter(|d| d.code == "frame-overflow").count(), 1);
    assert!(fresh.pages().eq(update.snapshot.pages()));
    assert_eq!(fresh.diagnostics(), update.snapshot.diagnostics());
    assert_eq!(metrics(&old, "b").3, 0.);
}
