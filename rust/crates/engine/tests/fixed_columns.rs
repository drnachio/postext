//! Public geometry, legal cuts, source identity and incremental changes
//! in a named frame divided into subcolumns.
use postext_engine::{Chapter, Document, Edit, Engine, Position, Selection, Snapshot};
use serde_json::{Value, json};

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FONT).unwrap();
    e
}
fn px(n: usize) -> Value {
    json!({"value":n,"unit":"px"})
}
fn source(body: &str) -> String {
    format!("::::page{{template=p}}\n:::frame{{slot=body}}\n{body}\n:::\n::::")
}
fn book(body: &str, extra: Value, keep: bool, limits: (usize, usize)) -> Document {
    let mut f = json!({"name":"body","width":px(900),"columns":2,"columnGap":px(32)});
    f.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
    Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("one.md", "", source(body))],
        json!({
            "pageTemplates":[{"id":"p","frames":[f]}],"layout":{"layoutType":"single"},
            "headings":{"keepWithNext":keep},"bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),
            "lineHeight":px(42),"hyphenation":{"enabled":false},"firstLineIndent":px(0),"textAlign":"left",
            "widowMinLines":limits.0,"orphanMinLines":limits.1}
        }),
    )
    .unwrap()
}
fn rows(n: usize) -> String {
    (0..n).map(|k| format!("A{k}")).collect::<Vec<_>>().join("  \n")
}
fn distribution(view: &Snapshot, page: usize) -> Vec<usize> {
    let p = view.page(page).unwrap();
    let f = p.composed.as_ref().unwrap().frame("body").unwrap();
    f.columns.clone().map(|column| p.lines().filter(|(fr, _)| fr.column == column).count()).collect()
}

#[test]
fn legal_breaks_set_natural_height_before_shrinking() {
    let e = engine();
    for (n, limits, expected) in [
        (1, (2, 2), [1, 0]),
        (3, (2, 2), [3, 0]),
        (7, (5, 2), [5, 2]),
        (7, (2, 4), [3, 4]),
        (8, (2, 2), [4, 4]),
        (9, (2, 2), [5, 4]),
    ] {
        let v = e.compose(&book(&rows(n), json!({}), true, limits)).unwrap();
        assert_eq!(distribution(&v, 0), expected);
        let frame = v.page(0).unwrap().composed.as_ref().unwrap().frame("body").unwrap();
        assert_eq!(frame.scale, 1.);
        assert_eq!(frame.overflow, 0.);
        assert!((frame.rect.height - *expected.iter().max().unwrap() as f64 * 42.).abs() < 1e-6);
    }
    let body = format!("{}\n\n## Plants\n\n{}", rows(2), rows(5));
    for (keep, expected) in [(true, [2, 6]), (false, [3, 5])] {
        let v = e.compose(&book(&body, json!({}), keep, (2, 2))).unwrap();
        assert_eq!(distribution(&v, 0), expected);
    }
}

#[test]
fn selections_cross_the_same_paragraph_in_two_columns_and_three_sheets() {
    let body = rows(16);
    let doc = book(&body, json!({"height":px(162),"overflow":{"continueIn":"next-page","mark":false}}), true, (2, 2));
    let text = source(&body);
    let first = text.find("A0").unwrap();
    let last = text.find("A15").unwrap() + 3;
    let v = engine().compose(&doc).unwrap();
    assert_eq!(v.page_count(), 3);
    let regions = v.highlights(&[Selection::new(Position::new(0, first), Position::new(0, last))]).unwrap();
    assert_eq!(regions.len(), 16);
    let mut order = vec![];
    for (page, expected) in [[3, 3], [3, 3], [2, 2]].into_iter().enumerate() {
        assert_eq!(distribution(&v, page), expected);
        assert_eq!(v.frame_source(page, "body").unwrap().bytes(), first..last);
        for (f, l) in v.page(page).unwrap().lines() {
            let at = v.line_source(f, l).unwrap();
            assert_eq!(text[at.bytes()].trim(), l.text());
            order.push(l.text());
        }
    }
    assert_eq!(order.join("  \n"), body);
    let tree = v.document_tree();
    for page in 0..3 {
        let frame = &tree["pages"][page]["composed"]["frames"][0];
        assert_eq!(frame["sourceStart"], first, "page {page}");
        assert_eq!(frame["sourceEnd"], last, "page {page}");
    }
    // Consumers asking explicitly for the 1.x convention retain it.
    assert_eq!(v.exchange_frame_source(0, "body").unwrap().bytes(), first..first);
    assert!(v.exchange_frame_source(1, "body").is_none());
    assert_eq!(v.exchange_frame_source(2, "body").unwrap().bytes(), first..last);
}

#[test]
fn forward_once_when_removing_the_tail_would_leave_an_illegal_cut() {
    let doc =
        book(&rows(5), json!({"height":px(108),"overflow":{"continueIn":"next-page","mark":false}}), true, (2, 2));
    let v = engine().compose(&doc).unwrap();
    assert_eq!(v.page_count(), 2);
    let first = v.page(0).unwrap().composed.as_ref().unwrap().frame("body").unwrap();
    assert!(first.fragments.is_empty());
    assert_eq!(first.rect.height, 0.);
    assert_eq!(first.scale, 1.);
    let (page, last) = v.frame_successor(0, "body").unwrap();
    assert_eq!(page.index, 1);
    assert_eq!(last.scale, 0.9);
    assert!((last.overflow - 5.4).abs() < 1e-6);
    assert_eq!(v.frame_predecessor(1, "body").unwrap().1.id, first.id);
    assert_eq!(distribution(&v, 1), [3, 2]);
    assert!(v.frame_successor(1, "body").is_none());
    let columns = &page.columns[last.columns.clone()];
    let gap = columns[1].flow_bounds.x - columns[0].flow_bounds.right();
    assert!((gap - 32.).abs() < 1e-6);
}

#[test]
fn balancing_an_edit_preserves_the_prior_revision() {
    let body = rows(9);
    let doc = book(&body, json!({"verticalAlign":"middle","height":px(440)}), true, (2, 2));
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let previous = session.compose().unwrap();
    let at = source(&body).find("A4").unwrap();
    let edit = Edit::new(&previous, 0, at..at + 2, "A4  \nAx  \nAy");
    let change = session.edit(edit).unwrap();
    let fresh = e.compose(change.snapshot.document()).unwrap();
    assert!(fresh.pages().eq(change.snapshot.pages()));
    assert_eq!(distribution(&previous, 0), [5, 4]);
    assert_eq!(distribution(&fresh, 0), [6, 5]);
    let page = fresh.page(0).unwrap();
    let fragments = page.frame_content("body").unwrap();
    assert_eq!(fragments[0].bounds.y, fragments[1].bounds.y);
}

#[test]
fn a_long_story_can_be_cancelled_then_edited_again_from_the_same_snapshot() {
    use postext_engine::{CancellationToken, Error};

    let mut engine = engine();
    engine.set_continuation_policy(postext_engine::ContinuationPolicy::UntilPageLimit);
    for body in [rows(600), rows(600).replace("  \n", "\n\n")] {
        let design = json!({"height":px(162),"overflow":{"continueIn":"next-page","mark":false}});
        let mut session = engine.session(book(&body, design, true, (2, 2))).unwrap();
        let original = session.compose().unwrap();
        assert_eq!(original.page_count(), 100);
        let at = source(&body).find("A301").unwrap();
        let edit = Edit::new(&original, 0, at..at + 4, "New  \nNext  \nLast");
        let token = CancellationToken::new();
        let cancelled = session.edit_with(edit.clone(), &token, |event| {
            if event.page.is_some_and(|p| p.index == 3) {
                token.cancel();
            }
        });
        assert!(matches!(cancelled, Err(Error::Cancelled)));
        assert_eq!(session.snapshot().unwrap().revision(), original.revision());
        let update = session.edit(edit).unwrap();
        assert_eq!(update.snapshot.page_count(), 101);
        assert!(update.damage.iter().any(|d| d.page == 100));
        assert_eq!(original.page_count(), 100);
        assert_eq!(distribution(&original, 99), [3, 3]);
        let fresh = engine.compose(update.snapshot.document()).unwrap();
        assert!(fresh.pages().eq(update.snapshot.pages()));
        assert_eq!(fresh.diagnostics(), update.snapshot.diagnostics());
        assert_eq!(fresh.pages().map(|p| p.lines().count()).sum::<usize>(), 602);
    }
}

#[test]
fn an_uneven_last_column_does_not_spend_the_first_frame_twice() {
    use postext_engine::{Affinity, CancellationToken, Error, Target};
    let e = engine();
    for (columns, lengths, rows, expected) in [
        (2, vec![9], 4, [7, 2]),
        (3, vec![14], 4, [12, 2]),
        (4, vec![17], 4, [15, 2]),
        (4, vec![3, 5, 2, 6, 2, 4, 7], 5, [18, 11]),
        (3, vec![2, 6, 5, 8, 6, 5, 8, 6, 5, 8], 20, [57, 2]),
    ] {
        let mut words = (1..).map(|k| format!("Lac {k}"));
        let body = lengths
            .into_iter()
            .map(|n| words.by_ref().take(n).collect::<Vec<_>>().join("  \n"))
            .collect::<Vec<_>>()
            .join("\n\n");
        let text = source(&body);
        let style = json!({"columns":columns,"height":px(42*rows),"overflow":{"continueIn":"next-page","mark":false}});
        let mut session = e.session(book(&body, style, true, (2, 2))).unwrap();
        let original = session.compose().unwrap();
        assert_eq!(original.page_count(), 2);
        let mut i = 0;
        for (page, n) in expected.into_iter().enumerate() {
            let sheet = original.page(page).unwrap();
            let frame = sheet.composed.as_ref().unwrap().frame("body").unwrap();
            assert_eq!(frame.scale, 1.);
            assert_eq!(frame.overflow, 0.);
            assert_eq!(sheet.lines().count(), n);
            let span = original.frame_source(page, "body").unwrap();
            for (fragment, line) in sheet.lines() {
                i += 1;
                let range = original.line_source(fragment, line).unwrap();
                assert!(span.start <= range.start && range.end <= span.end);
                assert_eq!(text[range.bytes()].trim(), format!("Lac {i}"));
                let at = original.caret_at(page, line.ink_bounds().unwrap().center()).unwrap();
                let hit = original.hit_test(page, line.ink_bounds().unwrap().center()).unwrap();
                assert!(matches!(hit.target,Target::Text(t) if t.line==at.line));
                assert_eq!(original.line(at.line).unwrap().text(), line.text());
                assert_eq!(
                    original.caret(Position::new(0, at.offset.utf8), Affinity::Downstream).unwrap().line,
                    at.line
                );
            }
        }
        let start = text.find(&format!("Lac {}", expected[0] + 1)).unwrap();
        let token = CancellationToken::new();
        let edit = Edit::new(&original, 0, start..start + 3, "Été  \nLac");
        assert!(matches!(session.edit_with(edit.clone(), &token, |_| token.cancel()), Err(Error::Cancelled)));
        assert_eq!(session.snapshot().unwrap().revision(), original.revision());
        let next = session.edit(edit).unwrap().snapshot;
        let fresh = e.compose(next.document()).unwrap();
        assert!(next.pages().eq(fresh.pages()));
        assert_eq!(next.diagnostics(), fresh.diagnostics());
        assert_eq!(next.pages().map(|p| p.lines().count()).sum::<usize>(), i + 1);
        assert_eq!(original.page(1).unwrap().lines().count(), expected[1]);
    }
}
