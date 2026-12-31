//! Text shared by differently sized frames. Measurements belong to
//! each slot, while the story, glyph clusters and edit addresses persist.
use postext_engine::{CancellationToken, Chapter, Document, Edit, Engine, Error, Selection, Snapshot};
use serde_json::{Value, json};

const TEXT: &str = "Going back through the small towns of the valley, the road passes the old school and crosses the river near the market.";
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn px(n: usize) -> Value {
    json!({"unit":"px","value":n})
}
fn passage() -> String {
    format!("{TEXT} {TEXT} Summer by the river.")
}
fn story(text: &str) -> String {
    format!("::::page{{template=p}}\n:::frame{{slot=slot0}}\n{text}\n:::\n::::")
}
fn book(text: &str, widths: &[usize], depth: usize, last: usize, repeat: bool, style: &str) -> Document {
    let frames: Vec<_> = widths
        .iter()
        .enumerate()
        .map(|(i, &w)| {
            let final_slot = i + 1 == widths.len();
            let mut frame = json!({"name":format!("slot{i}"),"width":px(w),"height":px(if final_slot{last}else{depth}),
            "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(60+i*520),"y":px(65)}}});
            if !final_slot {
                frame["next"] = json!(format!("slot{}", i + 1));
            } else if repeat {
                frame["overflow"] = json!({"continueIn":"next-page","mark":false});
            }
            frame
        })
        .collect();
    let config = json!({
        "page":{"width":px(1820),"height":px(1820)},"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),"firstLineIndent":px(0),
            "textAlign":style,"snapToGrid":false,"hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","area":"trim","frames":frames}]
    });
    Document::book("River", "en", vec![Chapter::new("x.md", "Water", story(text))], config).unwrap()
}

fn words(v: &Snapshot, slot: &str) -> Vec<String> {
    v.page(0)
        .unwrap()
        .frame_content(slot)
        .unwrap()
        .iter()
        .flat_map(|f| f.lines.iter())
        .map(|l| l.text().to_owned())
        .collect()
}

fn assert_story(v: &Snapshot, src: &str) {
    let raw = story(src);
    let mut every = vec![];
    let mut last = 0;
    for p in v.pages() {
        for frame in p.composed.as_ref().unwrap().frames.iter() {
            for f in &p.fragments[frame.fragments.clone()] {
                for l in f.lines.iter() {
                    let r = v.line_source(f, l).unwrap();
                    assert!(r.bytes().start >= last && !r.bytes().is_empty(), "{:?} {last} {}", r.bytes(), l.text());
                    assert_eq!(&raw[r.bytes()], l.text());
                    last = r.bytes().end;
                    let select = Selection::from(r);
                    assert_eq!(v.selected_source(select, "").unwrap(), l.text());
                    assert!(v.highlights(&[select]).unwrap().iter().any(|h| h.location.page == p.index));
                    every.push(l.text());
                }
            }
        }
    }
    assert!(src.split_whitespace().eq(every.iter().flat_map(|s| s.split_whitespace())));
}

#[test]
fn unchanged_prefix_and_rebroken_tail_survive_two_width_changes() {
    let e = engine();
    let text = passage();
    let v = e.compose(&book(&text, &[460, 241, 588], 126, 1580, false, "left")).unwrap();
    let same = e.compose(&book(&text, &[460, 460, 460], 126, 1580, false, "left")).unwrap();
    assert_eq!(words(&v, "slot0"), words(&same, "slot0"));
    assert_eq!(words(&v, "slot1"), ["market. Going", "back through", "the small towns"]);
    assert_eq!(words(&v, "slot2").last().unwrap(), "by the river.");
    let sheet = v.page(0).unwrap().composed.as_ref().unwrap();
    for pair in sheet.frames.windows(2) {
        assert_eq!(pair[0].continues_to.as_ref(), Some(&pair[1].id));
        assert_eq!(pair[1].continued_from.as_ref(), Some(&pair[0].id));
    }
    assert_story(&v, &text);
    let justified = e.compose(&book(&text, &[510, 280], 126, 1580, false, "justify")).unwrap();
    let tail = words(&justified, "slot1");
    assert_eq!(tail.len(), 6);
    assert_eq!(tail[0], "through the small");
    assert_story(&justified, &text);
}

#[test]
fn unused_and_skipped_slots_do_not_repeat_content() {
    let e = engine();
    let one = e.compose(&book("One.", &[510, 280], 126, 1580, false, "left")).unwrap();
    assert_eq!(words(&one, "slot0"), ["One."]);
    assert!(words(&one, "slot1").is_empty());
    let skip = e.compose(&book(TEXT, &[510, 280], 20, 1580, false, "left")).unwrap();
    assert!(words(&skip, "slot0").is_empty());
    assert_story(&skip, TEXT);
}

#[test]
fn one_terminal_scale_applies_to_the_linked_story_only() {
    let e = engine();
    let text = passage();
    let v = e.compose(&book(&text, &[510, 280], 126, 126, false, "left")).unwrap();
    let sheet = v.page(0).unwrap().composed.as_ref().unwrap();
    assert!(sheet.frames[0].scale < 1.);
    assert_eq!(sheet.frames[0].scale, sheet.frames[1].scale);
    assert!(sheet.frames[1].overflow > 0.);
    assert_story(&v, &text);
}

#[test]
fn repeated_turns_cancel_and_then_recover_after_a_real_edit() {
    let e = engine();
    let text = (1..=6).map(|i| format!("{i} {TEXT}")).collect::<Vec<_>>().join("\n\n");
    let mut session = e.session(book(&text, &[510, 280], 126, 168, true, "left")).unwrap();
    let old = session.compose().unwrap();
    assert!(old.page_count() > 1);
    assert_story(&old, &text);
    let start = story(&text).find("river").unwrap();
    let edit = Edit::new(&old, 0, start..start + 5, "café on the opposite bank");
    let token = CancellationToken::new();
    let err = session.edit_with(edit.clone(), &token, |_| token.cancel());
    assert!(matches!(err, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let updated = session.edit(edit.clone()).unwrap().snapshot;
    assert_eq!(session.edit(edit).unwrap_err(), Error::StaleRevision);
    let fresh = e.compose(updated.document()).unwrap();
    assert!(updated.pages().eq(fresh.pages()));
    assert_eq!(updated.diagnostics(), fresh.diagnostics());
    assert_story(&old, &text);
    assert_story(&updated, &text.replacen("river", "café on the opposite bank", 1));
}

fn rows(pages: usize) -> String {
    (0..4 * pages).map(|i| format!("Row {i}")).collect::<Vec<_>>().join("\n\n")
}

#[test]
fn alternating_measures_bound_work_without_moving_the_publication_ceiling() {
    use postext_engine::ContinuationPolicy;
    let mut e = engine();
    for (n, actual) in [(20, 17), (96, 96)] {
        if actual == n {
            e.set_continuation_policy(ContinuationPolicy::UntilPageLimit);
        }
        let text = rows(n);
        let mut session = e.session(book(&text, &[510, 280], 84, 84, true, "left")).unwrap();
        let initial = session.compose().unwrap();
        assert_eq!(initial.page_count(), actual);
        assert!(initial.statistics().measured <= 12 * n);
        assert_story(&initial, &text);
        let mut raw = story(&text);
        let mut v = initial.clone();
        for row in [2 * n, 2 * n + 2, 4 * n - 1] {
            let from = raw.find(&format!("Row {row}\n")).unwrap();
            let update = session.edit(Edit::new(&v, 0, from..from + 3, "Bay")).unwrap();
            assert_eq!(update.damage.len(), 1);
            raw.replace_range(from..from + 3, "Bay");
            v = update.snapshot;
            assert_eq!(v.page_count(), actual);
            assert!(v.statistics().measured <= 12 * n);
            let fresh = e.compose(v.document()).unwrap();
            assert!(v.pages().eq(fresh.pages()));
            assert_eq!(v.diagnostics(), fresh.diagnostics());
        }
        assert_story(&initial, &text);
        assert_story(
            &v,
            raw.strip_prefix("::::page{template=p}\n:::frame{slot=slot0}\n")
                .unwrap()
                .strip_suffix("\n:::\n::::")
                .unwrap(),
        );
    }
}

#[test]
fn equal_neighbours_and_alternating_measures_preserve_a_split_child_and_its_source() {
    use postext_engine::ContinuationPolicy;
    let mut e = engine();
    e.set_continuation_policy(ContinuationPolicy::UntilPageLimit);
    let text = (1..=16).map(|i| format!("Row {i}\n\n{}", passage())).collect::<Vec<_>>().join("\n\n");
    for widths in [[280, 510, 510], [510, 280, 510], [280, 280, 510], [510, 280, 408]] {
        let v = e.compose(&book(&text, &widths, 126, 168, true, "left")).unwrap();
        assert!(v.page_count() > 5);
        assert_story(&v, &text);
    }
}

fn compare_revision(e: &Engine, v: &Snapshot) {
    use postext_engine::{Affinity, Position};
    let fresh = e.compose(v.document()).unwrap();
    assert!(fresh.pages().eq(v.pages()));
    assert_eq!(fresh.diagnostics(), v.diagnostics());
    for page in v.pages() {
        for frame in page.composed.as_ref().unwrap().frames.iter() {
            let at = page.index;
            let name = &frame.name;
            assert_eq!(v.frame_source(at, name), fresh.frame_source(at, name));
            assert_eq!(v.exchange_frame_source(at, name), fresh.exchange_frame_source(at, name));
        }
        for f in page.fragments.iter() {
            let range = v.source(f.block).unwrap();
            assert_eq!(Some(range), fresh.source(f.block));
            let pos = Position::new(0, range.start.utf8);
            assert_eq!(v.caret(pos, Affinity::Downstream), fresh.caret(pos, Affinity::Downstream));
        }
    }
}

#[test]
fn edits_keep_the_visible_measure_and_seed_the_next_pass_at_the_head_width() {
    use postext_engine::Reflow;
    for align in ["left", "right", "center"] {
        let e = engine();
        let text = rows(7);
        let mut session = e.session(book(&text, &[510, 280], 84, 84, true, align)).unwrap();
        let mut raw = story(&text);
        let initial = session.compose().unwrap();
        let mut v = initial.clone();
        for (row, to, width) in [(14, "Café", 280.), (16, "Rivière", 510.), (26, "Île", 280.), (0, "A", 510.)] {
            let start = raw.find(&format!("Row {row}\n")).unwrap();
            let at = raw[..start].encode_utf16().count();
            let edit = Edit::utf16(&v, 0, at..at + 3, to).unwrap();
            let preview = session.preview(edit.clone()).unwrap().unwrap();
            assert!(preview.preserves_flow);
            assert_eq!(preview.paragraph.lines[0].measure, width);
            let stop = CancellationToken::new();
            let attempt = session.edit_with(edit.clone(), &stop, |p| {
                if p.stage == postext_engine::Stage::Complete {
                    stop.cancel()
                }
            });
            assert!(matches!(attempt, Err(Error::Cancelled)));
            assert_eq!(session.snapshot().unwrap().revision(), v.revision());
            let update = session.edit(edit.clone()).unwrap();
            assert_eq!(session.edit(edit).unwrap_err(), Error::StaleRevision);
            assert_eq!(update.reflow, Reflow::Paragraph);
            assert_eq!(update.damage.len(), 1);
            assert_eq!(update.damage[0].page, row / 4);
            assert_eq!(update.damage[0].block, Some(preview.block));
            assert_eq!(update.snapshot.statistics().parsed_blocks, 1);
            assert_eq!(update.snapshot.statistics().composed_pages, 1);
            assert!(update.snapshot.statistics().measured <= 3);
            assert_eq!(update.snapshot.statistics().reused_pages, 6);
            raw.replace_range(start..start + 3, to);
            v = update.snapshot;
            let f = v.fragment(v.locations(preview.block)[0]).unwrap();
            assert_eq!(preview.paragraph.lines[0], f.lines[0].line);
            compare_revision(&e, &v);
        }
        assert_story(&initial, &text);
        // A real flow change uses all the edited paragraphs as input.
        let start = raw.find("Row 2\n").unwrap();
        let edit = Edit::new(&v, 0, start..start + 3, TEXT);
        assert!(!session.preview(edit.clone()).unwrap().unwrap().preserves_flow);
        let update = session.edit(edit).unwrap();
        assert_eq!(update.reflow, Reflow::Publication);
        compare_revision(&e, &update.snapshot);
        // An odd number of rows remains. The two-row minimum forces
        // overflow on the last sheet, so no change may use that plan.
        let over = update.snapshot;
        raw.replace_range(start..start + 3, TEXT);
        let next = raw.find("Rivière").unwrap();
        let short = Edit::new(&over, 0, next..next + "Rivière".len(), "Val");
        assert!(!session.preview(short).unwrap().unwrap().preserves_flow);
        let start = raw.find("Row 3\n").unwrap();
        let balanced = session.edit(Edit::new(&over, 0, start..start + 3, TEXT)).unwrap();
        assert_eq!(balanced.reflow, Reflow::Publication);
        let moved = balanced.snapshot;
        compare_revision(&e, &moved);
        raw.replace_range(start..start + 3, TEXT);
        let next = raw.find("Rivière").unwrap();
        let edit = Edit::new(&moved, 0, next..next + "Rivière".len(), "Val");
        let later = session.edit(edit).unwrap();
        assert_eq!(later.reflow, Reflow::Paragraph);
        compare_revision(&e, &later.snapshot);
        compare_revision(&e, &v);
        assert_story(&initial, &text);
    }
}

#[test]
fn a_linked_frame_owns_the_paragraph_it_starts_inside_a_column_group() {
    let rows = |word: &str, n: usize| (0..n).map(|i| format!("{word} {i}")).collect::<Vec<_>>().join("  \n");
    for count in [6, 24] {
        let first = rows("River", count);
        let last = rows("Canal", 22);
        let text = format!("Before 🌊.\n\n:::columns{{count=2}}\n{first}\n\n{last}\n:::\n\nAfter.");
        let s = story(&text);
        let v = engine().compose(&book(&text, &[800, 800], 354, 1500, false, "left")).unwrap();
        let p = v.page(0).unwrap();
        let entered = p.frame_content("slot0").unwrap().last().unwrap();
        let next = p.frame_content("slot1").unwrap();
        let partial = v.source(entered.block).unwrap();
        let expected = if count == 6 { &last } else { &first };
        assert_eq!(&s[partial.bytes()], expected);
        assert!(next.iter().any(|f| f.block == entered.block && f.first_line > 0));
        assert_eq!(v.frame_source(0, "slot0").unwrap().end, partial.end);
        let tree = v.document_tree();
        let frame = &tree["pages"][0]["composed"]["frames"][0];
        assert_eq!(frame["sourceEnd"], partial.end.utf16);
    }
}
