//! Continuations that consume the final paragraph and can change page count.
use super::{DAWN, LONG, PORT, SHORT, SUN, book, compare, run, setup};
use postext_engine::{CancellationToken, Chapter, Document, Edit, Error, Position, Reflow, Stage};
use serde_json::json;
use std::sync::Arc;

#[test]
fn growing_and_shrinking_the_run_retains_the_prefix_in_both_indexes() {
    let (engine, mut config) = setup();
    let pages = 82;
    for columns in [1, 2] {
        config["layout"]["layoutType"] = json!(if columns == 1 { "single" } else { "double" });
        config["page"]["width"]["value"] = json!(if columns == 1 { 176 } else { 332 });
        let source = run(&[PORT, SHORT, DAWN, SUN], columns * pages);
        for at_page in [0, 17, 41, 81] {
            let at = source.match_indices(SHORT).nth(at_page * columns).unwrap().0;
            let mut session = engine.session(book(&source, &config)).unwrap();
            let original = session.compose().unwrap();
            let mut prev = original.clone();
            for (from, to, count) in [(SHORT, LONG, pages + 1), (LONG, SHORT, pages)] {
                let edit = Edit::new(&prev, 0, at..at + from.len(), to);
                let mut events = vec![];
                let mut placed = 0;
                let update = session
                    .edit_with(edit, &CancellationToken::new(), |event| {
                        if event.stage == Stage::Paginate {
                            assert!(event.completed >= placed);
                            placed = event.completed;
                        }
                        if let Some(page) = event.page {
                            assert_eq!(event.total, None);
                            assert_eq!(event.completed, page.index + 1);
                            events.push(page.clone());
                        }
                    })
                    .unwrap();
                let next = update.snapshot;
                assert_eq!(update.reflow, Reflow::Publication);
                assert_eq!(next.page_count(), count);
                assert!(events.iter().map(|p| p.index).eq(at_page..count));
                assert!(events.iter().eq(next.pages().skip(at_page)));
                assert!(update.damage.iter().map(|d| d.page).eq(at_page..count));
                assert_eq!(update.removed_pages, count.min(prev.page_count())..prev.page_count());
                let stats = next.statistics();
                let touched = columns * 4 * (pages - at_page);
                assert_eq!(placed, touched);
                assert_eq!(stats.reused_paragraphs + 1, touched);
                assert_eq!((stats.measured, stats.parsed_blocks, stats.passes), (1, 1, 1));
                assert_eq!((stats.reused_pages, stats.composed_pages), (at_page, count - at_page));
                for (i, (a, b)) in prev.pages().zip(next.pages()).enumerate() {
                    assert_eq!(std::ptr::eq(a, b), i < at_page);
                }
                compare(&engine, &next);
                prev = next;
            }
            assert!(prev.pages().eq(original.pages()));
            compare(&engine, &original);
        }
    }
}

#[test]
fn aborting_after_multiple_batches_does_not_replace_the_committed_snapshot() {
    let (mut engine, config) = setup();
    let source = run(&[PORT, SHORT, DAWN, SUN], 90);
    let at = source.match_indices(SHORT).nth(10).unwrap().0;
    let mut session = engine.session(book(&source, &config)).unwrap();
    let before = session.compose().unwrap();
    let edit = Edit::new(&before, 0, at..at + SHORT.len(), LONG);
    for stop in [10, 43, 90, usize::MAX] {
        let cancel = CancellationToken::new();
        let err = session
            .edit_with(edit.clone(), &cancel, |event| {
                if event.page.is_some_and(|p| p.index == stop) || (stop == usize::MAX && event.stage == Stage::Complete)
                {
                    cancel.cancel();
                }
            })
            .unwrap_err();
        assert_eq!(err, Error::Cancelled);
        let committed = session.snapshot().unwrap();
        assert_eq!(committed.revision(), before.revision());
        assert!(committed.pages().zip(before.pages()).all(|(a, b)| std::ptr::eq(a, b)));
        assert_eq!(session.document().chapter(0).unwrap().source.text(), source);
    }
    let next = session.edit(edit).unwrap().snapshot;
    compare(&engine, &next);
    assert_eq!(next.page_count(), 91);

    engine.options_mut().max_pages = 90;
    let mut session = engine.session(book(&source, &config)).unwrap();
    let before = session.compose().unwrap();
    let change = Edit::new(&before, 0, at..at + SHORT.len(), LONG);
    assert_eq!(session.edit(change).unwrap_err(), Error::Limit("pages"));
    assert!(Arc::ptr_eq(&before.retain_page(49).unwrap(), &session.snapshot().unwrap().retain_page(49).unwrap()));
    let retry = session.edit(Edit::new(&before, 0, at..at + SHORT.len(), SUN)).unwrap();
    compare(&engine, &retry.snapshot);
}

#[test]
fn the_final_chapter_inherits_its_folio_without_replaying_the_first_chapter() {
    let (engine, config) = setup();
    let opening = "A first chapter.\n\n:::pagebreak\n\n:::numbering{format=i startAt=8}";
    let text = run(&[PORT, SHORT, DAWN, SUN], 32);
    let at = text.match_indices(SHORT).nth(19).unwrap().0;
    let doc = Document::book(
        "Puerto",
        "es",
        vec![Chapter::new("one.md", "", opening), Chapter::new("two.md", "", text)],
        config,
    )
    .unwrap();
    let mut s = engine.session(doc).unwrap();
    let before = s.compose().unwrap();
    let id = before.block_at(Position::new(1, at)).unwrap();
    let first = before.locations(id)[0].page;
    let change = Edit::new(&before, 1, at..at + SHORT.len(), LONG);
    let mut seen = Vec::new();
    let next = s
        .edit_with(change, &CancellationToken::new(), |e| {
            if let Some(p) = e.page {
                seen.push(p.index)
            }
        })
        .unwrap()
        .snapshot;
    assert!(seen.into_iter().eq(first..next.page_count()));
    assert_eq!(next.page_count(), before.page_count() + 1);
    assert!(std::ptr::eq(next.chapter(0).unwrap(), before.chapter(0).unwrap()));
    assert_eq!(next.pages().last().unwrap().number, before.pages().last().unwrap().number + 1);
    assert_ne!(next.pages().last().unwrap().number_format.as_ref(), "decimal");
    compare(&engine, &next);
}

#[test]
fn a_changing_book_total_rebuilds_running_elements_on_the_prefix() {
    let (engine, mut config) = setup();
    config["footer"]["elements"] = json!([{"id":"count","kind":"text","content":"{pageNumber}/{bookTotalPages}"}]);
    let source = run(&[PORT, SHORT, DAWN, SUN], 16);
    let mut s = engine.session(book(&source, &config)).unwrap();
    let prev = s.compose().unwrap();
    let at = source.match_indices(SHORT).nth(12).unwrap().0;
    let update = s.edit(Edit::new(&prev, 0, at..at + SHORT.len(), LONG)).unwrap();
    let next = update.snapshot;
    assert_eq!(next.page_count(), prev.page_count() + 1);
    assert_eq!(update.damage[0].page, 0);
    assert_ne!(next.page(0).unwrap().running, prev.page(0).unwrap().running);
    compare(&engine, &next);
}

#[test]
fn the_same_whole_paragraph_can_end_a_long_repagination_between_batches() {
    let (engine, config) = setup();
    let unit = [PORT, SHORT, DAWN, SUN].join("\n\n");
    let spare = [PORT, SHORT, DAWN].join("\n\n");
    for width in [9, 12, 16, 17, 32, 63] {
        let mut groups = vec![unit.as_str(); 108];
        let first = 11;
        let end = first + width;
        groups[end - 1] = &spare;
        let source = groups.join("\n\n");
        let at = source.match_indices(SHORT).nth(first).unwrap().0;
        let mut s = engine.session(book(&source, &config)).unwrap();
        let original = s.compose().unwrap();
        let mut previous = original.clone();
        for (from, to) in [(SHORT, LONG), (LONG, SHORT)] {
            let change = Edit::new(&previous, 0, at..at + from.len(), to);
            let mut delivered = Vec::new();
            let update = s
                .edit_with(change, &CancellationToken::new(), |event| {
                    if let Some(page) = event.page {
                        delivered.push(page.index);
                    }
                })
                .unwrap();
            assert_eq!(update.reflow, Reflow::Region);
            assert!(delivered.iter().copied().eq(first..end));
            assert!(update.damage.iter().map(|d| d.page).eq(first..end));
            assert!(update.removed_pages.is_empty());
            let next = update.snapshot;
            let touched = next.statistics().reused_paragraphs + 1;
            assert!((width * 4..width * 4 + 64).contains(&touched));
            super::shared(&previous, &next, &delivered);
            compare(&engine, &next);
            previous = next;
        }
        assert!(original.pages().eq(previous.pages()));
    }
}

#[test]
fn split_rows_use_the_same_cuts_after_a_cursor_transfer_in_all_directions() {
    let (engine, base) = setup();
    let long = std::iter::repeat_n(PORT, 73).collect::<Vec<_>>().join(" ");
    for (mode, rtl) in
        [("horizontal-tb", false), ("horizontal-tb", true), ("vertical-rl", false), ("vertical-lr", false)]
    {
        for columns in [1, 2] {
            let mut config = base.clone();
            let vertical = mode != "horizontal-tb";
            let measure = if columns == 1 { 176 } else { 332 };
            config["layout"]["writingMode"] = json!(mode);
            config["layout"]["layoutType"] = json!(if columns == 1 { "single" } else { "double" });
            config["direction"] = json!(if rtl { "rtl" } else { "ltr" });
            config["page"]["width"]["value"] = json!(if vertical { 112 } else { measure });
            config["page"]["height"]["value"] = json!(if vertical { measure } else { 112 });
            config["page"]["margins"]["mirror"] = true.into();
            config["page"]["margins"]["left"]["value"] = 13.into();
            config["page"]["margins"]["right"]["value"] = 19.into();
            config["bodyText"]["snapToGrid"] = true.into();
            let mut rows = [PORT, SHORT, DAWN, SUN].into_iter().cycle().take(224).collect::<Vec<_>>();
            // These trailing paragraphs straddle different batch cuts.
            rows[85] = &long;
            rows[149] = &long;
            let source = rows.join("\n\n");
            let at = source.match_indices(SHORT).nth(5).unwrap().0;
            let mut s = engine.session(book(&source, &config)).unwrap();
            let original = s.compose().unwrap();
            let block = original.block_at(Position::new(0, at)).unwrap();
            let first = original.locations(block)[0].page;
            assert!(first > 0);
            let mut previous = original.clone();
            for (from, to) in [(SHORT, long.as_str()), (long.as_str(), SHORT)] {
                let mut delivered = Vec::new();
                let next = s
                    .edit_with(Edit::new(&previous, 0, at..at + from.len(), to), &CancellationToken::new(), |event| {
                        if let Some(page) = event.page {
                            delivered.push(page.index)
                        }
                    })
                    .unwrap();
                assert_eq!(next.reflow, Reflow::Publication, "{mode} {columns}");
                assert!(delivered.iter().copied().eq(next.damage.iter().map(|d| d.page)));
                assert!(delivered[0] > 0 && delivered[0] <= first);
                let view = next.snapshot;
                if to == long {
                    assert!(view.locations(block).len() > 8)
                }
                assert!(view.statistics().reused_paragraphs > 128);
                compare(&engine, &view);
                previous = view;
            }
            assert!(original.pages().eq(previous.pages()));
        }
    }
}

#[test]
fn edits_at_different_positions_keep_the_new_breaks_and_reverse_index_in_sync() {
    let (engine, config) = setup();
    let mut units = [PORT, SHORT, DAWN, SUN].repeat(93);
    let mut session = engine.session(book(&units.join("\n\n"), &config)).unwrap();
    let base = session.compose().unwrap();
    let mut previous = base.clone();
    let order = [92, 56, 1, 31, 75, 83, 67, 0, 45, 33, 90, 4, 91, 16, 24, 51];
    let mut resumed = 0;
    for position in order.iter().chain(order.iter().rev()) {
        let index = position * 4 + 1;
        let pos = units[..index].iter().map(|s| s.len() + 2).sum::<usize>();
        let id = postext_engine::BlockId { chapter: 0, index };
        assert_eq!(previous.block_at(Position::new(0, pos)), Some(id));
        let to = if units[index] == SHORT { LONG } else { SHORT };
        let edit = Edit::new(&previous, 0, pos..pos + units[index].len(), to);
        units[index] = to;
        let mut events = vec![];
        let update = session
            .edit_with(edit, &CancellationToken::new(), |event| {
                if let Some(p) = event.page {
                    events.push(p.index)
                }
            })
            .unwrap();
        let now = update.snapshot;
        let changed: Vec<_> =
            now.pages().enumerate().filter(|(i, page)| previous.page(*i) != Some(*page)).map(|(i, _)| i).collect();
        assert_eq!(changed, update.damage.iter().map(|d| d.page).collect::<Vec<_>>());
        if events.first().copied().unwrap_or_default() > 0 {
            resumed += 1;
            assert_eq!(events, changed);
        }
        assert_eq!(now.document().chapter(0).unwrap().source.text(), units.join("\n\n"));
        assert_eq!(update.removed_pages, now.page_count().min(previous.page_count())..previous.page_count());
        assert_eq!(now.statistics().reused_pages, now.page_count() - changed.len());
        compare(&engine, &now);
        previous = now;
    }
    assert!(resumed >= order.len());
    assert!(base.pages().eq(previous.pages()));
    compare(&engine, &base);
}
