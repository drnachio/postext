//! A transfer can alternate between a single page and a facing pair.
//! Each cut has exactly one owner even if the frame crosses the spine.
use postext_engine::{
    CancellationToken, Chapter, Document, Edit, Engine, Error, Position, Selection, Snapshot, vdt::BlankReason,
};
use serde_json::{Value, json};

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    e
}
fn px(n: i32) -> Value {
    json!({"unit":"px","value":n})
}
fn frame(name: &str, x: i32, w: i32, h: i32, to: &str) -> Value {
    json!({"name":name,"width":px(w),"height":px(h),"crossGutter":true,
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(92)}},
        "overflow":{"continueIn":format!("template:{to}"),"mark":false}})
}
fn book(pages: Value, prefix: &str, spread: bool, n: usize) -> (Document, String, String) {
    let config = json!({
        "page":{"width":px(1000),"height":px(1400)},"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
            "firstLineIndent":px(0),"textAlign":"left","hyphenation":{"enabled":false}},
        "pageTemplates":pages,
    });
    let text = (1..=n).map(|k| format!("Café {k}")).collect::<Vec<_>>().join("  \n");
    let pair = if spread { " spread" } else { "" };
    let src = format!("{prefix}::::page{{template=p{pair}}}\n:::frame{{slot=body}}\n{text}\n:::\n::::");
    let doc = Document::book("Atlas", "en", vec![Chapter::new("x.md", "", src.clone())], config).unwrap();
    (doc, src, text)
}
fn alternating() -> (Document, String, String) {
    book(
        json!([
            {"id":"p","spread":true,"area":"trim","frames":[frame("body",1280,622,126,"q")]},
            {"id":"q","area":"trim","frames":[frame("middle",112,524,168,"r")]},
            {"id":"r","spread":true,"area":"trim","frames":[frame("first",746,441,168,"q")]},
        ]),
        "",
        true,
        23,
    )
}
fn words(v: &Snapshot) -> String {
    v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text()).collect::<Vec<_>>().join("  \n")
}
#[test]
fn count_the_physical_sides_but_send_only_one_story() {
    let (doc, src, text) = alternating();
    let v = engine().compose(&doc).unwrap();
    assert_eq!(v.page_count(), 12);
    assert_eq!(words(&v), text);
    for p in [0, 4, 8] {
        let page = v.page(p).unwrap();
        assert_eq!(page.blank_reason, Some(BlankReason::Parity));
        assert!(page.composed.is_none());
    }
    let frames = [(2, "body"), (3, "middle"), (5, "first"), (7, "middle"), (9, "first"), (11, "middle")];
    for (i, (p, name)) in frames.into_iter().enumerate() {
        let sheet = v.page(p).unwrap().composed.as_ref().unwrap();
        let receiver = sheet.frame(name).unwrap();
        assert_eq!(sheet.continuation, i);
        assert!(receiver.facing.is_none());
        assert_eq!(v.frame_successor(p, name).map(|(p, _)| p.index), frames.get(i + 1).map(|f| f.0));
        assert_eq!(v.frame_predecessor(p, name).map(|(p, _)| p.index), i.checked_sub(1).map(|j| frames[j].0));
        if name == "first" {
            let other = v.page(p + 1).unwrap();
            assert!(other.composed.as_ref().unwrap().reading().next().is_none());
            assert_eq!(v.frame_owner(p + 1, name).unwrap().0.index, p);
            assert_eq!(other.lines().count(), 0);
            assert_eq!(other.facing_page(), Some(p));
        }
    }
    let start = src.find("Café").unwrap();
    let range = Selection::new(Position::new(0, start), Position::new(0, start + text.len()));
    assert_eq!(v.highlights(&[range]).unwrap().len(), 23);
    let mut e = engine();
    e.options_mut().max_pages = 11;
    assert!(matches!(e.compose(&doc), Err(Error::Limit("pages"))));
    e.options_mut().max_pages = 12;
    assert_eq!(e.compose(&doc).unwrap().page_count(), 12);
}

#[test]
fn cancellation_during_a_repeat_keeps_the_old_reading_order() {
    let (doc, src, text) = alternating();
    let mut s = engine().session(doc).unwrap();
    let old = s.compose().unwrap();
    let start = src.find("Café 9").unwrap();
    let end = src.find("Café 18").unwrap();
    let edit = Edit::new(&old, 0, start..end, "Étang  \n");
    let token = CancellationToken::new();
    let attempt = s.edit_with(edit.clone(), &token, |progress| {
        if progress.page.is_some_and(|p| p.index == 5) {
            token.cancel()
        }
    });
    assert!(matches!(attempt, Err(Error::Cancelled)));
    assert_eq!(s.snapshot().unwrap().revision(), old.revision());
    let new = s.edit(edit).unwrap().snapshot;
    let cold = engine().compose(new.document()).unwrap();
    assert!(new.page_count() < old.page_count());
    assert!(new.pages().eq(cold.pages()));
    assert_eq!(new.diagnostics(), cold.diagnostics());
    assert_eq!(words(&old), text);
    assert_eq!(words(&new), text.replace(&src[start..end], "Étang  \n"));
}
#[test]
fn choose_the_real_receiver_when_a_spread_opens_after_a_single_page() {
    for (prefix, source, p) in [("", 0, 2), ("Before.\n\n", 1, 4)] {
        let (doc, _, _) = book(
            json!([
                {"id":"p","area":"trim","frames":[frame("body",92,622,126,"q")]},
                {"id":"q","area":"trim","spread":true,"frames":[frame("note",846,500,289,"q")]},
            ]),
            prefix,
            false,
            14,
        );
        let v = engine().compose(&doc).unwrap();
        assert_eq!(v.page_count(), p + 3);
        let (next, f) = v.frame_successor(source, "body").unwrap();
        assert_eq!(next.index, p);
        assert_eq!(&*f.id, "cp0:body~1");
        assert_eq!(&*f.name, "note");
        assert_eq!(f.rect.x, -154.);
        assert_eq!(v.frame_owner(p - 1, "note").unwrap().0.index, p);
        assert_eq!(v.frame_successor(p, "note").unwrap().0.index, p + 2);
        assert_eq!(v.frame_predecessor(p + 2, "note").unwrap().0.index, p);
        if source == 1 {
            assert_eq!(v.page(2).unwrap().blank_reason, Some(BlankReason::Parity));
        }
    }
}
#[test]
fn the_empty_last_column_is_linked_without_claiming_unread_text() {
    let mut one = frame("one", 60, 381, 210, "q");
    one["flow"] = json!(true);
    one["next"] = json!("two");
    let (doc, _, text) = book(
        json!([
            {"id":"p","spread":true,"area":"trim","frames":[frame("body",1280,622,126,"q")]},
            {"id":"q","area":"trim","frames":[one,frame("two",510,381,210,"q")]},
        ]),
        "",
        true,
        5,
    );
    let v = engine().compose(&doc).unwrap();
    assert_eq!(v.page_count(), 4);
    assert_eq!(words(&v), text);
    let (p, tail) = v.frame_successor(3, "one").unwrap();
    assert_eq!(p.index, 3);
    assert_eq!(&*tail.name, "two");
    assert_eq!(tail.rect.height, 210.);
    assert!(p.frame_content("two").unwrap().is_empty());
    assert!(v.frame_source(3, "two").is_none());
    assert!(v.frame_successor(3, "two").is_none());
    assert_eq!(&*v.frame_predecessor(3, "two").unwrap().1.name, "one");
}

#[test]
fn the_printed_label_can_rewrap_without_changing_the_cut_or_the_second_mark() {
    let mut f = frame("body", 120, 189, 252, "p");
    f["overflow"]["mark"] = "Next {page}".into();
    f["overflow"]["fromMark"] = "Back {page}".into();
    let (book, source, text) = book(json!([{"id":"p","area":"trim","frames":[f]}]), "", false, 16);
    let at = source.find('}').unwrap();
    let changed = book.replace(0, at..at, r#" label="The first part of the book""#).unwrap();
    let e = engine();
    let old = e.compose(&book).unwrap();
    let new = e.compose(&changed).unwrap();
    assert_eq!(old.page_count(), new.page_count());
    assert_eq!(words(&new), text);
    for (before, after) in old.pages().zip(new.pages()) {
        assert_eq!(before.fragments, after.fragments);
    }
    let before = old.page(1).unwrap().composed.as_ref().unwrap();
    let after = new.page(1).unwrap().composed.as_ref().unwrap();
    let [first, next] = after.continuation_marks(0) else { panic!("expected two markers") };
    let [old_first, old_next] = before.continuation_marks(0) else { panic!("expected two markers") };
    assert_eq!(first.bounds, old_first.bounds);
    assert_eq!(next.bounds, old_next.bounds);
    assert!(first.incoming && !next.incoming);
    assert_eq!(old_first.lines.len(), 1);
    assert!(first.lines.len() > 1);
    assert_eq!(first.lines.end, next.lines.start);
    let marks = &after.frames[0].marks;
    assert_eq!(next.lines.end, marks.len());
    assert_eq!(marks[next.lines.start].text(), "Next 3");
    assert_eq!(
        marks[first.lines.clone()].iter().map(|l| l.text()).collect::<Vec<_>>().join(" "),
        "Back The first part of the book"
    );
    assert!(marks[1].bounds.y >= first.bounds.bottom() - 1e-8);
}
