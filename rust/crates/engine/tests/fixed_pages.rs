//! Public in-process layout, without a DOM, a host callback or a rasterizer.
use postext_engine::{Chapter, Document, Edit, Engine, Page, Point, Rect, Session, Snapshot, Target};
use serde_json::{Value, json};
const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    engine
}
fn book(text: &str, designs: Value) -> Document {
    Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("x.md", "Demo", text)],
        json!({
            "pageTemplates":designs,"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}
        }),
    )
    .unwrap()
}
fn session(text: &str, frames: Value) -> Session {
    engine().session(book(text, json!([{"id":"p","frames":frames}]))).unwrap()
}
fn frame(name: &str) -> Value {
    json!({"name":name,"width":{"value":480,"unit":"px"},"height":{"value":240,"unit":"px"}})
}
fn body() -> Value {
    let mut f = frame("body");
    f["flow"] = true.into();
    f
}
fn prepared() -> Value {
    let mut other = frame("side");
    other["placement"] = json!({"anchor":{"to":"#body","edge":"right-of"},"offset":{"x":{"value":30,"unit":"px"}}});
    json!([body(), other])
}
fn words(p: &Page) -> Vec<&str> {
    p.lines().map(|(_, l)| l.line.text.as_ref()).collect()
}
fn first(view: &Snapshot) -> &Page {
    view.page(0).unwrap()
}

#[test]
fn a_named_sheet_between_flowing_pages_keeps_dual_source_coordinates() {
    let text =
        "Before.\n\n::::page{template=p title=\"Á🪶\"}\n:::frame{slot=side}\nRight.\n:::\n\nLeft.\n::::\n\nAfter.";
    let mut worker = session(text, prepared());
    let view = worker.compose().unwrap();
    assert_eq!(view.page_count(), 3);
    assert_eq!(words(first(&view)), ["Before."]);
    let p = view.page(1).unwrap();
    assert_eq!(p.number, 2);
    assert_eq!(words(p), ["Right.", "Left."]);
    assert_eq!(words(view.page(2).unwrap()), ["After."]);
    let page = p.composed.as_ref().unwrap();
    assert_eq!(page.index, 0);
    assert_eq!(&*page.template, "p");
    let l = page.frame("body").unwrap();
    let r = page.frame("side").unwrap();
    assert_eq!(l.rect, Rect::new(p.content.x, p.content.y, 480., 240.));
    assert_eq!(r.rect.x, l.rect.right() + 30.);
    assert_eq!(p.frame_of(r.fragments.start).unwrap(), r);
    assert_eq!(p.frame_at(r.rect.center()), Some(r));
    assert_eq!(&text[view.frame_source(1, "side").unwrap().bytes()], "Right.");
    assert_eq!(&text[view.frame_source(1, "body").unwrap().bytes()], "Left.");
    let title = view.page_attribute(1, "title").unwrap();
    assert_eq!(&text[title.bytes()], "Á🪶");
    assert_eq!(title.utf16().len(), 3);
    assert_eq!(
        &text[view.page_source(1).unwrap().bytes()],
        text.split_once("\n\n").unwrap().1.split("\n\nAfter.").next().unwrap()
    );
    assert_eq!(page.reading().map(|f| &*f.id).collect::<Vec<_>>(), ["cp0:side", "cp0:body"]);
    assert_eq!(page.paint_order.as_ref(), [0, 1]);
    let line = &p.frame_content("side").unwrap()[0].lines[0];
    let hit = view.hit_test(1, line.bounds.center()).unwrap();
    assert_eq!(hit.block, p.frame_content("side").unwrap()[0].block);
    assert!(matches!(hit.target, Target::Text(_)));
}

#[test]
fn empty_spread_reserves_facing_pages_and_honors_the_physical_limit() {
    let text = "::::page{template=p spread}\n::::";
    let doc = book(text, json!([{"id":"p","spread":true,"frames":[body()]}]));
    let mut engine = engine();
    let view = engine.compose(&doc).unwrap();
    assert_eq!(view.page_count(), 3);
    assert!(first(&view).composed.is_none());
    for half in 0..2 {
        let p = view.page(half + 1).unwrap();
        assert_eq!(p.composed.as_ref().unwrap().half, Some(half));
        assert!(p.fragments.is_empty());
        assert_eq!(view.page_source(half + 1).unwrap().bytes(), 0..text.len());
    }
    engine.options_mut().max_pages = 2;
    assert!(matches!(engine.compose(&doc), Err(postext_engine::Error::Limit("pages"))));
}

#[test]
fn rotation_and_stacking_are_shared_by_drawing_and_hit_tests() {
    let mut top = body();
    top["rotate"] = 30.into();
    top["layer"] = 5.into();
    let text = "::::page{template=p}\n:::frame{slot=side}\nUnder.\n:::\n\nOver.\n::::";
    let view = session(text, json!([top, frame("side")])).compose().unwrap();
    let p = first(&view);
    let r = p.composed.as_ref().unwrap().frame("body").unwrap();
    let center = r.rect.center();
    assert!(r.contains(center));
    assert!(!r.contains(r.bounds().origin()));
    assert_eq!(p.frame_at(center).unwrap(), r);
    let above = p.frame_content("body").unwrap().first().unwrap();
    let point = above.transform.apply(above.lines[0].bounds.center());
    let hit = view.hit_test(0, point).unwrap();
    assert_eq!(hit.block, above.block);
    assert_eq!(view.caret_at(0, point).unwrap().position().chapter, 0);
    assert_eq!(p.painted_fragments().next_back().unwrap().1.block, above.block);
    assert!(p.frame_at(Point::new(-1., 0.)).is_none());
}

#[test]
fn same_width_edit_retains_other_sheets_and_matches_a_fresh_book() {
    let text =
        "::::page{template=p}\nNorth.\n::::\n::::page{template=p}\nEast.\n::::\n::::page{template=p}\nSouth.\n::::";
    let mut worker = session(text, json!([body()]));
    let before = worker.compose().unwrap();
    let at = text.find("East").unwrap();
    let changed = worker.edit(Edit::new(&before, 0, at..at + 4, "Westward")).unwrap();
    let fresh = engine().compose(changed.snapshot.document()).unwrap();
    assert!(fresh.pages().eq(changed.snapshot.pages()));
    assert_eq!(words(before.page(1).unwrap()), ["East."]);
    assert_eq!(words(changed.snapshot.page(1).unwrap()), ["Westward."]);
    assert_eq!(changed.damage.iter().map(|d| d.page).collect::<Vec<_>>(), [1]);
    assert_eq!(changed.snapshot.statistics().reused_pages, 2);
    assert_eq!(changed.reflow, postext_engine::Reflow::Paragraph);
    assert_eq!(changed.snapshot.statistics().parsed_blocks, 1);
    assert_eq!(changed.snapshot.frame_source(2, "body").unwrap().start.utf8, text.find("South").unwrap() + 4);
}

#[test]
fn repeated_template_declarations_use_the_first_design() {
    let doc = book(
        "::::page{template=p}\nText.\n::::",
        json!([
            {"id":"p","frames":[body()]},{"id":"p","frames":[]}
        ]),
    );
    let view = engine().compose(&doc).unwrap();
    assert_eq!(view.page_count(), 1);
    assert_eq!(words(first(&view)), ["Text."]);
    assert!(view.styles().templates().issues().iter().any(|issue| issue.kind == "templateDuplicate"));
}

const SENTENCE: &str = "How does a map show the world? The coast meets the sea.";
#[test]
fn the_last_scale_is_kept_on_overflow_and_geometry_follows_the_ink() {
    let text = format!("::::page{{template=p}}\n{}\n::::", SENTENCE.repeat(3));
    let mut f = body();
    f["height"]["value"] = 175.into();
    let mut s = session(&text, json!([f]));
    let view = s.compose().unwrap();
    let page = first(&view);
    let frame = page.composed.as_ref().unwrap().frame("body").unwrap();
    assert_eq!(frame.scale, 0.9);
    assert!((frame.overflow - 50.).abs() < 1e-6);
    assert_eq!(words(page)[0], "How does a map show the world? The");
    let frag = &page.fragments[frame.fragments.start];
    assert_eq!(frag.transform, frame.content_transform);
    assert_eq!(frame.bounds(), frame.rect);
    let line = &frag.lines[2];
    let point = frag.transform.apply(line.bounds.center());
    assert_eq!(view.hit_test(0, point).unwrap().block, frag.block);
    assert!((frag.transform.bounds(line.bounds).height - 45.).abs() < 1e-6);
    assert!(view.diagnostics().iter().any(|d| d.code == "frame-overflow"));
    f["fit"] = json!({"shrinkText":false});
    let view = session(&text, json!([f])).compose().unwrap();
    let frame = first(&view).composed.as_ref().unwrap().frame("body").unwrap();
    assert_eq!(frame.scale, 1.);
    assert!((frame.overflow - 75.).abs() < 1e-6);
}

#[test]
fn continuation_marks_reserve_room_only_when_the_story_moves_on() {
    let text = format!("::::page{{template=p}}\n{}\n::::", format!("{SENTENCE}\n\n").repeat(4));
    let mut f = body();
    f["overflow"] = json!({"continueIn":"next-page"});
    let view = session(&text, json!([f])).compose().unwrap();
    assert_eq!(view.page_count(), 3);
    for (i, n) in [2, 2, 4].into_iter().enumerate() {
        let page = view.page(i).unwrap();
        let sheet = page.composed.as_ref().unwrap();
        let frame = sheet.frame("body").unwrap();
        assert_eq!(words(page).len(), n);
        assert_eq!(sheet.continuation, i);
        assert_eq!(frame.scale, 1.);
        assert_eq!(frame.marks.len(), usize::from(i < 2));
        if i < 2 {
            assert_eq!(frame.marks[0].line.text.as_ref(), "Continued");
            assert!(frame.marks[0].bounds.bottom() <= frame.rect.bottom());
            let next = view.page(i + 1).unwrap().composed.as_ref().unwrap().frame("body").unwrap();
            assert_eq!(frame.continues_to.as_ref(), Some(&next.id));
            assert_eq!(next.continued_from.as_ref(), Some(&frame.id));
        }
    }
    f["overflow"]["mark"] = false.into();
    let view = session(&text, json!([f])).compose().unwrap();
    assert_eq!(view.page_count(), 2);
    assert_eq!(words(first(&view)).len(), 4);
    assert!(first(&view).composed.as_ref().unwrap().frame("body").unwrap().marks.is_empty());
}

#[test]
fn vertical_inline_space_has_a_source_and_exchange_axes_preserve_the_turn() {
    use postext_engine::WritingMode;
    let text = "::::page{template=p}\n横書きの原稿 ABC。\n::::";
    let mut f = body();
    f["writingMode"] = "vertical-rl".into();
    let view = session(text, json!([f])).compose().unwrap();
    let p = first(&view);
    let frame = p.composed.as_ref().unwrap().frame("body").unwrap();
    assert_eq!(frame.writing, WritingMode::VerticalRl);
    let (to_logical, turn) = frame.exchange_axes(WritingMode::Horizontal);
    let r = to_logical.bounds(frame.rect);
    assert_eq!(turn, 90.);
    assert_eq!(r.width, 240.);
    assert_eq!(r.height, 480.);
    assert_eq!(words(p), ["横書きの原", "稿 ABC。"]);
    let (fragment, last) = p.lines().last().unwrap();
    assert_eq!(&text[view.line_source(fragment, last).unwrap().bytes()], "稿 ABC。");
    assert!(last.bounds.height > last.bounds.width);
    assert!((to_logical.bounds(last.bounds).height - 50.).abs() < 1e-6);
    assert!((last.exchange_baseline(view.fonts()) - 37.66666666666666).abs() < 1e-6);
    let hit = view.hit_test(0, last.bounds.center()).unwrap();
    assert_eq!(hit.block, fragment.block);
}

#[test]
fn named_heading_tab_and_body_use_independent_metrics() {
    use postext_engine::{Color, Command};
    let text = "::::page{template=p}\n# Title {style=cover}\n\n:::frame{slot=side label=Coins}\nMoney.\n:::\n::::";
    let doc = Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("x.md", "Demo", text)],
        json!({
            "pageTemplates":[{"id":"p","frames":[
                {"name":"body","takes":"h1","width":{"value":900,"unit":"px"}},
                {"name":"side","style":"card","placement":{"anchor":{"to":"#body","edge":"below"}}}
            ]}],
            "headingStyles":[{"id":"cover","lineHeight":{"value":95,"unit":"px"},"fontSize":{"value":70,"unit":"px"}}],
            "calloutStyles":[{"id":"card","background":{"hex":"#efdc19"},"borderRadius":{"value":9,"unit":"px"},
                "padding":{"top":{"value":12,"unit":"px"}},
                "label":{"position":"top-left","height":{"value":46,"unit":"px"},"offset":{"value":46,"unit":"px"}},
                "body":{"fontSize":{"value":16,"unit":"px"},"lineHeight":{"value":25,"unit":"px"}}
            }]
        }),
    )
    .unwrap();
    let view = engine().compose(&doc).unwrap();
    let p = first(&view);
    let sheet = p.composed.as_ref().unwrap();
    assert_eq!(p.frame_content("body").unwrap()[0].lines[0].line.height, 95.);
    let side = sheet.frame("side").unwrap();
    let panel = side.panel.as_ref().unwrap();
    assert_eq!(panel.label.as_ref().unwrap().line.text.as_ref(), "Coins");
    let card = &panel.surfaces[0];
    assert_eq!(card.paint.fill, Color::from_hex("#efdc19").unwrap());
    assert!(card.paint.radius > 0.);
    assert_eq!(card.bounds.y, side.rect.y + 46.);
    let line = &p.frame_content("side").unwrap()[0].lines[0];
    assert_eq!(line.bounds.y, side.rect.y + 58.);
    assert_eq!(line.line.height, 25.);
    assert!(
        view.display_list(0).unwrap().commands.iter().any(|c| matches!(c,Command::Glyphs(run) if run.text=="Coins"))
    );
}

#[test]
fn interleaved_edits_reposition_anchors_without_reverting_an_earlier_story() {
    use postext_engine::Reflow;
    let mut text="::::page{template=p}\nFirst.\n::::\n::::page{template=p}\nEast.\n\n:::frame{slot=side}\nWest.\n:::\n::::\n::::page{template=p note=\"A🪶\"}\nLast.\n::::".to_string();
    let mut main = body();
    main["height"] = "auto".into();
    let mut other = frame("side");
    other["placement"] = json!({"anchor":{"to":"#body","edge":"below"},"offset":{"y":{"value":15,"unit":"px"}}});
    let mut worker = session(&text, json!([main, other]));
    let mut current = worker.compose().unwrap();
    let old = current.clone();
    for (from, to, kind) in [
        ("West.", "Café.", Reflow::Paragraph),
        ("East.", SENTENCE, Reflow::Region),
        ("Café.", "North.", Reflow::Paragraph),
        (SENTENCE, "A.", Reflow::Region),
        ("North.", "École.", Reflow::Paragraph),
    ] {
        let at = text.find(from).unwrap();
        let range = at..at + from.len();
        let edit = Edit::new(&current, 0, range.clone(), to);
        let preview = worker.preview(edit.clone()).unwrap().unwrap();
        assert_eq!(preview.preserves_flow, kind == Reflow::Paragraph);
        let changed = worker.edit(edit).unwrap();
        text.replace_range(range, to);
        assert_eq!(changed.reflow, kind);
        assert_eq!(changed.damage.len(), 1);
        assert_eq!(changed.damage[0].page, 1);
        current = changed.snapshot;
        let fresh = engine().compose(current.document()).unwrap();
        assert!(fresh.pages().eq(current.pages()));
        assert_eq!(current.statistics().parsed_blocks, 1);
        assert_eq!(current.statistics().measured, 1);
        assert_eq!(current.statistics().reused_pages, 2);
        for i in 0..3 {
            assert_eq!(current.page_source(i), fresh.page_source(i));
            assert_eq!(current.frame_source(i, "side"), fresh.frame_source(i, "side"));
        }
        assert_eq!(&text[current.page_attribute(2, "note").unwrap().bytes()], "A🪶");
        assert_eq!(current.page_attribute(2, "note"), fresh.page_attribute(2, "note"));
    }
    assert_eq!(words(old.page(1).unwrap()), ["East.", "West."]);
    assert_eq!(words(current.page(1).unwrap()), ["A.", "École."]);
}

#[test]
fn growth_that_triggers_fitting_falls_back_to_the_publication() {
    use postext_engine::Reflow;
    let text = "::::page{template=p}\nEast.\n::::";
    let at = text.find("East").unwrap();
    let mut f = body();
    f["height"]["value"] = 80.into();
    let mut s = session(text, json!([f]));
    let view = s.compose().unwrap();
    let update = s.edit(Edit::new(&view, 0, at..at + 5, &SENTENCE.repeat(3))).unwrap();
    assert_eq!(update.reflow, Reflow::Publication);
    let next = update.snapshot;
    assert!(next.pages().eq(engine().compose(next.document()).unwrap().pages()));
    assert!(first(&next).composed.as_ref().unwrap().frames[0].scale < 1.);
    assert!(next.diagnostics().iter().any(|d| d.code == "frame-overflow"));
}

#[test]
fn rotated_damage_covers_both_ink_extents_in_each_writing_mode() {
    use postext_engine::Reflow;
    for mode in ["vertical-lr", "vertical-rl", "horizontal-tb"] {
        let text = "::::page{template=p}\r\nOne.\r\n::::";
        let mut frame = body();
        frame["rotate"] = 32.into();
        frame["writingMode"] = mode.into();
        frame["direction"] = "rtl".into();
        let mut s = session(text, json!([frame]));
        let initial = s.compose().unwrap();
        let at = text.find("One").unwrap();
        let update = s.edit(Edit::new(&initial, 0, at..at + 3, "Deux")).unwrap();
        assert_eq!(update.reflow, Reflow::Paragraph, "{mode}");
        let next = update.snapshot;
        assert!(next.pages().eq(engine().compose(next.document()).unwrap().pages()), "{mode}");
        assert_eq!(update.damage.len(), 1);
        for snap in [&initial, &next] {
            let b = first(snap).fragments[0].paint_bounds();
            let dirty = update.damage[0].bounds;
            assert!(dirty.contains(b.origin()) && dirty.contains(Point::new(b.right(), b.bottom())));
        }
    }
}

#[test]
fn a_cancelled_sheet_replay_cannot_publish_new_offsets_or_geometry() {
    use postext_engine::{CancellationToken, Error, Reflow};
    let text = "::::page{template=p}\nOne.\n::::";
    let at = text.find("One").unwrap();
    let mut s = session(text, json!([body()]));
    let view = s.compose().unwrap();
    let cancel = CancellationToken::new();
    let edit = Edit::new(&view, 0, at..at + 4, SENTENCE);
    let result = s.edit_with(edit.clone(), &cancel, |event| {
        if event.page.is_some() {
            cancel.cancel();
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    let old = s.snapshot().unwrap();
    assert_eq!(old.revision(), view.revision());
    assert_eq!(first(old), first(&view));
    let change = s.edit(edit).unwrap();
    assert_eq!(change.reflow, Reflow::Region);
    assert!(change.snapshot.pages().eq(engine().compose(change.snapshot.document()).unwrap().pages()));
}

fn streamed_fixture(field: &str, hide: bool) -> Document {
    let source = "::::page{template=p}\n# Island\n::::\n::::page{template=p}\nStill here.\n::::\n\nOrdinary text.";
    Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("x.md", "Demo", source)],
        json!({
            "pageTemplates":[{"id":"p","frames":[body()]}],
            "header":{"enabled":true,"elements":[{"id":"title","kind":"text","content":field,"hideOnFirstPage":hide}]},
            "footer":{"elements":[]},
            "layout":{"layoutType":"single"}
        }),
    )
    .unwrap()
}
fn header(p: &Page) -> &str {
    p.decorations
        .iter()
        .find_map(|d| match d {
            postext_engine::vdt::Decoration::Text(l) => Some(l.line.text.as_ref()),
            _ => None,
        })
        .unwrap_or_default()
}

#[test]
fn template_prefix_delivers_complete_pages_once_before_the_rest_of_the_book() {
    use postext_engine::{CancellationToken, Stage};
    let mut paginating = false;
    let mut shown = vec![];
    let doc = streamed_fixture("{h1} {pageNumber}", false);
    let view = engine()
        .compose_with(&doc, &CancellationToken::new(), |event| {
            paginating |= event.stage == Stage::Paginate;
            if let Some(page) = event.page {
                assert_eq!(paginating, page.index >= 2);
                assert_eq!(event.total, paginating.then_some(3));
                assert_eq!(event.completed, shown.len() + 1);
                assert_eq!(page.index, shown.len());
                shown.push(page.clone());
            }
        })
        .unwrap();
    assert_eq!(shown.len(), 3);
    assert!(shown.iter().eq(view.pages()));
    for (i, p) in shown.iter().enumerate() {
        assert_eq!(header(p), format!("Island {}", i + 1));
        assert!(std::sync::Arc::ptr_eq(&p.fragments, &view.page(i).unwrap().fragments));
    }
}

#[test]
fn a_running_total_defers_delivery_from_the_first_dependent_page() {
    use postext_engine::CancellationToken;
    for field in ["pageCount", "totalPages", "bookTotalPages"] {
        for hide in [true, false] {
            let doc = streamed_fixture(&format!("{{pageNumber}} / {{{field}}}"), hide);
            let mut totals = vec![];
            let view = engine()
                .compose_with(&doc, &CancellationToken::new(), |event| {
                    if event.page.is_some() {
                        totals.push(event.total);
                    }
                })
                .unwrap();
            assert_eq!(totals, [(!hide).then_some(3), Some(3), Some(3)]);
            assert_eq!(header(first(&view)), if hide { "" } else { "1 / 3" });
            assert_eq!(header(view.page(1).unwrap()), "2 / 3");
            assert_eq!(header(view.page(2).unwrap()), "3 / 3");
        }
    }
}

#[test]
fn cancelling_at_the_first_sheet_stops_before_pagination_and_keeps_the_snapshot() {
    use postext_engine::{CancellationToken, Error, Stage};
    let doc = streamed_fixture("{h1}", false);
    let mut s = engine().session(doc).unwrap();
    let before = s.compose().unwrap().retain_page(0).unwrap();
    let token = CancellationToken::new();
    let mut stages = vec![];
    let result = s.compose_with(&token, |event| {
        stages.push(event.stage);
        if let Some(page) = event.page {
            assert_eq!(page.index, 0);
            assert!(event.total.is_none());
            token.cancel();
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(stages.contains(&Stage::Page));
    assert!(!stages.contains(&Stage::Paginate));
    assert!(!stages.contains(&Stage::Complete));
    assert!(std::sync::Arc::ptr_eq(&before, &s.snapshot().unwrap().retain_page(0).unwrap()));
}

#[test]
fn notes_use_the_sheet_measure_and_keep_ink_source_and_order_outside_the_frame() {
    use postext_engine::{CancellationToken, Command, Selection, vdt::Role};
    let text = "::::page{template=p}\nSee this[^a] and again[^a].\n::::\n\n[^a]: A longer definition, set across the whole page.";
    let mut f = body();
    f["width"]["value"] = 300.into();
    let mut s = session(text, json!([f]));
    let mut delivered = vec![];
    let view = s
        .compose_with(&CancellationToken::new(), |event| {
            if let Some(page) = event.page {
                delivered.push((event.total, page.clone()));
            }
        })
        .unwrap();
    let p = first(&view);
    assert_eq!(view.page_count(), 1);
    assert_eq!(delivered, [(Some(1), p.clone())]);
    assert_eq!(p.notes().count(), 1);
    let note = p.notes().next().unwrap();
    assert!(matches!(&note.role,Role::Note(id) if &**id=="a"));
    let area = &p.note_areas[0];
    assert_eq!(area.fragments, 1..2);
    assert_eq!(note.column, area.column);
    assert_eq!(p.columns[area.column].fragments.as_ref(), [1]);
    assert_eq!(p.columns[area.column].flow_bounds, p.content);
    assert_eq!(p.frame_content("body").unwrap().len(), 1);
    assert!(p.frame_of(1).is_none());
    assert_eq!(note.lines.len(), 1);
    assert!(note.lines[0].bounds.width > 300.);
    assert!((area.bounds.y - p.content.bottom()).abs() < 1e-8);
    assert!((area.bounds.bottom() - p.columns[area.column].bounds.bottom()).abs() < 1e-8);
    assert!(area.rule.is_some());
    assert_eq!(p.reading_fragments().map(|(i, _)| i).collect::<Vec<_>>(), [0, 1]);
    assert_eq!(p.painted_fragments().map(|(i, _)| i).collect::<Vec<_>>(), [0, 1]);
    let line = &note.lines[0];
    let span = view.line_source(note, line).unwrap();
    assert_eq!(&text[span.bytes()], "A longer definition, set across the whole page.");
    let mid = line.bounds.center();
    assert_eq!(view.hit_test(0, mid).unwrap().block, note.block);
    assert_eq!(view.caret_at(0, mid).unwrap().block, note.block);
    let selection = Selection::from(span);
    let highlights = view.highlights(&[selection]).unwrap();
    assert!(highlights.iter().any(|h| h.location.fragment == 1 && h.bounds.intersects(area.bounds)));
    let list = view.display_region(0, area.bounds).unwrap();
    assert!(list.commands.iter().any(|cmd| matches!(cmd,Command::Glyphs(g) if g.text.contains("longer"))));
    let at = text.find("longer").unwrap();
    let change = s.edit(Edit::new(&view, 0, at..at + 6, "different")).unwrap();
    let next = change.snapshot;
    assert!(next.pages().eq(engine().compose(next.document()).unwrap().pages()));
    assert!(first(&next).notes().next().unwrap().lines[0].text().contains("different"));
    assert!(note.lines[0].text().contains("longer"));
}

fn sheet_with_notes(text: &str, layout: &str, height: Value) -> Document {
    let px = |value| json!({"value":value,"unit":"px"});
    let config = json!({
        "page":{"width":px(500),"height":px(600),
            "margins":{"top":px(50),"bottom":px(50),"left":px(50),"right":px(50)}},
        "pageTemplates":[{"id":"p","frames":[{"name":"body","flow":true,"width":px(400),"height":height}]}],
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(16),"lineHeight":px(20),"textAlign":"left"},
        "layout":{"layoutType":layout,"gutterWidth":px(24)}
    });
    Document::book("Atlas", "en", vec![Chapter::new("x.md", "Demo", text)], config).unwrap()
}

#[test]
fn a_sheet_leaves_only_the_room_below_its_painted_frames_for_notes() {
    let px = |value| json!({"value":value,"unit":"px"});
    let e = engine();
    for (layout, rows, height, count, here) in [
        ("single", 1, px(500), 3, 3),
        ("single", 22, json!("auto"), 3, 2),
        ("single", 24, json!("auto"), 1, 0),
        ("single", 25, px(450), 1, 1),
        ("double", 25, json!("auto"), 3, 0),
        ("double", 25, px(140), 3, 2),
    ] {
        let body = "Row. \\\\\n".repeat(rows - 1);
        let calls = (1..=count).map(|i| format!("[^n{i}]")).collect::<String>();
        let defs = (1..=count).map(|i| format!("[^n{i}]: Note {i}.")).collect::<Vec<_>>().join("\n\n");
        let text = format!("::::page{{template=p}}\n{body}Read{calls}.\n::::\n\n{defs}");
        let doc = sheet_with_notes(&text, layout, height.clone());
        let mut session = e.session(doc).unwrap();
        let view = session.compose().unwrap_or_else(|e| panic!("{layout} {rows} {height} {count} {e:?}"));
        let p = first(&view);
        let frame = p.composed.as_ref().unwrap().frame("body").unwrap();
        let ink = p.fragments[frame.fragments.clone()].iter().map(|f| f.paint_bounds().bottom()).fold(0., f64::max);
        assert_eq!(frame.rect.height, height["value"].as_f64().unwrap_or(rows as f64 * 20.));
        if height == px(140) {
            assert!(view.diagnostics().iter().any(|d| d.code == "frame-overflow"));
        }
        assert_eq!(p.notes().count(), here, "{layout} {rows} {height} {count} {ink}");
        assert!(p.note_areas.iter().all(|area| area.bounds.y >= ink - 0.01));
        assert_eq!(view.page_count(), 1 + usize::from(here != count));
        let mut notes = 0;
        for page in view.pages() {
            for f in page.notes() {
                notes += 1;
                let line = &f.lines[0];
                assert!(line.text().ends_with(&format!("Note {notes}.")));
                assert_eq!(view.hit_test(page.index, line.bounds.center()).unwrap().block, f.block);
                assert_eq!(&text[view.line_source(f, line).unwrap().bytes()], format!("Note {notes}."));
            }
        }
        assert_eq!(notes, count);
        let at = text.find("Read").unwrap();
        let change = session.edit(Edit::new(&view, 0, at - body.len()..at, "Short. ")).unwrap();
        let updated = change.snapshot;
        assert_eq!(updated.page_count(), 1);
        assert_eq!(first(&updated).notes().count(), count);
        assert!(updated.pages().eq(e.compose(updated.document()).unwrap().pages()));
    }
}

#[test]
fn a_note_that_leaves_a_template_uses_the_receiving_column_measure() {
    let rows = "Row. \\\\\n".repeat(21);
    let words = "A wide river runs through the valley. ".repeat(47);
    let text = format!("::::page{{template=p}}\n{rows}Read[^a][^b].\n::::\n\n[^a]: Here.\n\n[^b]: {words}Terminus.");
    let doc = sheet_with_notes(&text, "double", json!("auto"));
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let view = session.compose().unwrap();
    let p = first(&view);
    assert_eq!(p.notes().count(), 1);
    assert!(p.notes().next().unwrap().lines[0].text().ends_with("Here."));
    let mut body = String::new();
    let mut columns = 0;
    for p in view.pages().skip(1) {
        for f in p.notes() {
            columns += 1;
            let col = p.columns[f.column].bounds;
            assert_eq!(col.width, 188.);
            for l in f.lines.iter() {
                let r = l.advance_bounds();
                assert!(r.x >= col.x - 0.01 && r.right() <= col.right() + 0.01);
                body.extend(l.text().chars().filter(|c| c.is_alphabetic()));
            }
        }
    }
    assert!(columns >= 2);
    let expected = words.chars().filter(|c| c.is_alphabetic()).collect::<String>();
    assert_eq!(body, expected + "Terminus");
    #[cfg(feature = "publication")]
    {
        use postext_engine::{CancellationToken, ExportOptions, Format};
        let options = ExportOptions { page: view.page_count() - 1, ..Default::default() };
        let svg = view.export_with(Format::Svg, &options, &CancellationToken::new(), |_| {}).unwrap();
        assert!(String::from_utf8(svg.bytes).unwrap().contains("Terminus"));
    }
    let at = text.find(&words).unwrap();
    let updated = session.edit(Edit::new(&view, 0, at..at + words.len(), "")).unwrap().snapshot;
    assert_eq!(updated.page_count(), 1);
    assert_eq!(first(&updated).notes().count(), 2);
    assert!(updated.pages().eq(e.compose(updated.document()).unwrap().pages()));
}

#[test]
fn notes_follow_the_citing_line_on_continuation_sheets() {
    let source =
        format!("::::page{{template=p}}\n{} A last line[^a].\n::::\n\n[^a]: In the last part.", SENTENCE.repeat(3));
    let mut frame = body();
    frame["height"]["value"] = 200.into();
    frame["overflow"] = json!({"continueIn":"next-page","mark":false});
    let view = session(&source, json!([frame])).compose().unwrap();
    let last = view.page_count() - 1;
    assert!(last > 0);
    for p in view.pages() {
        assert!(p.composed.is_some());
        assert_eq!(p.notes().count(), usize::from(p.index == last));
    }
    let p = view.page(last).unwrap();
    assert_eq!(p.note_areas.len(), 1);
    assert!(p.notes().next().unwrap().lines[0].text().ends_with("In the last part."));
}

#[test]
fn a_sheet_with_different_page_dimensions_anchors_a_note_to_its_own_page_foot() {
    let note = "::::page{template=p}\nSee this[^a].\n::::\n\n[^a]: The definition.";
    let doc = book(
        note,
        json!([{"id":"p","page":{"width":{"value":1800,"unit":"px"},"height":{"value":1600,"unit":"px"}},"frames":[body()]}]),
    );
    let view = engine().compose(&doc).unwrap();
    let p = first(&view);
    assert_eq!(p.bounds.height, 1600.);
    let r = p.note_areas[0].bounds;
    assert!((r.bottom() - (1600. - view.styles().page.margins.bottom)).abs() < 1e-8);
    assert!((r.width - p.content.width).abs() < 1e-8);
    assert_eq!(view.page_count(), 1);
}

#[test]
fn retained_frames_keep_their_unprinted_source_edges_after_growing() {
    let source =
        "::::page{template=p}\nIntro.\n\n:::frame{slot=side}\n:::paragraphs{style=lede}\nAside.\n:::\n:::\n::::";
    let mut main = body();
    main["height"] = "auto".into();
    let mut worker = session(source, json!([main, frame("side")]));
    let before = worker.compose().unwrap();
    let pos = source.find("Intro.").unwrap();
    let result = worker.edit(Edit::new(&before, 0, pos..pos + 6, SENTENCE)).unwrap();
    assert_eq!(result.reflow, postext_engine::Reflow::Region);
    let next = result.snapshot;
    assert_eq!(next.statistics().parsed_blocks, 1);
    let fresh = engine().compose(next.document()).unwrap();
    assert!(fresh.pages().eq(next.pages()));
    let updated = source.replace("Intro.", SENTENCE);
    let span = next.frame_source(0, "side").unwrap();
    assert_eq!(span, fresh.frame_source(0, "side").unwrap());
    assert_eq!(updated[span.bytes()].trim_end(), ":::paragraphs{style=lede}\nAside.\n:::");
}

#[test]
fn the_accepted_story_height_moves_the_next_anchor_and_its_caret() {
    use postext_engine::{Affinity, Position};
    let full = "Summer. \\\\\nAutumn. \\\\\nWinter.";
    let mut text = format!("::::page{{template=p}}\n{full}\n\n:::frame{{slot=side}}\nRiver.\n:::\n::::");
    let mut main = body();
    main.as_object_mut().unwrap().remove("height");
    main["maxHeight"] = json!({"value":137,"unit":"px"});
    let mut other = frame("side");
    other["placement"] = json!({"anchor":{"to":"#body","edge":"below"},"offset":{"y":{"value":15,"unit":"px"}}});
    let mut session = session(&text, json!([main, other]));
    let original = session.compose().unwrap();
    let check = |doc: &Snapshot, text: &str, scale: f64, height: f64| {
        let p = first(doc);
        let sheet = p.composed.as_ref().unwrap();
        let body = sheet.frame("body").unwrap();
        let side = sheet.frame("side").unwrap();
        assert_eq!(body.scale, scale);
        assert!(body.overflow.abs() < 1e-8);
        assert!((body.rect.height - height).abs() < 1e-8, "{}", body.rect.height);
        assert!((side.rect.y - body.rect.bottom() - 15.).abs() < 1e-8);
        let pos = Position::new(0, text.find("River").unwrap() + 2);
        let c = doc.caret(pos, Affinity::Downstream).unwrap();
        assert!(side.rect.contains(c.center()));
        assert_eq!(doc.caret_at(0, c.center()).unwrap().position(), pos);
        c.center()
    };
    let point = check(&original, &text, 0.9, 135.);
    let mut current = original.clone();
    for (from, to, scale, height) in [(full, "Summer.", 1., 50.), ("Summer.", full, 0.9, 135.)] {
        let start = text.find(from).unwrap();
        let range = start..start + from.len();
        let update = session.edit(Edit::new(&current, 0, range.clone(), to)).unwrap();
        text.replace_range(range, to);
        assert_eq!(update.damage.len(), 1);
        current = update.snapshot;
        let fresh = engine().compose(current.document()).unwrap();
        assert!(current.pages().eq(fresh.pages()));
        assert_eq!(current.diagnostics(), fresh.diagnostics());
        let next = check(&current, &text, scale, height);
        assert!((point.y - next.y - (135. - height)).abs() < 1e-8);
    }
    assert!(original.pages().eq(current.pages()));
}
#[test]
fn the_turn_centre_follows_the_fitted_rectangle_at_a_bottom_anchor() {
    let source = "::::page{template=p}\nSummer. \\\\\nAutumn. \\\\\nWinter.\n::::";
    let px = |value| json!({"value":value,"unit":"px"});
    let mut bottom = None;
    for (spec, min, height) in [(px(137), 0, 137.), (json!("auto"), 136, 136.), (json!("auto"), 0, 135.)] {
        let mut main = body();
        main["rotate"] = 30.into();
        main["placement"] = json!({"anchor":{"to":"container","edge":"bottom-left"}});
        main["height"] = spec;
        main["minHeight"] = px(min);
        main["maxHeight"] = px(137);
        let doc = session(source, json!([main])).compose().unwrap();
        let p = first(&doc);
        let f = p.composed.as_ref().unwrap().frame("body").unwrap();
        assert_eq!(f.scale, 0.9);
        let c = f.rect.center();
        assert!((f.rect.height - height).abs() < 1e-8, "{}", f.rect.height);
        assert!((f.rect.bottom() - *bottom.get_or_insert(f.rect.bottom())).abs() < 1e-8);
        let b = f.bounds().center();
        assert!((c.x - b.x).abs() < 1e-8 && (c.y - b.y).abs() < 1e-8);
        let fragment = &p.frame_content("body").unwrap()[0];
        let last = fragment.lines.last().unwrap();
        let point = fragment.transform.apply(last.bounds.center());
        assert_eq!(p.frame_at(point), Some(f));
        assert_eq!(doc.hit_test(0, point).unwrap().block, fragment.block);
    }
}

#[test]
fn an_image_key_reading_the_total_defers_a_template_until_all_pages_are_known() {
    use postext_engine::{CONFIG_VERSION, CancellationToken, OpenOptions, vdt::Decoration};
    let fixture = streamed_fixture("Island", false);
    for side in ["odd", "even"] {
        let mut config = fixture.config().clone();
        config["header"]["elements"] = json!([{"id":"seal","kind":"image","resourceId":"art{bookTotalPages}",
            "parity":side,"placement":{"size":{"width":16,"height":10}}}]);
        let manifest = json!({"id":"atlas","name":"Atlas","version":2,"locale":"en","configVersion":CONFIG_VERSION,
            "config":config,"chapters":[{"file":"x.md","title":"Demo"}],
            "resources":[{"id":"art3","kind":"bitmap","typeId":"figure","altText":"Three",
                 "bitmap":{"fileId":"art.png","width":120,"height":60,"resolution":150,"format":"png"}}]});
        let doc = OpenOptions::default()
            .from_parts(manifest, vec![fixture.chapter(0).unwrap().clone()], Default::default())
            .unwrap();
        let mut shown = Vec::new();
        let view = engine()
            .compose_with(&doc, &CancellationToken::new(), |event| {
                if let Some(p) = event.page {
                    let active = p.index % 2 == usize::from(side == "even");
                    if active {
                        assert_eq!(event.total, Some(3));
                    }
                    assert_eq!(
                        p.decorations.iter().any(|d| matches!(d,Decoration::Image(img) if &*img.id=="art3")),
                        active
                    );
                    shown.push(p.clone());
                }
            })
            .unwrap();
        assert_eq!(shown.len(), 3);
        assert!(shown.iter().eq(view.pages()));
    }
}
