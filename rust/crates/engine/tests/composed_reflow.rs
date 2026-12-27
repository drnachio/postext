//! What was done to a composed page so that it holds its text, and what
//! would make a frame hold the rest.
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, px};
use postext_engine::{FitChange, FitStep, ReflowChange, Snapshot};
use serde_json::{Value, json};

fn at(x: f64, y: f64) -> Value {
    json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(y)}})
}

fn template(id: &str, frames: Value) -> Value {
    json!({"id":id,"area":"trim","frames":frames})
}

fn page(templates: Value, slots: &[(&str, &str)]) -> Snapshot {
    let body: String = slots.iter().map(|(name, text)| format!(":::frame{{slot={name}}}\n{text}\n:::\n\n")).collect();
    pages::view(&format!("::::page{{template=p}}\n{body}::::"), json!({"pageTemplates":templates}), &[])
}

#[test]
fn an_overset_frame_says_what_was_tried_and_what_would_fit() {
    let low = json!([{"name":"a","width":px(300.),"height":px(48.),"placement":at(60., 60.)}]);
    let tall = json!([{"name":"a","width":px(300.),"height":px(200.),"placement":at(60., 60.)}]);
    let view = page(json!([template("p", low), template("q", tall)]), &[("a", STORY)]);
    let [notice] = &view.overset_notices()[..] else { panic!() };
    assert_eq!((&*notice.frame, &*notice.path, notice.scale), ("a", "/pageTemplates/0/frames/0", 0.9));
    assert_eq!(notice.steps[..], [FitStep::Free, FitStep::Text]);
    let has = |test: fn(&FitChange) -> bool| notice.changes.iter().any(test);
    assert!(has(|c| matches!(c, FitChange::Text { scale, .. } if *scale < 0.9)));
    assert!(has(|c| matches!(c, FitChange::Highest { path, .. } if path.ends_with("/maxHeight"))));
    assert!(has(|c| matches!(c, FitChange::Continue { .. })));
    assert!(has(|c| matches!(c, FitChange::Template { id } if &**id == "q")));
    assert!(has(|c| matches!(c, FitChange::Shorter { characters } if *characters > 0)));
    // The scale that it names holds the text.
    let scale = notice.changes.iter().find_map(|c| match c {
        FitChange::Text { scale, .. } => Some(*scale),
        _ => None,
    });
    let own = json!([{"name":"a","width":px(300.),"height":px(48.),"placement":at(60., 60.),"fit":{"minScale":scale}}]);
    assert!(page(json!([template("p", own)]), &[("a", STORY)]).overset_notices().is_empty());
}

#[test]
fn the_frames_of_a_chain_take_the_height_of_the_text_that_is_left() {
    let frames = |last: Value| {
        let mut last = last;
        (last["name"], last["width"], last["placement"]) = ("b".into(), px(200.), at(380., 60.));
        json!([{"name":"a","width":px(300.),"height":px(48.),"placement":at(60., 60.),"next":"b"}, last])
    };
    let height = |view: &Snapshot| view.pages().next().unwrap().composed.as_ref().unwrap().frames[1].rect.height;
    let auto = page(json!([template("p", frames(json!({"height":"auto"})))]), &[("a", STORY)]);
    assert!(auto.overset_notices().is_empty());
    assert_eq!(height(&auto) % 24., 0.);
    assert!(height(&auto) >= 48.);
    let grown = page(json!([template("p", frames(json!({"height":px(24.),"maxHeight":px(300.)})))]), &[("a", STORY)]);
    assert_eq!(height(&grown), height(&auto));
    let log = grown.page_reflow(0).unwrap();
    assert!(log.events.iter().any(|e| &*e.frame == "b" && matches!(e.change, ReflowChange::Size { .. })));
}

#[test]
fn a_chain_keeps_the_largest_text_that_fits_when_it_ends_early() {
    let frames = json!([
        {"name":"a","width":px(300.),"height":px(48.),"placement":at(60., 60.),"next":"b","fit":{"minScale":0.3}},
        {"name":"b","width":px(200.),"height":px(24.),"placement":at(380., 60.),"fit":{"minScale":0.3}}]);
    let view = page(json!([template("p", frames)]), &[("a", STORY)]);
    let sheet = view.pages().next().unwrap().composed.as_ref().unwrap();
    assert!(view.overset_notices().is_empty());
    assert!(sheet.frames[0].scale > 0.3 && sheet.frames[0].scale == sheet.frames[1].scale, "{}", sheet.frames[0].scale);
}

#[test]
fn a_pinned_frame_keeps_its_height() {
    let frames = json!([{"name":"a","width":px(200.),"height":px(24.),"maxHeight":px(300.),"pin":true,"placement":at(60., 60.)}]);
    let view = page(json!([template("p", frames)]), &[("a", STORY)]);
    assert_eq!(view.pages().next().unwrap().composed.as_ref().unwrap().frames[0].rect.height, 24.);
    assert_eq!(view.overset_notices().len(), 1);
}

/// Room asked for at the end of a story is no text that a frame has lost.
#[test]
fn blank_room_at_the_end_of_a_story_is_no_overflow() {
    let frames = json!([
        {"name":"a","width":px(300.),"height":px(48.),"placement":at(60., 60.),"next":"b"},
        {"name":"b","width":px(300.),"height":px(200.),"placement":at(380., 60.)}]);
    let view = page(json!([template("p", frames)]), &[("a", "One line.\n\n:::space{lines=3}")]);
    assert!(view.overset_notices().is_empty());
    let tree = view.document_tree();
    let blocks = |i: usize| tree["pages"][0]["composed"]["frames"][i]["blockIds"].as_array().unwrap().len();
    // The frame counts as one of its blocks.
    assert_eq!((blocks(0), blocks(1)), (2, 0));
}

/// A figure in a group of columns gets smaller like one of the frame, and
/// the frame says so.
#[test]
fn a_smaller_picture_in_a_group_of_columns_is_told() {
    let frames = json!([{"name":"a","width":px(300.),"height":px(100.),"placement":at(60., 60.)}]);
    let story = format!(":::columns{{count=2}}\n::resource{{id=\"bee\"}}\n\nOne line.\n:::\n\n{STORY}");
    let view = page(json!([template("p", frames)]), &[("a", &story)]);
    let log = view.page_reflow(0).unwrap();
    assert!(log.events.iter().any(|e| matches!(e.change, ReflowChange::Pictures { .. })), "{:?}", log.events);
    assert!(view.overset_notices()[0].steps.contains(&FitStep::Pictures));
}
