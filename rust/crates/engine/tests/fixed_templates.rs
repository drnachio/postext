//! A receiver takes on the target design and retains the original
//! manuscript, even if it is named differently or opens after a peer.
use postext_engine::{
    CancellationToken, Chapter, ComposedFrame, Document, Edit, Engine, Error, Position, Selection, Snapshot,
};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FACE).unwrap();
    e
}
fn px(n: i32) -> Value {
    json!({"unit":"px","value":n})
}
fn place(x: i32, y: i32) -> Value {
    json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(y)}})
}
fn frame(name: &str, w: i32, h: i32) -> Value {
    json!({"name":name,"width":px(w),"height":px(h),"placement":place(76,99)})
}
fn send(name: &str, rule: &str) -> Value {
    let mut f = frame(name, 620, 126);
    f["overflow"] = json!({"continueIn":rule,"mark":false});
    f
}
fn rows(prefix: &str, count: usize) -> String {
    (1..=count).map(|k| format!("{prefix} {k}")).collect::<Vec<_>>().join("  \n")
}
fn story(slot: &str, text: &str) -> String {
    format!(":::frame{{slot={slot}}}\n{text}\n:::")
}
fn doc(body: &str, templates: Value) -> (Document, String) {
    let config = json!({
        "page":{"width":px(1200),"height":px(1560)},"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
          "firstLineIndent":px(0),"textAlign":"left","hyphenation":{"enabled":false}},
        "pageTemplates":templates
    });
    let text = format!("::::page{{template=p}}\n{body}\n::::");
    (Document::book("Atlas", "en", vec![Chapter::new("x.md", "", text.clone())], config).unwrap(), text)
}
fn at<'a>(v: &'a Snapshot, p: usize, name: &str) -> &'a ComposedFrame {
    v.page(p).unwrap().composed.as_ref().unwrap().frame(name).unwrap()
}
fn template(v: &Snapshot, p: usize) -> &str {
    &v.page(p).unwrap().composed.as_ref().unwrap().template
}

#[test]
fn the_receiving_template_owns_geometry_but_selections_follow_the_manuscript() {
    let body = rows("Café", 14);
    let (book, text) = doc(
        &story("body", &body),
        json!([
            {"id":"p","area":"trim","frames":[send("body","template:q")]},
            {"id":"q","area":"trim","page":{"width":px(1050),"height":px(1310)},
                "variants":{"verso":{"frames":[{"name":"story","placement":place(232,155)}]}},
                "frames":[frame("story",620,168)]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 5);
    let start = text.find("Café").unwrap();
    let end = start + body.len();
    let selected = v.highlights(&[Selection::new(Position::new(0, start), Position::new(0, end))]).unwrap();
    assert_eq!(selected.len(), 14);
    let mut words = vec![];
    for i in 0..v.page_count() {
        let name = if i == 0 { "body" } else { "story" };
        assert_eq!(template(&v, i), if i == 0 { "p" } else { "q" });
        let page = v.page(i).unwrap();
        let f = at(&v, i, name);
        assert_eq!(f.rect.x, if i % 2 == 1 { 232. } else { 76. });
        assert_eq!(v.frame_predecessor(i, name).map(|(p, _)| p.index), i.checked_sub(1));
        assert_eq!(v.frame_successor(i, name).map(|(p, _)| p.index), (i + 1 < v.page_count()).then_some(i + 1));
        for (frag, line) in page.lines() {
            let src = v.line_source(frag, line).unwrap();
            assert_eq!(text[src.bytes()].trim(), line.text());
            assert_eq!(v.hit_test(i, line.bounds.center()).unwrap().block, frag.block);
            assert_eq!(v.caret_at(i, line.bounds.center()).unwrap().position().chapter, 0);
            words.push(line.text());
        }
    }
    assert_eq!(words.join("  \n"), body);
    assert_eq!(at(&v, 1, "story").id.as_ref(), "cp0:body~1");
}

#[test]
fn prefer_flow_to_a_chain_tail_and_link_the_receiver_even_when_an_idle_id_repeats() {
    for first in [true, false] {
        let mut f = frame("body", 620, 126);
        f["next"] = json!("mid");
        let mut flow = frame("column", 620, 168);
        flow["flow"] = json!(true);
        let mut pair = vec![frame("mid", 620, 168), flow];
        if first {
            pair.reverse();
        }
        let (book, _) = doc(
            &story("body", &rows("Word", 16)),
            json!([
                {"id":"p","frames":[f,send("mid","template:q")]},{"id":"q","frames":pair}
            ]),
        );
        let v = engine().compose(&book).unwrap();
        let (p, r) = v.frame_successor(0, "mid").unwrap();
        assert_eq!(p.index, 1);
        assert_eq!(&*r.name, "column");
        assert_eq!(r.id, at(&v, 1, "mid").id);
        assert!(v.frame_source(1, "mid").is_none());
        assert_eq!(v.frame_predecessor(1, "column").unwrap().1.name.as_ref(), "mid");
        assert!(v.frame_successor(1, "mid").is_none());
        assert_eq!(v.frame_predecessor(2, "column").unwrap().1.name.as_ref(), "column");
    }
}
#[test]
fn queue_collisions_consume_pages_and_keep_peers_ahead_of_new_transfers() {
    let body = format!("{}\n\n{}", story("left", &rows("A", 9)), story("body", &rows("B", 8)));
    let (book, _) = doc(
        &body,
        json!([
            {"id":"p","frames":[send("left","template:q"),send("body","template:q")]},
            {"id":"q","frames":[frame("body",620,168)]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 5);
    for (p, slot, expected) in [(1, "left", "A 4"), (2, "body", "B 4"), (3, "left", "A 7"), (4, "body", "B 7")] {
        let from = v.frame_predecessor(p, "body").unwrap();
        assert_eq!(from.0.index, p.saturating_sub(2));
        if p < 3 {
            assert_eq!(from.1.name.as_ref(), slot);
        }
        assert_eq!(v.page(p).unwrap().lines().next().unwrap().1.text(), expected);
        assert_eq!(v.frame_successor(from.0.index, &from.1.name).unwrap().0.index, p);
    }
    let mut bounded = engine();
    bounded.options_mut().max_pages = 4;
    assert!(matches!(bounded.compose(&book), Err(Error::Limit("pages"))));
}

#[test]
fn alternate_rules_override_inheritance_and_no_progress_leaves_visible_overset() {
    let mut second = send("body", "template:r");
    second["height"] = px(168);
    let make = |h| {
        doc(
            &story("body", &rows("Line", 18)),
            json!([
                {"id":"p","overflowTemplate":"q","frames":[send("body","next-page")]},
                {"id":"q","frames":[second]},
                {"id":"r","frames":[frame("tail",620,h)]}
            ]),
        )
        .0
    };
    let v = engine().compose(&make(252)).unwrap();
    assert_eq!((0..v.page_count()).map(|i| template(&v, i)).collect::<Vec<_>>(), ["p", "q", "r", "r"]);
    assert_eq!(v.frame_successor(1, "body").unwrap().1.name.as_ref(), "tail");
    let small = engine().compose(&make(34)).unwrap();
    assert_eq!(small.page_count(), 3);
    let tail = at(&small, 2, "tail");
    assert!(tail.overflow > 0.);
    assert!(small.frame_successor(2, "tail").is_none());
    assert!(small.diagnostics().iter().any(|d| d.code == "frame-overflow"));
    assert_eq!(small.pages().flat_map(|p| p.lines()).count(), 18);
}

#[test]
fn rebreaking_cannot_tighten_tracking_independently_on_the_later_sheet() {
    let body="Wildflowers bloom as spring approaches. They grow along the edge of the road. Bees visit the yellow flowers and stop on the blue ones. ".repeat(4);
    let (book, text) = doc(
        &story("body", body.trim_end()),
        json!([
            {"id":"p","frames":[send("body","template:q")]},{"id":"q","frames":[frame("story",1020,168)]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 3);
    assert_eq!(v.page(2).unwrap().lines().last().unwrap().1.text(), "ones.");
    for (f, l) in v.pages().flat_map(|p| p.lines()) {
        assert_eq!(l.line.letter_spacing, 0.);
        assert_eq!(&text[v.line_source(f, l).unwrap().bytes()], l.text());
    }
}

#[test]
fn cancelled_transfer_preserves_the_snapshot_and_retry_agrees_with_a_fresh_job() {
    let (book, text) = doc(
        &story("body", &rows("Line", 11)),
        json!([
            {"id":"p","overflowTemplate":"q","frames":[send("body","next-page")]},
            {"id":"q","frames":[frame("body",620,168)]}
        ]),
    );
    let mut session = engine().session(book).unwrap();
    let old = session.compose().unwrap();
    let at = text.find("Line 5").unwrap();
    let edit = Edit::new(&old, 0, at..at, "New  \nTwo  \nAnother  \n");
    let token = CancellationToken::new();
    let attempt = session.edit_with(edit.clone(), &token, |event| {
        if event.page.is_some_and(|p| p.index == 1) {
            token.cancel();
        }
    });
    assert!(matches!(attempt, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let update = session.edit(edit).unwrap();
    let fresh = engine().compose(update.snapshot.document()).unwrap();
    assert!(fresh.page_count() > old.page_count());
    assert!(fresh.pages().eq(update.snapshot.pages()));
    assert_eq!(fresh.diagnostics(), update.snapshot.diagnostics());
    assert_eq!(words_in(&old), rows("Line", 11));
    assert!(words_in(&fresh).contains("New  \nTwo  \nAnother  \nLine 5"));
}
fn words_in(v: &Snapshot) -> String {
    v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text()).collect::<Vec<_>>().join("  \n")
}
