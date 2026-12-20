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

fn forward(n: usize) -> (usize, Value) {
    (n, json!({"overflow":{"continueIn":"next-page","mark":false}}))
}
#[test]
fn the_answer_space_follows_the_text_only_if_there_is_a_remainder_without_it() {
    for (count, lines, answer) in [
        (3, vec![3], 0),
        (4, vec![2, 2], 0),
        (6, vec![3, 3], 0),
        (7, vec![5, 2], 1),
        (9, vec![6, 3], 1),
        (10, vec![6, 2, 2], 1),
        (32, vec![6, 6, 6, 6, 6, 2], 5),
    ] {
        let view = stack(290., &[forward(count), reserved(0, 126)], false).compose().unwrap();
        assert_eq!(view.page_count(), lines.len());
        let mut words = vec![];
        for (page, n) in lines.into_iter().enumerate() {
            let sheet = view.page(page).unwrap();
            assert_eq!(sheet.lines().count(), n);
            let blank = frame(&view, page, "b");
            assert_eq!(blank.rect.height, if page == answer { 126. } else { 0. });
            assert_eq!(blank.overflow, 0.);
            assert!(view.frame_source(page, "b").is_none());
            assert_eq!(view.frame_predecessor(page, "a").map(|(p, _)| p.index), page.checked_sub(1));
            assert_eq!(
                view.frame_successor(page, "a").map(|(p, _)| p.index),
                (page + 1 < view.page_count()).then_some(page + 1)
            );
            words.extend(sheet.lines().map(|(_, l)| l.line.text.to_string()));
        }
        assert_eq!(words, (1..=count).map(|k| format!("a{k}")).collect::<Vec<_>>());
    }
}

#[test]
fn an_empty_sender_keeps_its_address_and_the_other_stories_share_its_room() {
    let tail = (1, json!({"height":px(180),"minHeight":px(104)}));
    let v = stack(352., &[reserved(1, 169), forward(12), tail], false).compose().unwrap();
    let sender = frame(&v, 0, "b");
    assert_eq!((sender.rect.height, sender.fragments.len()), (0., 0));
    assert!(v.frame_source(0, "b").is_none());
    let (page, receiver) = v.frame_successor(0, "b").unwrap();
    assert_eq!(page.index, 1);
    assert_eq!((receiver.rect.y, receiver.rect.height), (83., 352.));
    assert_eq!(v.frame_predecessor(1, "b").unwrap().1.id, sender.id);
    assert_eq!(v.page(1).unwrap().lines().count(), 8);
    assert_eq!(v.page(2).unwrap().lines().count(), 4);
    assert_eq!(frame(&v, 0, "a").rect.height, 164.5);
    assert_eq!(frame(&v, 0, "c").rect.y, 259.5);
    assert_eq!(frame(&v, 1, "a").rect.height, 0.);
}
#[test]
fn simultaneous_senders_reconsider_the_first_cut_and_stop_if_a_receiver_cannot_advance() {
    let v = stack(373., &[forward(19), forward(17)], false).compose().unwrap();
    assert_eq!(v.page_count(), 2);
    assert_eq!(frame(&v, 0, "a").rect.height, 222.5);
    assert_eq!(frame(&v, 0, "b").rect.height, 138.5);
    assert_eq!(v.page(0).unwrap().lines().count(), 8);
    assert_eq!(v.page(1).unwrap().lines().count(), 28);
    for name in ["a", "b"] {
        let (p, f) = v.frame_successor(0, name).unwrap();
        assert_eq!(p.index, 1);
        assert!(f.overflow > 0.);
        assert_eq!(f.scale, 0.9);
        assert!(v.frame_successor(1, name).is_none());
    }
}
#[test]
fn editing_a_stack_and_cancelling_a_pending_turn_preserve_source_and_revisions() {
    use postext_engine::{CancellationToken, Error};
    let make = |n| stack(290., &[forward(n), reserved(0, 126)], false);
    let mut session = make(33);
    let old = session.compose().unwrap();
    let start = old.frame_source(0, "a").unwrap().start.utf8;
    let edit = Edit::new(&old, 0, start..start + 2, "a1  \nextra");
    let token = CancellationToken::new();
    let result = session.edit_with(edit.clone(), &token, |event| {
        if event.page.is_some_and(|p| p.index == 1) {
            token.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let update = session.edit(edit).unwrap();
    assert!(update.damage.iter().any(|d| d.page == 6));
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    let fresh = engine.compose(update.snapshot.document()).unwrap();
    assert!(fresh.pages().eq(update.snapshot.pages()));
    assert_eq!(fresh.diagnostics(), update.snapshot.diagnostics());
    assert_eq!(fresh.page_count(), 7);
    assert_eq!(old.page_count(), 6);
    assert_eq!(old.page(5).unwrap().lines().count(), 3);
    assert_eq!(fresh.page(6).unwrap().lines().count(), 2);
}
