use postext_engine::{
    BlockId, CancellationToken, Chapter, Document, Edit, Engine, Error, Position, Reflow, Snapshot, Stage,
};
use serde_json::json;
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    e
}
fn book(s: &str) -> Document {
    Document::book(
        "Test",
        "en",
        vec![Chapter::new("x.md", "Chapter", s)],
        json!({"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}}),
    )
    .unwrap()
}
fn compare(e: &Engine, view: &Snapshot) {
    let clean = e.compose(view.document()).unwrap();
    assert_eq!(view.page_count(), clean.page_count());
    for (p, q) in view.pages().zip(clean.pages()) {
        assert!(p == q, "page {} differs after edit {}", p.index, view.revision());
    }
    assert_eq!(view.diagnostics(), clean.diagnostics());
    assert!(view.anchors().eq(clean.anchors()));
    for chapter in 0..view.document().chapter_count() {
        let c = view.chapter(chapter).unwrap();
        let other = clean.chapter(chapter).unwrap();
        assert_eq!(c.len(), other.len());
        for index in 0..c.len() {
            let id = BlockId { chapter, index };
            assert_eq!(c.block(index), other.block(index));
            assert_eq!(view.source(id), clean.source(id));
            assert_eq!(view.locations(id), clean.locations(id));
        }
    }
}

#[test]
fn edit_keeps_older_pages_and_offsets_alive_across_widths_and_scripts() {
    let input = (1..=12)
        .map(|p| {
            format!(
                "Page {p}. The text of a short paragraph, measured from the supplied font.\n\nOne word changes here."
            )
        })
        .collect::<Vec<_>>()
        .join("\n\n:::pagebreak\n\n");
    let e = engine();
    let mut session = e.session(book(&input)).unwrap();
    let base = session.compose().unwrap();
    assert_eq!(base.page_count(), 12);
    let at = input.match_indices("One word").nth(9).unwrap().0;
    let replacement = "Été";
    let next = base.block_at(Position::new(0, input.find("Page 11.").unwrap())).unwrap();
    let edit = Edit::new(&base, 0, at..at + 3, replacement);
    let preview = session.preview(edit.clone()).unwrap().expect("local preview");
    assert!(preview.preserves_flow);
    assert_eq!(session.document().revision(), 0);
    let updated = session.edit(edit).unwrap();
    assert_eq!(updated.reflow, Reflow::Paragraph);
    assert_eq!(updated.damage.len(), 1);
    assert_eq!(updated.damage[0].page, 9);
    assert_eq!(updated.damage[0].block, Some(preview.block));
    let now = updated.snapshot;
    assert_eq!(now.statistics().reused_pages, 11);
    assert_eq!(now.statistics().parsed_chapters, 0);
    assert_eq!(now.statistics().parsed_blocks, 1);
    assert_eq!(now.statistics().measured, 1);
    for p in 0..12 {
        let old = base.retain_page(p).unwrap();
        let fresh = now.retain_page(p).unwrap();
        assert_eq!(Arc::ptr_eq(&old, &fresh), p != 9);
    }
    assert_eq!(now.source(next).unwrap().start.utf8, base.source(next).unwrap().start.utf8 + 2);
    assert_eq!(now.source(next).unwrap().start.utf16, base.source(next).unwrap().start.utf16);
    assert_eq!(base.document().chapter(0).unwrap().source.text(), input);
    compare(&e, &now);
}

#[test]
fn invalid_stale_cancelled_and_identical_transactions_do_not_commit() {
    let e = engine();
    let mut session = e.session(book("One word.\n\nAnother page.")).unwrap();
    let base = session.compose().unwrap();
    let old = Edit::new(&base, 0, 0..3, "Two");
    let noop = session.edit(Edit::new(&base, 0, 0..3, "One")).unwrap();
    assert_eq!(noop.reflow, Reflow::Unchanged);
    assert_eq!(noop.snapshot.revision(), base.revision());
    assert!(noop.damage.is_empty());
    assert_eq!(session.edit(Edit::new(&base, 0, 0..999, "")).unwrap_err(), Error::InvalidPosition);
    for stop in [Stage::Parse, Stage::Measure, Stage::Page, Stage::Complete] {
        let cancel = CancellationToken::new();
        let result = session.edit_with(old.clone(), &cancel, |event| {
            if event.stage == stop {
                cancel.cancel()
            }
        });
        assert_eq!(result.unwrap_err(), Error::Cancelled);
        assert_eq!(session.document().revision(), 0);
        assert!(std::ptr::eq(session.snapshot().unwrap().page(0).unwrap(), base.page(0).unwrap()));
    }
    let fresh = session.edit(old.clone()).unwrap().snapshot;
    assert_eq!(session.edit(old.clone()).unwrap_err(), Error::StaleRevision);
    assert_eq!(session.preview(old).unwrap_err(), Error::StaleRevision);
    assert_eq!(session.document().revision(), 1);
    compare(&e, &fresh);
}

#[test]
fn structural_changes_invalidate_dependencies_and_return_removed_pages() {
    let e = engine();
    let input = "A simple heading.\n\nAfterward.\n\n:::pagebreak\n\nLast.";
    let mut session = e.session(book(input)).unwrap();
    let base = session.compose().unwrap();
    let at = input.find(":::").unwrap();
    let update = session.edit(Edit::new(&base, 0, at..at + ":::pagebreak\n\n".len(), "")).unwrap();
    assert_eq!(update.reflow, Reflow::Publication);
    assert_eq!(update.removed_pages, 1..2);
    assert_eq!(update.snapshot.statistics().reused_paragraphs, 2);
    compare(&e, &update.snapshot);
    let head = session.edit(Edit::new(&update.snapshot, 0, 0..0, "# ")).unwrap();
    assert_eq!(head.reflow, Reflow::Publication);
    compare(&e, &head.snapshot);
}

#[test]
fn unequal_line_counts_reuse_measurements_and_match_clean_pagination() {
    let e = engine();
    let input = "Hello.\n\nAnother paragraph.\n\nA third paragraph.";
    let mut session = e.session(book(input)).unwrap();
    let view = session.compose().unwrap();
    let long = "A more substantial paragraph that spans several lines. ".repeat(9);
    let edit = Edit::new(&view, 0, 0..5, long.trim_end());
    let preview = session.preview(edit.clone()).unwrap().unwrap();
    assert!(!preview.preserves_flow);
    let result = session.edit(edit).unwrap();
    assert_eq!(result.snapshot.statistics().measured, 1);
    assert_eq!(result.snapshot.statistics().parsed_blocks, 1);
    assert!(result.snapshot.statistics().reused_paragraphs >= 2 || result.reflow == Reflow::Region);
    compare(&e, &result.snapshot);
}

#[test]
fn surrogate_boundaries_and_errors_preserve_the_snapshot() {
    let e = engine();
    let mut session = e.session(book("a😀b")).unwrap();
    let view = session.compose().unwrap();
    assert_eq!(Edit::utf16(&view, 0, 2..3, "").unwrap_err(), Error::InvalidPosition);
    assert_eq!(session.edit(Edit::new(&view, 0, 1..2, "")).unwrap_err(), Error::InvalidPosition);
    let result = session.edit(Edit::utf16(&view, 0, 1..3, "é").unwrap()).unwrap();
    assert_eq!(result.after.bytes(), 1..3);
    assert_eq!(result.after.utf16(), 1..2);
    assert_eq!(session.document().chapter(0).unwrap().source.text(), "aéb");
    compare(&e, &result.snapshot);
}

#[test]
fn one_hard_bounded_page_can_reflow_without_visiting_the_rest() {
    let source = (0..7)
        .map(|p| format!("Page {p}.\n\nSome text.\n\nUnchanged."))
        .collect::<Vec<_>>()
        .join("\n\n:::pagebreak\n\n");
    let e = engine();
    let mut session = e.session(book(&source)).unwrap();
    let view = session.compose().unwrap();
    let at = source.match_indices("Some text").nth(4).unwrap().0;
    let replacement =
        "A paragraph on more than one line with enough content to change the baseline of the next paragraph.".repeat(3);
    let shifted = session.edit(Edit::new(&view, 0, at..at + 9, &replacement)).unwrap();
    assert_eq!(shifted.reflow, Reflow::Region);
    assert_eq!(shifted.damage.len(), 1);
    assert_eq!(shifted.damage[0].page, 4);
    assert_eq!(shifted.snapshot.statistics().reused_pages, 6);
    assert!(shifted.snapshot.page(4).unwrap().fragments[2].bounds.y > view.page(4).unwrap().fragments[2].bounds.y);
    compare(&e, &shifted.snapshot);
    let restored = session.edit(Edit::new(&shifted.snapshot, 0, at..at + replacement.len(), "Some text")).unwrap();
    assert!(restored.snapshot.pages().eq(view.pages()));
    compare(&e, &restored.snapshot);
}

#[test]
fn successive_splices_match_the_clean_engine_including_gaps_and_markdown() {
    let e = engine();
    let mut source =
        String::from("First sentence.\n\nOpen the gate.\n\nAnother paragraph.\n\n:::pagebreak\n\nLast part.");
    let mut session = e.session(book(&source)).unwrap();
    let mut view = session.compose().unwrap();
    let mut random = 0xfedcbau64;
    let mut choose = |n: usize| {
        random = random.wrapping_mul(6364136223846793005).wrapping_add(1);
        (random >> 32) as usize % n
    };
    let insert =
        ["A", "é", "a\u{301}", "😀", "some ", ". ", "*a*", "\n\n", "\r\n", "", "...", "# ", ":", "中", "- ", "'"];
    for _ in 0..50 {
        let start = choose(source.chars().count() + 1);
        let end = start + choose(3);
        let at = |n| source.char_indices().nth(n).map_or(source.len(), |(i, _)| i);
        let span = at(start)..at(end);
        let text = insert[choose(insert.len())];
        let edit = Edit::new(&view, 0, span.clone(), text);
        let change = session.edit(edit).unwrap();
        source.replace_range(span, text);
        view = change.snapshot;
        assert_eq!(view.document().chapter(0).unwrap().source.text(), source);
        compare(&e, &view);
    }
}

#[test]
fn an_unrelated_missing_glyph_retains_both_offsets_after_an_earlier_edit() {
    let source = "One word here.\n\nA naïve example with 🦉.";
    let engine = engine();
    let mut session = engine.session(book(source)).unwrap();
    let old = session.compose().unwrap();
    let warning = old.diagnostics().iter().find(|d| d.code == "missing-glyphs").unwrap().source.unwrap();
    let update = session.edit(Edit::new(&old, 0, 0..3, "Café")).unwrap();
    assert_eq!(update.reflow, Reflow::Paragraph);
    let after = update.snapshot.diagnostics().iter().find(|d| d.code == "missing-glyphs").unwrap().source.unwrap();
    assert_eq!(after.start.utf8, warning.start.utf8 + 2);
    assert_eq!(after.end.utf16, warning.end.utf16 + 1);
    compare(&engine, &update.snapshot);
    compare(&engine, &old);
}
