//! Physical parity, running marks and edit invalidation are independent
//! of the logical numbering sequence.
use BlankReason::{Forced, Parity};
use postext_engine::{
    CancellationToken, Document, Edit, Engine, Error, Snapshot,
    vdt::{BlankReason, Decoration, PageRole},
};
use serde_json::json;

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    e
}
fn book(text: &str, parity: &str) -> Document {
    Document::markdown(text).with_config(json!({
        "locale":"en","layout":{"layoutType":"single"},
        "headings":{"levels":[{"level":1,"numberingTemplate":"{1}.",
            "breakBefore":{"enabled":parity!="none","parity":parity}}]},
        "header":{"elements":[]},"footer":{"elements":[{"kind":"text","id":"n","content":"{chapterNumber} {chapterTitle}"}]}
    })).unwrap()
}
fn marks(v: &Snapshot) -> Vec<(Option<BlankReason>, String)> {
    v.pages()
        .map(|p| {
            assert_eq!(p.blank_reason.is_some(), p.role == PageRole::Blank);
            let text = p
                .decorations
                .iter()
                .filter_map(|d| if let Decoration::Text(l) = d { Some(l.text()) } else { None })
                .collect();
            (p.blank_reason, text)
        })
        .collect()
}
const TWO: &str = "# A\n\nOne.\n\n:::pagebreak\n\nTwo.";
#[test]
fn the_separator_belongs_to_the_old_chapter_and_parity_to_the_next() {
    let source = format!("{TWO}\n\n:::numbering{{startAt=20}}\n\n# B {{#new startAt=۳}}\n\nThree.");
    let mut sent = vec![];
    let doc = book(&source, "always-odd");
    let v = engine()
        .compose_with(&doc, &CancellationToken::new(), |event| {
            if let Some(page) = event.page {
                assert_eq!(page.index, sent.len());
                sent.push(page.clone());
            }
        })
        .unwrap();
    assert!(sent.iter().eq(v.pages()));
    assert_eq!(
        marks(&v),
        [
            (None, "1. A".into()),
            (None, "1. A".into()),
            (Some(Forced), "1. A".into()),
            (Some(Parity), "3. B".into()),
            (None, "3. B".into())
        ]
    );
    assert_eq!(v.pages().map(|p| p.number).collect::<Vec<_>>(), [1, 2, 3, 4, 20]);
    assert_eq!(v.page_number_restarts(), [4]);
    assert_eq!(v.locations(v.anchor("new").unwrap())[0].page, 4);
    for p in v.window(2..4) {
        assert!(p.fragments.is_empty());
    }
}

#[test]
fn consecutive_parity_pages_read_the_last_mark_of_the_following_page() {
    let odd = ":::pagebreak{parity=odd}";
    let even = ":::pagebreak{parity=even}";
    let source = format!("# A\n\nText.\n\n{odd}\n\n{even}\n\n{odd}\n\n# Mid\n\n# B");
    let e = engine();
    let v = e.compose(&book(&source, "none")).unwrap();
    assert_eq!(
        marks(&v),
        [
            (None, "1. A".into()),
            (Some(Parity), "3. B".into()),
            (Some(Parity), "3. B".into()),
            (Some(Parity), "3. B".into()),
            (None, "3. B".into())
        ]
    );
    let v = e.compose(&book(&format!("# A\n\n{odd}\n\n:::pagebreak{{parity=always-even}}\n\n# B"), "none")).unwrap();
    assert_eq!(
        marks(&v),
        [(None, "1. A".into()), (Some(Parity), "1. A".into()), (Some(Forced), "1. A".into()), (None, "2. B".into())]
    );
}

#[test]
fn a_new_document_is_exempt_and_a_final_command_opens_an_empty_body_page() {
    let e = engine();
    for parity in ["any", "even", "odd", "always-even", "always-odd"] {
        let start = format!(":::pagebreak{{parity={parity}}}\n\n# A");
        let v = e.compose(&book(&start, parity)).unwrap();
        assert_eq!(marks(&v), [(None, "1. A".into())]);
        for prior in ["# A", TWO] {
            for source in [format!("{prior}\n\n# B"), format!("{prior}\n\n:::pagebreak{{parity={parity}}}")] {
                let v = e.compose(&book(&source, parity)).unwrap();
                let first = if prior == TWO { 2 } else { 1 };
                let forced = usize::from(parity.starts_with("always-"));
                let even = (first + forced + 1) % 2 == 0;
                let align = usize::from(parity != "any" && parity.ends_with("even") != even);
                assert_eq!(v.page_count(), first + forced + align + 1, "{source}");
                let last = v.pages().last().unwrap();
                assert_eq!(last.role, PageRole::Body);
                assert_eq!(last.fragments.is_empty(), source.ends_with('}'));
                if forced > 0 {
                    assert_eq!(v.page(first).unwrap().blank_reason, Some(Forced));
                }
                if align > 0 {
                    assert_eq!(v.page(first + forced).unwrap().blank_reason, Some(Parity));
                }
            }
        }
    }
}

#[test]
fn changing_an_opener_repairs_preceding_furniture_and_removing_a_break_retires_pages() {
    let text = format!("{TWO}\n\n# B\n\nThree.");
    let e = engine();
    let mut session = e.session(book(&text, "always-odd")).unwrap();
    let initial = session.compose().unwrap();
    let at = text.rfind('B').unwrap();
    let rename = session.edit(Edit::new(&initial, 0, at..at + 1, "C")).unwrap();
    assert_eq!(marks(&initial)[3].1, "2. B");
    assert_eq!(marks(&rename.snapshot)[3].1, "2. C");
    assert!(rename.snapshot.pages().eq(e.compose(rename.snapshot.document()).unwrap().pages()));
    let cut = text.find("\n\n:::pagebreak").unwrap();
    let change = session.edit(Edit::new(&rename.snapshot, 0, cut..TWO.len(), "")).unwrap();
    assert_eq!(change.removed_pages, 3..5);
    assert_eq!(marks(&change.snapshot), [(None, "1. A".into()), (Some(Forced), "1. A".into()), (None, "2. C".into())]);
    assert!(change.snapshot.pages().eq(e.compose(change.snapshot.document()).unwrap().pages()));
    assert_eq!(initial.page_count(), 5);
}

#[test]
fn the_budget_includes_each_inserted_page_and_the_last_destination() {
    let mut e = engine();
    e.options_mut().max_pages = 4;
    for tail in ["# B", ":::pagebreak{parity=always-odd}"] {
        assert!(matches!(e.compose(&book(&format!("{TWO}\n\n{tail}"), "always-odd")), Err(Error::Limit("pages"))));
    }
}
