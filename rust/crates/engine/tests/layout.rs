use postext_engine::{
    BlockId, CancellationToken, Chapter, Document, Engine, Error, Page, Position, Snapshot, Stage,
    vdt::{LineRole, PageRole, Role},
};
use serde_json::{Value, json};
use std::sync::Arc;
const BUNDLE: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine
}
fn book(s: &str, config: Value) -> Document {
    Document::book("Test", "en", vec![Chapter::new("x.md", "Chapter", s)], config).unwrap()
}

#[test]
fn standalone_bundle_has_native_fonts_tables_images_and_named_references() {
    let engine = Engine::new();
    let document = engine.open(BUNDLE).unwrap();
    assert_eq!(document.chapter_count(), 2);
    let result = engine.compose(&document).unwrap();
    assert!(result.statistics().converged);
    assert_eq!(result.page_count(), 2);
    for (p, heading, grid_lines, occupied, caption) in [
        (0, "Chapter 1 Dusk", 15., [15., 3.], "Figure\u{a0}1.1. The lantern by the door."),
        (1, "Chapter 2 Night", 10., [9., 10.], "Table\u{a0}2.1. When the lantern was lit."),
    ] {
        let page = result.page(p).unwrap();
        assert_eq!(page.lines().next().unwrap().1.text(), heading);
        assert_eq!(page.floats().count(), 1);
        let object = page.floats().next().unwrap();
        assert_eq!(object.lines.last().unwrap().text(), caption);
        assert_eq!(object.column, 0);
        let grid = result.styles().body.text.leading;
        assert!((grid - 65.625).abs() < 0.001);
        assert_eq!(page.columns.len(), 2);
        for col in page.columns.iter() {
            assert!((col.flow_bounds.height - grid_lines * grid).abs() < 0.001);
            assert!((col.used - occupied[col.index] * grid).abs() < 0.001);
            assert!(!col.flow_bounds.intersects(object.bounds));
        }
    }
    assert_eq!(result.fonts().len(), 3);
    assert!(engine.fonts().is_empty());
    assert_eq!(result.pages().flat_map(Page::images).count(), 1);
    let table = result.pages().flat_map(Page::tables).next().unwrap();
    assert_eq!((table.rows, table.columns, table.cells.len()), (3, 2, 6));
    assert!(table.cells[..2].iter().all(|cell| cell.header));
    assert!(table.cells.iter().all(|cell| table.bounds.expand(0.01).contains(cell.bounds.center())));
    let lines: Vec<_> = result.pages().flat_map(Page::lines).map(|(_, line)| line.text()).collect();
    let text = lines.join(" ");
    assert!(text.contains("Chapter 1 Dusk"));
    assert!(text.contains("Chapter 2 Night"));
    assert!(text.contains("17:00") && text.contains("21:30"));
    assert!(!text.contains('\u{2063}'));
    assert!(result.anchor("lantern").is_some());
    assert!(result.anchor("hours").is_some());
    assert!(!result.diagnostics().iter().any(|d| d.code == "unresolved-reference"));
    let other = Document::markdown("An independent book.");
    assert!(matches!(engine.compose(&other), Err(Error::MissingFont(_))));
}

#[test]
fn native_page_breaks_and_page_labels_follow_physical_order() {
    let source = "One.\n\n:::pagebreak\n\nTwo.\n\n:::pagebreak\n\nThree.";
    let engine = engine();
    let document = book(
        source,
        json!({"layout":{"layoutType":"single"},"page":{"pageNumbering":{"format":"lower-roman","startAt":3},"binding":"right"}}),
    );
    let view = engine.compose(&document).unwrap();
    assert_eq!(view.page_count(), 3);
    assert_eq!(view.pages().map(|p| &*p.label).collect::<Vec<_>>(), ["iii", "iv", "v"]);
    assert_eq!(view.spread_count(), 2);
    assert_eq!(view.spread(0).unwrap().left.unwrap().index, 0);
    assert_eq!(view.spread(1).unwrap().right.unwrap().index, 1);
    assert!(view.spread(2).is_none());
    let pos = Position::new(0, source.find("Two").unwrap());
    let id = view.block_at(pos).unwrap();
    assert_eq!(id, BlockId { chapter: 0, index: 2 });
    assert_eq!(view.locations(id).len(), 1);
    assert_eq!(view.locations(id)[0].page, 1);
    let f = view.fragment(view.locations(id)[0]).unwrap();
    let line = &f.lines[0];
    assert_eq!(&source[view.line_source(f, line).unwrap().bytes()], "Two.");
    assert_eq!(view.window(1..usize::MAX).count(), 2);
}

#[test]
fn balanced_columns_anchors_and_blank_pages() {
    let markdown = "# Open\n\nText.\n\n# Close\n\nMore.";
    let view = engine().compose(&book(markdown, json!({"layout":{"layoutType":"single"}}))).unwrap();
    assert_eq!(view.page_count(), 3);
    assert_eq!(view.page(1).unwrap().role, PageRole::Blank);
    assert_eq!(view.locations(view.anchor("close").unwrap())[0].page, 2);
    let s = (0..6).map(|n| format!("Paragraph {n}.")).collect::<Vec<_>>().join("\n\n");
    let result = engine().compose(&Document::markdown(s)).unwrap();
    assert_eq!(result.page(0).unwrap().columns.iter().map(|c| c.fragments.len()).collect::<Vec<_>>(), [3, 3]);
}

#[test]
fn callback_can_cancel_after_a_provisional_page_without_a_partial_commit() {
    let engine = engine();
    let mut session = engine.session(Document::markdown("A.\n\n:::pagebreak\n\nB.")).unwrap();
    let old = session.compose().unwrap();
    let first = old.retain_page(0).unwrap();
    let token = CancellationToken::new();
    let sender = token.clone();
    let mut events = vec![];
    let result = session.compose_with(&token, |event| {
        events.push(event.stage);
        if let Some(page) = event.page {
            assert_eq!(page.index, 0);
            sender.cancel()
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(Arc::ptr_eq(&first, &session.snapshot().unwrap().retain_page(0).unwrap()));
    assert!(!events.contains(&Stage::Complete));
    let current = session.compose().unwrap();
    assert!(current.pages().eq(old.pages()));
    fn shareable<T: Send + Sync>() {}
    shareable::<Snapshot>();
    shareable::<Engine>();
}
#[test]
fn notes_table_and_contents_are_independently_addressable() {
    let source =
        ":::toc\n\n# Intro\n\nRead this.[^n]\n\n[^n]: A note.\n\n| Title | Value |\n| --- | ---: |\n| A | 123 |\n";
    let view = engine().compose(&Document::markdown(source)).unwrap();
    assert!(view.statistics().converged);
    assert_eq!(view.statistics().passes, 2);
    assert!(view.pages().flat_map(|p| p.fragments.iter()).any(|f| matches!(f.role, Role::Note(_))));
    assert!(view.pages().flat_map(Page::tables).any(|t| t.rows == 2 && t.columns == 2));
    assert!(
        view.pages().flat_map(Page::lines).any(|(_, l)| l.role == LineRole::Generated && l.text().contains("Intro"))
    );
}
#[test]
fn resource_policy_and_limits_are_enforced() {
    let mut e = engine();
    e.options_mut().max_pages = 1;
    let input = Document::markdown("A.\n\n:::pagebreak\n\nB.");
    assert!(matches!(e.compose(&input), Err(Error::Limit("pages"))));
    e.options_mut().strict_fonts = true;
    let b = book("Testing.", json!({"bodyText":{"fontFamily":"Unknown"}}));
    assert!(matches!(e.compose(&b), Err(Error::MissingFont(_))));
    assert!(e.open([0xff, 0xff].as_slice()).is_err());
}

#[test]
fn switching_markers_keeps_adjacent_items_on_successive_baselines() {
    let source = "- The first\n- The second\n\n1. A title\n2. A value\n\nDone.";
    let view = engine().compose(&book(source, json!({"layout":{"layoutType":"single"}}))).unwrap();
    let fragments = &view.page(0).unwrap().fragments;
    assert_eq!(fragments.len(), 5);
    for pair in fragments[..4].windows(2) {
        let step = pair[1].bounds.y - pair[0].bounds.y;
        assert!((step - view.styles().body.text.leading).abs() < 1e-6);
    }
    assert!(fragments[4].bounds.y - fragments[3].bounds.y > view.styles().body.text.leading);
}

#[test]
fn nested_markers_and_numbers_keep_their_own_track() {
    let source = "- Parent\n  - Child\n- Sibling\n\n3. Three\n4. Four";
    let view = engine().compose(&book(source, json!({"layout":{"layoutType":"single"}}))).unwrap();
    let fragments = &view.page(0).unwrap().fragments;
    assert_eq!(fragments.len(), 5);
    let marker = |i: usize| fragments[i].lines[0].bounds;
    let body = |i: usize| fragments[i].lines[1].bounds;
    assert!((marker(1).x - body(0).x).abs() < 1e-6);
    assert!((marker(2).x - marker(0).x).abs() < 1e-6);
    for f in fragments.iter() {
        assert_eq!(f.lines[0].role, postext_engine::vdt::LineRole::Marker);
        assert!(f.lines[0].bounds.right() < f.lines[1].bounds.x);
    }
    assert!(((body(3).x - marker(3).right()) - (body(4).x - marker(4).right())).abs() < 1e-6);
}

fn illustrations(source: &str, positions: &[(&str, u32)], single: bool) -> Document {
    let resources = positions
        .iter()
        .enumerate()
        .map(|(i, (pos, h))| {
            json!({
                "id":format!("x{i}"),"kind":"svg","typeId":"figure","file":"x.svg",
                "width": 100,"height":h,"placement":{"position":pos}
            })
        })
        .collect::<Vec<_>>();
    let manifest = json!({"name":"Figures","version":1,"id":"figures","configVersion":29,
        "locale":"en","markdown":"a.md","resources":resources,
        "config":{"layout":{"layoutType":if single {"single"}else{"double"}}}});
    let map = std::collections::BTreeMap::from([
        ("preset.json".to_string(), Arc::<[u8]>::from(manifest.to_string().into_bytes())),
        ("a.md".into(), source.as_bytes().into()),
        ("x.svg".into(), b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='100'/>".as_slice().into()),
    ]);
    postext_engine::OpenOptions::default().from_provider(Arc::new(map)).unwrap()
}

#[test]
fn top_bottom_inline_and_deferred_objects_do_not_collide() {
    let source = "::resource{id=\"x0\"}\n\nText.\n\n::resource{id=\"x1\"}\n\n::resource{id=\"x2\"}\n\n::resource{id=\"x3\"}\n\nEnd.";
    let engine = engine();
    let doc = illustrations(source, &[("top", 90), ("bottom", 100), ("bottom", 150), ("here", 10)], false);
    let view = engine.compose(&doc).unwrap();
    let page = view.page(0).unwrap();
    assert_eq!(page.floats().count(), 3);
    assert_eq!(page.images().count(), 4);
    let obj = |id: &str| page.fragments.iter().find(|f| f.anchor.as_deref() == Some(id)).unwrap();
    assert_eq!(obj("x0").bounds.y, page.content.y);
    assert!(obj("x1").bounds.y > page.content.center().y);
    assert_eq!(obj("x2").column, 1);
    assert!(!obj("x3").floating);
    assert!(page.columns[0].flow_bounds.y > page.content.y);
    for f in page.floats() {
        for g in page.fragments.iter() {
            assert!(std::ptr::eq(f, g) || !g.bounds.intersects(f.bounds), "{:?} and {:?}", f.bounds, g.bounds);
        }
    }
    assert!(view.pages().eq(engine.compose(&doc).unwrap().pages()));
    assert!(!view.diagnostics().iter().any(|d| d.code == "float-convergence"));
}

#[test]
fn auto_placement_is_stable_and_illustration_only_sections_keep_breaks() {
    let source = "::resource{id=\"x0\"}\n\nOne.\n\n:::pagebreak\n\n::resource{id=\"x1\"}\n\n:::pagebreak\n\nThree.";
    let doc = illustrations(source, &[("auto", 20), ("bottom", 20)], true);
    let view = engine().compose(&doc).unwrap();
    assert_eq!(view.page_count(), 3);
    let first = view.page(0).unwrap();
    assert_eq!(first.floats().next().unwrap().bounds.y, first.content.y);
    assert_eq!(&*view.page(1).unwrap().images().next().unwrap().id, "x1");
    assert_eq!(view.page(2).unwrap().lines().next().unwrap().1.text(), "Three.");
    assert!(!view.diagnostics().iter().any(|d| d.code == "float-convergence"));
}

#[test]
fn closing_pictures_follow_their_citations_and_keep_notes_at_the_foot() {
    let input = "See :ref{id=x0} and :ref{id=x1}.[^n]\n\nLast paragraph.\n\n[^n]: A note.";
    let engine = engine();
    let doc = illustrations(input, &[("auto", 20), ("bottom", 15)], true);
    let view = engine.compose(&doc).unwrap();
    let page = view.page(0).unwrap();
    let grid = view.styles().body.text.leading;
    let objects = page.floats().collect::<Vec<_>>();
    assert_eq!(objects.len(), 2);
    assert_eq!(objects[0].anchor.as_deref(), Some("x0"));
    assert_eq!(objects[1].anchor.as_deref(), Some("x1"));
    assert!((page.fragments[0].bounds.y - page.content.y).abs() < 0.01);
    assert!((objects[0].bounds.y - page.content.y - 3. * grid).abs() < 0.01);
    assert!((objects[1].bounds.y - objects[0].bounds.bottom() - grid).abs() < 0.01);
    let note = page.notes().next().unwrap();
    assert!(note.bounds.y > objects[1].bounds.bottom());
    assert!((page.content.bottom() - note.bounds.bottom()).abs() < 0.01);
    assert_eq!(view.content_notices().len(), 2);
    assert_eq!(view.content_notices()[0].source.start.utf8, 0);
}

#[test]
fn closing_float_compaction_does_not_change_intermediate_pages() {
    let doc = illustrations("A :ref{id=x0}.\n\nMore.\n\n:::pagebreak\n\nLast.", &[("auto", 20)], true);
    let view = engine().compose(&doc).unwrap();
    let p = view.page(0).unwrap();
    assert_eq!(view.page_count(), 2);
    assert!(p.floats().next().unwrap().bounds.y > p.content.center().y);
    assert!((p.fragments[0].bounds.y - p.content.y).abs() < 0.01);
    assert!(view.page(1).unwrap().floats().next().is_none());
}

#[test]
fn journal_folios_retain_pins_and_the_effective_numbering_style() {
    let engine = engine();
    for (fpage, values, expected, label) in [
        (json!(" 181 "), json!({}), 181, "181"),
        (json!(9), json!({"format":"upper-roman"}), 9, "IX"),
        (json!("181"), json!({"startAt":7}), 7, "7"),
        (json!(181), json!({"fromArticle":false}), 1, "1"),
        (json!("e6"), json!({}), 1, "1"),
        (json!("9007199254740992"), json!({}), 1, "1"),
        (json!(0), json!({}), 1, "1"),
    ] {
        let d = book("Body", json!({"page":{"pageNumbering":values}}))
            .with_chapter_metadata(0, json!({"article":{"fpage":fpage}}))
            .unwrap();
        let v = engine.compose(&d).unwrap();
        let p = v.page(0).unwrap();
        assert_eq!(p.number, expected);
        assert_eq!(&*p.label, label);
        assert_eq!(&*p.number_format, values["format"].as_str().unwrap_or("decimal"));
    }
}

#[test]
fn closing_bands_reject_orphan_titles_and_preserve_explicit_policies() {
    let engine = engine();
    let places = |s: &str, cfg: Value| {
        let view = engine.compose(&book(s, cfg)).unwrap();
        assert_eq!(view.page_count(), 1);
        view.page(0).unwrap().lines().map(|(f, _)| f.column).collect::<Vec<_>>()
    };
    let story = "# Day\n\nOne small light.\n\nA reference.";
    assert_eq!(places(story, json!({})), [0, 0, 1]);
    assert_eq!(places(story, json!({"headings":{"keepWithNext":false}})), [0, 1, 1]);
    assert_eq!(places(story, json!({"headings":{"balancing":{"trailing":false}}})), [0, 0, 0]);
    assert_eq!(places("Before.\n\n## Later\n\nOne.\n\nTwo.\n\nThree.", json!({})), [0, 1, 1, 1, 1]);
    assert_eq!(places("# Day\n\n## Later\n\nOne.\n\nTwo.", json!({})), [0, 0, 0, 1]);
    assert_eq!(places("# Day\n\nOne.  \nTwo.  \nThree.  \nFour.\n\nAfter.", json!({})), [0, 0, 0, 1, 1, 1]);
    let triple = json!({"layout":{"layoutType":"multiple","columnCount":3}});
    assert_eq!(places("# Day\n\n## Later\n\nOne.\n\nTwo.\n\nThree.", triple.clone()), [0, 0, 0, 0, 0]);
    assert_eq!(places("# Day\n\nOne.\n\nTwo.\n\nThree.\n\nFour.\n\nFive.\n\nSix.", triple), [0, 0, 1, 1, 1, 1, 2]);
}

#[test]
fn multiple_columns_are_bounded_and_report_only_explicit_overrides() {
    let engine = engine();
    for (count, columns, warns) in [
        (json!(-1), 3, true),
        (json!(3), 3, false),
        (json!(3.5), 4, true),
        (json!(8), 8, false),
        (json!(999999), 8, true),
        (json!("4"), 4, true),
        (json!("unknown"), 3, true),
    ] {
        let config = json!({
            "layout":{"layoutType":"multiple","columnCount":count},
            "headingStyles":[
                {"id":"a","layout":{"layoutType":"double","columnCount":2}},
                {"id":"b","layout":{"layoutType":"multiple","columnCount":9}},
                {"id":"c","layout":{"layoutType":"multiple"}}
            ]
        });
        let input = book("A.", config);
        let edition = engine.compose(&input).unwrap();
        assert_eq!(edition.page(0).unwrap().columns.len(), columns);
        assert_eq!(input.config()["layout"]["columnCount"], count);
        let warnings: Vec<_> = edition.diagnostics().iter().filter(|d| d.code == "columnCountClamped").collect();
        assert_eq!(warnings.len(), 1 + usize::from(warns));
        assert_eq!(
            warnings.last().unwrap().message,
            "headingStyles[1].layout.columnCount: 9 is not a column count from 3 to 8 — the page is cut into 8 columns"
        );
        if warns {
            assert!(warnings[0].message.starts_with("layout.columnCount: "));
            assert!(warnings[0].message.ends_with(&format!("into {columns} columns")));
        }
    }
}

#[test]
fn automatic_binding_positions_the_first_page_and_its_following_spread() {
    let e = engine();
    let source = "One.\n\n:::pagebreak\n\nTwo.\n\n:::pagebreak\n\nThree.";
    for (config, first_on_left) in [
        (json!({"direction":"rtl"}), true),
        (json!({"layout":{"writingMode":"vertical-rl"}}), true),
        (json!({"locale":"zh-HK","comics":{}}), true),
        (json!({"locale":"ja","comics":{},"page":{"binding":"left"}}), false),
        (json!({"locale":"ar-Latn"}), false),
    ] {
        let doc = book(source, config.clone());
        let view = e.compose(&doc).unwrap();
        assert_eq!(view.page_count(), 3);
        let first = view.spread(0).unwrap();
        let other = view.spread(1).unwrap();
        assert_eq!(first.left.is_some(), first_on_left, "{config}");
        assert_eq!(first.right.is_some(), !first_on_left);
        let pair = (other.left.unwrap().index, other.right.unwrap().index);
        assert_eq!(pair, if first_on_left { (2, 1) } else { (1, 2) });
    }
}

#[test]
fn the_widest_ordered_marker_can_occur_after_the_first_item() {
    let source = "8. Eight\n9. Nine\n10. Ten\n11. Eleven\n\nChange.\n\n1. One\n2. Two";
    for policy in ["run", "level", "item"] {
        let view = engine()
            .compose(&book(
                source,
                json!({"layout":{"layoutType":"single"},
            "orderedLists":{"numberWidth":policy,"fontWeight":400}}),
            ))
            .unwrap();
        let f = &view.page(0).unwrap().fragments;
        let x = |i: usize| f[i].lines[1].bounds.x;
        let edge = |i: usize| f[i].lines[0].bounds.right();
        assert_eq!(f[2].lines[0].text(), "10.");
        if policy == "item" {
            assert!(x(0) < x(2));
        } else {
            for i in 1..4 {
                assert!((x(0) - x(i)).abs() < 1e-8);
                assert!((edge(0) - edge(i)).abs() < 1e-8);
            }
            if policy == "level" { assert!((x(5) - x(0)).abs() < 1e-8) } else { assert!(x(5) < x(0)) }
        }
    }
}

#[test]
fn successive_exercises_align_each_run_to_its_widest_number_by_default() {
    let source = ":::exercise\nFill in.\n\n1. A [[cat]].\n2. A [[dog]].\n:::\n\n\
                  :::exercise{type=open area=lines lines=2}\nExplain.\n\n1. One.\n2. Two.\n:::";
    let view = engine()
        .compose(&book(
            source,
            json!({"layout":{"layoutType":"single"},
                "orderedLists":{"numberFormat":"upper-roman","fontWeight":400}}),
        ))
        .unwrap();
    let mut items = Vec::new();
    for block in view.page(0).unwrap().fragments.iter() {
        if let [number, body, ..] = &block.lines[..]
            && number.role == LineRole::Marker
        {
            items.push((number.text(), number.bounds.right(), body.bounds.x));
        }
    }
    assert_eq!(items.iter().map(|t| t.0).collect::<Vec<_>>(), ["I.", "II.", "I.", "II."]);
    for list in items.as_chunks::<2>().0 {
        assert!((list[0].1 - list[1].1).abs() < 1e-8);
        assert!((list[0].2 - list[1].2).abs() < 1e-8);
    }
}

#[test]
fn ordered_runs_keep_their_parent_level_and_use_level_specific_overrides() {
    let source = "1. First\n  1. Sub\n  2. Next\n4. Fourth\n\nAgain.\n\n0. Zero";
    let view=engine().compose(&book(source,json!({"layout":{"layoutType":"single"},
        "orderedLists":{"fontWeight":400,"numberFormat":"upper-roman","prefix":"(","separator":")","numberAlign":"start",
            "levels":[{"level":2,"numberFormat":"lower-alpha","prefix":"","separator":"."}]}}))).unwrap();
    let f = &view.page(0).unwrap().fragments;
    assert_eq!(f[0].lines[0].text(), "(I)");
    assert_eq!(f[1].lines[0].text(), "a.");
    assert_eq!(f[2].lines[0].text(), "b.");
    assert_eq!(f[3].lines[0].text(), "(IV)");
    assert_eq!(f[5].lines[0].text(), "(0)");
    assert_eq!(f[0].lines[0].bounds.x, f[3].lines[0].bounds.x);
    assert_eq!(f[0].lines[1].bounds.x, f[3].lines[1].bounds.x);
    assert!(f[1].lines[1].bounds.x > f[0].lines[1].bounds.x);
}
