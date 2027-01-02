//! The fence changes measure before any words are broken. Keep the
//! original block offsets and caret targets when moving across gutters.
use super::{Edit, Target, Value, book, id, json, proofs::engine, resources::settings};
use postext_engine::{Rect, Snapshot};

fn style(height: usize) -> Value {
    let mut cfg = settings();
    cfg["bodyText"]["lineHeight"] = json!({"value":13,"unit":"pt"});
    cfg["bodyText"]["paragraphSpacing"] = json!(false);
    cfg["page"]["height"]["value"] = json!(height);
    cfg["layout"]["gutterWidth"] = json!({"value":12,"unit":"pt"});
    cfg
}

fn rows(n: usize) -> String {
    (1..=n).map(|i| format!("Shore {i} coast.")).collect::<Vec<_>>().join("\n\n")
}

fn fence(attrs: &str, body: &str) -> String {
    format!("Marée.\n\n:::columns{{{attrs}}}\n{body}\n:::\n\nAfter.")
}

fn check(snapshot: &Snapshot, count: usize, depth: f64, first_cut: usize) {
    let p = snapshot.page(0).unwrap();
    let f = &p.fragments[1];
    let frame = f.callout.as_ref().expect("flowing columns own a physical frame");
    assert_eq!(frame.children, 2..2 + count);
    assert_eq!(f.bounds, Rect::new(20., 33., 360., depth));
    assert_eq!(frame.body, f.bounds);
    assert_eq!(f.block, id(1));
    for (i, child) in p.fragments[frame.children.clone()].iter().enumerate() {
        let start = if i < first_cut { 0 } else { first_cut };
        let x = if i < first_cut { 20. } else { 206.5 };
        let line = &child.lines[0];
        assert_eq!((line.bounds.x, line.bounds.y), (x, 33. + (i - start) as f64 * 13.));
        assert_eq!(child.parent, Some(1));
        assert_eq!(child.block, id(i + 2));
        let hit = snapshot.hit_test(0, line.bounds.center()).unwrap();
        let Target::Text(at) = hit.target else { panic!("expected a body line") };
        assert_eq!(snapshot.line(at.line).unwrap().text(), line.text());
        let source = snapshot.source(child.block).unwrap();
        assert!(source.start.utf8 <= hit.source.start.utf8 && hit.source.end.utf8 <= source.end.utf8);
    }
    assert_eq!(p.fragments.last().unwrap().lines[0].bounds.y, 33. + depth);
}

#[test]
fn the_next_paragraph_and_edit_follow_the_balanced_group() {
    let e = engine();
    let src = fence("count=2", &rows(6));
    let mut session = e.session(book(&src, style(300))).unwrap();
    let a = session.compose().unwrap();
    check(&a, 6, 39., 3);
    let at = src.find("Shore").unwrap();
    let b = session.edit(Edit::new(&a, 0, at..at, "New context.\n\n")).unwrap().snapshot;
    check(&b, 7, 52., 4);
    let fresh = e.compose(&book(&fence("count=2", &format!("New context.\n\n{}", rows(6))), style(300))).unwrap();
    assert_eq!(b.page(0).unwrap().fragments, fresh.page(0).unwrap().fragments);
    check(&a, 6, 39., 3);
}

#[test]
fn explicit_starts_are_one_based_and_are_recomputed_after_edits() {
    let e = engine();
    let src = fence(r#"count=2 breaks="3""#, &rows(6));
    let mut s = e.session(book(&src, style(300))).unwrap();
    let a = s.compose().unwrap();
    check(&a, 6, 52., 2);
    let i = src.find("Shore").unwrap();
    let b = s.edit(Edit::new(&a, 0, i..i, "New context.\n\n")).unwrap().snapshot;
    check(&b, 7, 65., 2);
}

#[test]
fn the_historical_opt_out_leaves_body_text_at_full_width() {
    let mut cfg = style(300);
    cfg["layout"]["flowColumns"] = json!(false);
    let v = engine().compose(&book(&fence("count=2", &rows(6)), cfg)).unwrap();
    let p = v.page(0).unwrap();
    assert!(p.fragments.iter().all(|f| f.callout.is_none() && f.bounds.x == 20.));
    assert_eq!(p.fragments.last().unwrap().lines[0].bounds.y, 111.);
}

fn stanzas() -> String {
    (1..=16).map(|i| format!("Shore {i} one\\\nline two\\\nline three.")).collect::<Vec<_>>().join("\n\n")
}

#[test]
fn parallel_streams_keep_each_column_across_pages_and_edits() {
    let source = fence("count=2 breaks=9", &stanzas());
    let e = engine();
    let mut session = e.session(book(&source, style(163))).unwrap();
    let first = session.compose().unwrap();
    let depths = |v: &Snapshot| {
        v.pages()
            .flat_map(|p| p.fragments.iter())
            .filter_map(|f| f.callout.as_ref().map(|b| b.body.height))
            .collect::<Vec<_>>()
    };
    assert_eq!(depths(&first), [78., 117., 117.]);
    let mut seen = [vec![], vec![]];
    for (n, p) in first.pages().take(3).enumerate() {
        let g = p.fragments.iter().find_map(|f| f.callout.as_ref()).unwrap().groups.first().unwrap();
        assert_eq!(g.continued, n > 0);
        assert!(g.parallel);
        for (i, c) in g.columns.iter().enumerate() {
            let fragments = &p.fragments[c.children.clone()];
            assert_eq!(fragments.len(), if n == 0 { 2 } else { 3 });
            for f in fragments {
                assert_eq!(f.bounds.x, c.bounds.x);
                assert_eq!(f.lines.len(), 3);
                let hit = first.hit_test(n, f.lines[1].bounds.center()).unwrap();
                assert_eq!(hit.source.chapter, 0);
                seen[i].push(f.block);
            }
        }
    }
    assert_eq!(seen, [(2..10).map(id).collect::<Vec<_>>(), (10..18).map(id).collect()]);
    let at = source.find("Shore").unwrap();
    let edit = "New context.\n\n";
    let next = session.edit(Edit::new(&first, 0, at..at, edit)).unwrap().snapshot;
    assert_eq!(depths(&next), [91., 117., 117., 39.]);
    let final_box = next.page(3).unwrap().fragments[0].callout.as_ref().unwrap();
    assert!(final_box.groups[0].columns[0].children.is_empty());
    assert_eq!(final_box.groups[0].columns[1].children.len(), 1);
    let fresh = e.compose(&book(&fence("count=2 breaks=9", &format!("{edit}{}", stanzas())), style(163))).unwrap();
    for (n, p) in fresh.pages().enumerate() {
        assert_eq!(next.page(n).unwrap().fragments, p.fragments);
    }
    assert_eq!(depths(&first), [78., 117., 117.]);
}

#[test]
fn unknown_flows_keep_the_opening_range_and_narrow_slots_warn_once() {
    use postext_engine::quality::ColumnConcern;
    let e = engine();
    let src = fence("count=6 flow=zigzag", &rows(38));
    for flow in [true, false] {
        let mut cfg = style(163);
        cfg["layout"]["flowColumns"] = json!(flow);
        cfg["page"]["width"]["value"] = json!(240);
        let snap = e.compose(&book(&src, cfg)).unwrap();
        let notices = snap.column_notices();
        assert_eq!(notices.len(), if flow { 2 } else { 1 });
        let open = &notices[0];
        assert_eq!(open.page, Some(0));
        assert_eq!(&src[open.source.bytes()], ":::columns{count=6 flow=zigzag}");
        assert_eq!(open.concern, ColumnConcern::UnknownFlow { value: "zigzag".into() });
        if flow {
            assert_eq!(notices[1].source, open.source);
            assert_eq!(notices[1].concern, ColumnConcern::TooNarrow { columns: 6, width_px: 22.5 });
            assert!(snap.page_count() > 1);
        }
        let cancel = postext_engine::CancellationToken::new();
        cancel.cancel();
        assert!(snap.column_notices_with(&cancel).is_err());
    }
}

#[test]
fn narrow_columns_keep_each_stream_clear_even_without_room_for_a_hyphen() {
    let e = engine();
    let text = "The river rises in the hills and runs through the valley.";
    let second = "Three evenings by the harbour.";
    let group = format!("{text}\n\n{second}");
    for (width, attr) in [(63, "count=2"), (63, "count=2 breaks=2"), (83, "count=2 rule")] {
        let mut cfg = style(219);
        cfg["page"]["width"]["value"] = json!(width);
        cfg["bodyText"]["fontFamily"] = json!("EB Garamond");
        cfg["bodyText"]["textAlign"] = json!("justify");
        cfg["bodyText"]["hyphenation"] = json!({"enabled":true});
        cfg["bodyText"]["firstLineIndent"] = json!({"value":15,"unit":"pt"});
        let source = format!(":::columns{{{attr}}}\n{group}\n:::");
        let mut s = e.session(book(&source, cfg.clone())).unwrap();
        let before = s.compose().unwrap();
        let at = source.find("river").unwrap();
        let edit = "a\u{301}zure ";
        let after = s.edit(Edit::new(&before, 0, at..at, edit)).unwrap().snapshot;
        let fresh = e.compose(&book(&source.replacen("river", &format!("{edit}river"), 1), cfg)).unwrap();
        assert_eq!(after.page_count(), fresh.page_count());
        for (page, new) in after.pages().zip(fresh.pages()) {
            assert_eq!(page.fragments, new.fragments);
        }
        for (v, input) in [(&before, group.clone()), (&after, group.replace("river", &format!("{edit}river")))] {
            assert_eq!(v.column_notices().len(), 1);
            let mut out = [String::new(), String::new()];
            let mut divided = false;
            for page in v.pages() {
                for g in page.fragments.iter().filter_map(|f| f.column_group()) {
                    assert_eq!(g.columns.len(), 2);
                    assert_eq!(g.parallel, attr.contains("breaks"));
                    assert_eq!(g.rules.len(), usize::from(attr.contains("rule")));
                    let mut previous = Vec::new();
                    for (stream, col) in g.columns.iter().enumerate() {
                        let mut ink = Vec::new();
                        for f in &page.fragments[col.children.clone()] {
                            for l in f.lines.iter() {
                                assert!(!l.text().starts_with('\u{301}'));
                                if g.parallel {
                                    assert_eq!(f.block, id(stream + 1));
                                }
                                out[f.block.index - 1].push_str(l.text());
                                divided |= l.line.word_divided == Some(postext_engine::WordDivision::Character);
                                if let Some(b) = l.ink_bounds() {
                                    assert!(!previous.iter().any(|other| b.intersects(*other)), "{width} {attr} {b:?}");
                                    ink.push(b);
                                }
                            }
                        }
                        previous = ink;
                    }
                }
            }
            let letters = |s: &str| s.chars().filter(|c| c.is_alphabetic() || *c == '\u{301}').collect::<String>();
            for (actual, expected) in out.iter().zip(input.split("\n\n")) {
                assert_eq!(letters(actual), letters(expected));
            }
            if width == 63 {
                assert!(divided);
            }
        }
    }
}

#[test]
fn the_indent_returns_when_the_column_gets_its_measure_back() {
    let e = engine();
    let mut cfg = style(300);
    cfg["page"]["width"]["value"] = json!(129);
    cfg["bodyText"]["firstLineIndent"] = json!({"value":15,"unit":"pt"});
    let source = ":::columns{count=2}\nThe river rises in the hills.\n\nThe boats wait.\n:::";
    let count = source.find('2').unwrap();
    let mut session = e.session(book(source, cfg)).unwrap();
    let first = session.compose().unwrap();
    let indent = |v: &Snapshot| {
        let p = v.page(0).unwrap();
        let col = &p.fragments[0].column_group().unwrap().columns[0];
        p.fragments[col.children.start].lines[0].bounds.x - col.bounds.x
    };
    assert_eq!(indent(&first), 15.);
    let narrow = session.edit(Edit::new(&first, 0, count..count + 1, "4")).unwrap().snapshot;
    assert_eq!(indent(&narrow), 0.);
    let wide = session.edit(Edit::new(&narrow, 0, count..count + 1, "2")).unwrap().snapshot;
    assert_eq!(indent(&wide), 15.);
    assert_eq!(wide.page_tree(0), first.page_tree(0));
}

#[test]
fn the_group_frame_has_a_source_but_adds_no_text_to_reading_order() {
    let source = fence("count=2 rule", &rows(6));
    let snap = engine().compose(&book(&source, style(300))).unwrap();
    let p = snap.page(0).unwrap();
    let owner = &p.fragments[1];
    let group = &owner.callout.as_ref().unwrap().groups[0];
    assert_eq!(snap.interchange_index(owner), 1);
    assert_eq!(snap.interchange_index(&p.fragments[2]), 3);
    assert_eq!(snap.interchange_index(p.fragments.last().unwrap()), 11);
    assert_eq!(
        &source[snap.fragment_source(owner).unwrap().bytes()],
        format!(":::columns{{count=2 rule}}\n{}\n:::", rows(6))
    );
    assert_eq!(group.rules.len(), 1);
    assert_eq!(group.columns[0].children, 2..5);
    assert_eq!(group.columns[1].children, 5..8);
    assert_eq!(snap.reading_order().map(|r| r.id).collect::<Vec<_>>(), [0, 2, 3, 4, 5, 6, 7, 9].map(id));
}

fn noted(before: usize, after: usize, tail: bool) -> String {
    let end = if tail { "\n\nAfter." } else { "" };
    format!(
        "Marée.\n\n:::columns{{count=2}}\n{}\n\nShore[^n].\n\nRoad[^m].\n\n{}\n:::{end}\n\n[^n]: At the coast.\n\n[^m]: Next to the road.",
        rows(before),
        rows(after)
    )
}

#[test]
fn pending_notes_after_a_cut_keep_the_group_height_and_the_first_caller() {
    let e = engine();
    let src = noted(14, 12, true);
    let at = src.find("Shore[^").unwrap();
    let mut session = e.session(book(&src, style(191))).unwrap();
    let original = session.compose().unwrap();
    let update = session.edit(Edit::new(&original, 0, at..at, "New context.\n\n")).unwrap();
    let mut edited = src.clone();
    edited.insert_str(at, "New context.\n\n");
    let clean = e.compose(&book(&edited, style(191))).unwrap();
    for (view, source, first) in [(&original, &src, 17), (&update.snapshot, &edited, 18), (&clean, &edited, 18)] {
        assert_eq!(view.page_count(), 2);
        assert!(view.statistics().converged);
        assert!(view.diagnostics().iter().all(|d| d.code != "float-convergence"));
        let start = view.page(0).unwrap();
        assert_eq!(start.fragments[1].bounds, Rect::new(20., 33., 360., 130.));
        assert_eq!(start.notes().count(), 0);
        let last = view.page(1).unwrap();
        assert_eq!(last.note_areas.len(), 1);
        assert_eq!(last.note_areas[0].bounds, Rect::new(20., 141.5, 360., 29.5));
        assert_eq!(last.notes().count(), 2);
        for (i, n) in last.notes().enumerate() {
            assert_eq!(view.interchange_index(n), first + i);
            let line = &n.lines[0];
            let range = view.line_source(n, line).unwrap();
            assert_eq!(&source[range.bytes()], ["At the coast.", "Next to the road."][i]);
            let hit = view.hit_test(1, line.bounds.center()).unwrap();
            assert_eq!(hit.source.chapter, range.chapter);
            assert!(range.start.utf8 <= hit.source.start.utf8 && hit.source.end.utf8 <= range.end.utf8);
        }
    }
    for i in 0..2 {
        assert_eq!(update.snapshot.page(i).unwrap().fragments, clean.page(i).unwrap().fragments);
    }
}

#[test]
fn terminal_notes_use_a_free_slot_only_when_the_last_group_needs_it() {
    for (layout, height, destination, col) in
        [("single", 191., 1, 0), ("double", 191., 0, 1), ("single", 199.5, 0, 0), ("single", 199.48, 1, 0)]
    {
        let mut cfg = style(191);
        cfg["layout"]["layoutType"] = layout.into();
        cfg["page"]["height"]["value"] = height.into();
        if layout == "double" {
            cfg["page"]["width"]["value"] = 540.into();
        }
        let src = noted(8, 8, false);
        if layout == "double" {
            // The original last/double/tight control explicitly disables
            // balancing. With default settings the same group splits and
            // both columns finish above the very same note area.
            let balanced = engine().compose(&book(&src, cfg.clone())).unwrap();
            let page = balanced.page(0).unwrap();
            assert!(balanced.statistics().converged);
            assert_eq!(balanced.page_count(), 1);
            let frames = page.fragments.iter().filter(|f| f.column_group().is_some()).map(|f| f.bounds.height);
            assert_eq!(frames.collect::<Vec<_>>(), [52., 65.]);
            assert!(page.columns.iter().all(|c| c.flow_bounds.height == 65. && c.used == 65.));
            assert_eq!(page.note_areas[0].bounds.y, 141.5);
            assert_eq!(page.notes().map(|n| n.column).collect::<Vec<_>>(), [1, 1]);
            cfg["headings"]["balancing"]["enabled"] = false.into();
        }
        let view = engine().compose(&book(&src, cfg)).unwrap();
        assert_eq!(view.page_count(), destination + 1, "{layout} {height}");
        let group = &view.page(0).unwrap().fragments[1];
        assert_eq!(group.bounds.height, 117.);
        let last = view.page(destination).unwrap();
        let area = &last.note_areas[0];
        assert_eq!(last.notes().map(|n| n.column).collect::<Vec<_>>(), [col, col]);
        if destination == 0 && col == 0 {
            assert_eq!(group.bounds.bottom(), area.bounds.y);
        }
        assert!(view.statistics().converged);
    }
}

#[test]
fn the_receiving_row_follows_a_pending_set_past_an_already_chosen_cut() {
    // A row on its own fits under the group, the two notes do not.
    let src = noted(8, 8, true);
    for (layout, destination, column) in [("single", 1, 0), ("double", 0, 1)] {
        let mut cfg = style(191);
        cfg["layout"]["layoutType"] = layout.into();
        if layout == "double" {
            cfg["page"]["width"]["value"] = 540.into();
            // Level columns would divide the group between them.
            cfg["headings"]["balancing"]["trailing"] = false.into();
        }
        let view = engine().compose(&book(&src, cfg)).unwrap();
        assert!(view.statistics().converged);
        assert_eq!(view.page_count(), destination + 1);
        assert_eq!(view.page(0).unwrap().fragments[1].bounds.height, 117.);
        let last = view.page(destination).unwrap();
        let receiver = last.fragments.iter().find(|f| f.lines.iter().any(|l| l.text() == "After.")).unwrap();
        assert_eq!(receiver.column, column);
        assert_eq!(receiver.bounds.y, 20.);
        assert_eq!(last.notes().map(|n| n.column).collect::<Vec<_>>(), [column, column]);
    }
}

#[test]
fn the_second_vertical_stack_translates_its_alphabetic_axis_without_moving_glyphs() {
    let mut cfg = style(400);
    cfg["page"]["width"]["value"] = 191.into();
    cfg["layout"]["writingMode"] = "vertical-rl".into();
    let view = engine().compose(&book(&noted(10, 8, false), cfg)).unwrap();
    let first = view.page(0).unwrap();
    let axes = view.styles().page.page_to_flow(first.trim);
    let at = |i: usize| {
        let l = &first.fragments[i].lines[0];
        let b = l.exchange_bounds(axes);
        assert_eq!(b.y, 33.);
        assert_eq!(l.baseline(), l.bounds.x + l.bounds.width * 0.5);
        b.y + l.exchange_baseline(view.fonts())
    };
    assert_eq!(at(2), 33. + 10.3);
    assert_eq!(at(12), ((10.3 + 130.) - 130.) + 33.);
}

#[test]
fn balancing_the_next_page_cannot_free_space_for_a_note_over_an_earlier_box() {
    let e = engine();
    let mut paragraphs = vec!["Shore."; 25];
    paragraphs[19] = "Shore[^n].";
    let text = format!(":::callout{{type=card}}\n{}\n\n[^n]: {}\n:::\n", paragraphs.join("\n\n"), "Coast. ".repeat(11));
    for kind in ["double", "oneAndHalf"] {
        let mut cfg = style(204);
        cfg["layout"]["layoutType"] = json!(kind);
        cfg["calloutStyles"][0]["keepTogether"] = json!(false);
        let view = e.compose(&book(&text, cfg)).unwrap();
        assert_eq!(view.page_count(), 2);
        // The second column has less than one line left under the callout.
        // Only the following page has room for the pending definition.
        assert_eq!(view.page(0).unwrap().notes().count(), 0, "{kind}");
        let last = view.page(1).unwrap();
        assert_eq!(last.notes().count(), 1, "{kind}");
        let area = last.note_areas[0].bounds;
        for f in last.fragments.iter().filter(|f| f.parent.is_some()) {
            assert!(f.bounds.bottom() <= area.y, "{kind}");
        }
    }
}

#[test]
fn a_terminal_frame_spends_the_full_depth_on_notes() {
    // At 13 words per line the first note has twelve lines. The second
    // fits in the same frame only when no body row is charged there.
    let src = noted(10, 8, false).replace("At the coast.", "Shore. ".repeat(150).trim());
    let view = engine().compose(&book(&src, style(191))).unwrap();
    assert_eq!(view.page_count(), 2);
    let last = view.page(1).unwrap();
    assert_eq!(last.notes().map(|n| n.lines.len()).collect::<Vec<_>>(), [12, 1]);
    assert_eq!(last.note_areas[0].bounds, Rect::new(20., 31.5, 360., 139.5));
}

#[test]
fn a_continued_definition_keeps_the_first_caller_and_all_source_words() {
    let src = noted(10, 8, false).replace("At the coast.", "Shore. ".repeat(300).trim());
    let view = engine().compose(&book(&src, style(191))).unwrap();
    assert_eq!(view.page_count(), 3);
    let mut next = src.find("Shore. Shore.").unwrap();
    let mut rows = 0;
    for page in view.pages().skip(1) {
        let area = &page.note_areas[0];
        assert!(area.bounds.y >= 20. && area.bounds.bottom() <= 171.);
        let note = page.notes().next().unwrap();
        assert_eq!(view.interchange_index(note), 13);
        assert_eq!(note.first_line, rows);
        for line in note.lines.iter() {
            let at = view.line_source(note, line).unwrap().bytes();
            assert_eq!(at.start, next);
            next = at.end + 1;
            rows += 1;
        }
    }
    assert_eq!(rows, 24);
    assert_eq!(next, src.find("\n\n[^m]:").unwrap() + 1);
    assert_eq!(view.page(1).unwrap().notes().next().unwrap().lines.len(), 14);
}

#[test]
fn an_oversized_direct_note_preserves_earlier_lines_and_the_next_caller() {
    let src = format!(
        "Marée.\n\nNew context.\n\nShore[^n].\n\nRoad[^m].\n\n{}\n\n[^n]: {}\n\n[^m]: Next to the road.",
        rows(13),
        "Shore. ".repeat(300).trim()
    );
    let view = engine().compose(&book(&src, style(191))).unwrap();
    assert!(view.statistics().converged);
    let first = view.page(0).unwrap();
    assert_eq!(first.fragments.len(), 2);
    assert_eq!(first.notes().count(), 0);
    for (sheet, start) in [(1, 0), (2, 12)] {
        let page = view.page(sheet).unwrap();
        let note = page.notes().next().unwrap();
        assert_eq!(view.interchange_index(note), 2);
        assert_eq!(note.first_line, start);
        assert_eq!(note.lines.len(), 12);
    }
    let next = view.page(3).unwrap();
    assert_eq!(view.interchange_index(&next.fragments[0]), 3);
    assert_eq!(view.interchange_index(next.notes().next().unwrap()), 3);
}

#[test]
fn an_impossible_separator_fails_instead_of_emitting_empty_pages() {
    let mut cfg = style(191);
    cfg["footnotes"] = json!({"placement":"column","spaceAbove":{"value":300,"unit":"pt"}});
    let result = engine().compose(&book(&noted(10, 8, false), cfg));
    assert!(matches!(result, Err(postext_engine::Error::Layout(message)) if message.contains("note separator")));
}

fn balance() -> Value {
    let mut cfg = style(191);
    cfg["page"]["width"]["value"] = 540.into();
    cfg["layout"]["layoutType"] = "double".into();
    cfg["headings"]["balancing"]["enabled"] = true.into();
    cfg
}

#[test]
fn the_last_group_can_move_whole_or_break_with_its_preceding_paragraph() {
    let src = "Foreword.\n\n:::columns{count=2}\nShore.\n\nRoad.\n:::";
    let at = src.find("Shore").unwrap();
    let mut session = engine().session(book(src, balance())).unwrap();
    let before = session.compose().unwrap();
    let after = session.edit(Edit::new(&before, 0, at..at, "New context.\n\n")).unwrap().snapshot;
    let clean = engine().compose(&book(&src.replace("Shore.", "New context.\n\nShore."), balance())).unwrap();
    for (view, height, count) in [(&before, 13., 1), (&after, 26., 2), (&clean, 26., 2)] {
        let page = view.page(0).unwrap();
        assert_eq!(view.page_count(), 1);
        assert!(page.columns.iter().all(|c| c.flow_bounds.height == height));
        let pieces = page.fragments.iter().filter(|f| f.column_group().is_some()).collect::<Vec<_>>();
        assert_eq!(pieces.len(), count);
        assert_eq!(pieces.last().unwrap().bounds, Rect::new(276., 20., 244., 13.));
        if count == 2 {
            assert_eq!(pieces[0].bounds, Rect::new(20., 33., 244., 13.));
        }
    }
    assert_eq!(after.page(0).unwrap().fragments, clean.page(0).unwrap().fragments);
}

#[test]
fn a_balanced_group_can_take_regular_paragraphs_into_its_last_column() {
    let src = format!("{}\n\n:::columns{{count=2}}\nShore.\n\nRoad.\n:::", rows(7));
    let view = engine().compose(&book(&src, balance())).unwrap();
    let page = view.page(0).unwrap();
    assert_eq!(page.columns[0].used, 52.);
    assert_eq!(page.columns[1].used, 52.);
    let frame = page.fragments.iter().find(|f| f.column_group().is_some()).unwrap();
    assert_eq!(frame.bounds, Rect::new(276., 59., 244., 13.));
    assert_eq!(page.fragments[4].bounds.y, 20.);
    assert_eq!(page.fragments[4].column, 1);
}

#[test]
fn the_closing_cut_precedes_the_reservation_of_a_long_pending_note() {
    let src = format!(
        "Foreword.\n\n:::columns{{count=2}}\nShore[^n].\n\nRoad[^m].\n:::\n\n[^n]: {}\n\n[^m]: Next.",
        "Shore. ".repeat(300).trim()
    );
    let view = engine().compose(&book(&src, balance())).unwrap();
    assert!(view.statistics().converged);
    assert_eq!(view.page_count(), 3);
    let first = view.page(0).unwrap();
    assert!(first.note_areas.is_empty());
    assert_eq!(first.columns[1].used, 13.);
    let parts: Vec<_> = view.pages().flat_map(|p| p.notes().map(|n| (p.index, n.column, n.lines.len()))).collect();
    assert_eq!(parts, [(1, 0, 14), (1, 1, 14), (2, 0, 6), (2, 0, 1)]);
}

#[path = "columns/closing.rs"]
mod closing;
