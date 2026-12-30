use postext_engine::{
    Affinity, Chapter, Document, Edit, Engine, Error, Motion, Point, Position, Selection, Snapshot, Target, WordStop,
    WritingMode,
};
use serde_json::{Value, json};
use unicode_segmentation::UnicodeSegmentation;
const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const ARABIC: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const JAPANESE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", LATIN).unwrap();
    e.register_font("Amiri", ARABIC).unwrap();
    e.register_font("Noto", JAPANESE).unwrap();
    e
}
fn view(s: &str, lang: &str, style: Value) -> Snapshot {
    let doc = Document::book("Test", lang, vec![Chapter::new("x.md", "Chapter", s)], style).unwrap();
    engine().compose(&doc).unwrap()
}
fn pos(n: usize) -> Position {
    Position::new(0, n)
}
#[test]
fn round_trips_visible_graphemes_and_ligature_carets() {
    let source = "office A\u{301} xé.";
    let doc = view(source, "en", json!({}));
    let start = doc.caret(pos(0), Affinity::Downstream).unwrap();
    let carets = doc.carets(start.line).unwrap();
    let mut expected = source.grapheme_indices(true).map(|(i, _)| i).collect::<Vec<_>>();
    expected.push(source.len());
    assert_eq!(carets.iter().map(|c| c.offset.utf8).collect::<Vec<_>>(), expected);
    assert!(doc.line(start.line).unwrap().line.glyphs.iter().any(|g| g.cluster_end > g.cluster + 1));
    for caret in carets {
        let hit = doc.caret_at(0, caret.center()).unwrap();
        assert_eq!(hit.position(), caret.position());
        assert_eq!(caret.bounds(2.0).width, 2.0);
        let back = doc.caret(caret.position(), caret.affinity).unwrap();
        assert!(caret.center().distance_squared(back.center()) < 1e-8);
    }
    let accent = source.find('A').unwrap();
    let caret = doc.caret(pos(accent), Affinity::Downstream).unwrap();
    let next = doc.move_caret(caret, Motion::Next).unwrap();
    assert_eq!(next.caret.offset.utf8, accent + "A\u{301}".len());
    assert!(doc.caret(pos(accent + 2), Affinity::Downstream).is_none());
    assert!(doc.caret_at(0, Point::new(f64::NAN, 0.0)).is_none());
    assert!(doc.hit_test(0, Point::ZERO).is_none());
    assert!(doc.caret_at(100, Point::ZERO).is_none());
}

#[test]
fn logical_and_physical_order_differ_in_arabic() {
    let source = "السلام AV السلام";
    let view = view(source, "ar", json!({"bodyText":{"fontFamily":"Amiri"}}));
    let first = view.caret(pos(0), Affinity::Downstream).unwrap();
    assert!(first.rtl);
    let next = view.move_caret(first, Motion::Left).unwrap().caret;
    assert_eq!(next.offset.utf8, "ا".len());
    assert!(next.start.x < first.start.x);
    assert_eq!(view.move_caret(first, Motion::Next).unwrap().caret.position(), next.position());
    let index = source.find("AV").unwrap();
    let left = view.caret(pos(index), Affinity::Downstream).unwrap();
    let right = view.caret(pos(index), Affinity::Upstream).unwrap();
    assert!(!left.rtl && right.rtl);
    assert!(left.start.x < right.start.x);
    let after_a = view.move_caret(left, Motion::Right).unwrap().caret;
    assert_eq!(after_a.offset.utf8, index + 1);
    let hits = view.highlights(&[Selection::new(pos(0), pos(index + 1))]).unwrap();
    assert!(hits.iter().any(|h| h.rtl));
    assert!(hits.iter().any(|h| !h.rtl));
}

#[test]
fn vertical_inline_movement_and_highlights_use_the_y_axis() {
    let s = "紅樓夢好讀。";
    let doc = view(s, "zh-TW", json!({"bodyText":{"fontFamily":"Noto"},"layout":{"writingMode":"vertical-rl"}}));
    let first = doc.caret(pos(0), Affinity::Downstream).unwrap();
    assert_eq!(first.writing, WritingMode::VerticalRl);
    let after = doc.move_caret(first, Motion::Down).unwrap().caret;
    assert_eq!(after.offset.utf8, "紅".len());
    assert!(after.start.y > first.start.y);
    assert_eq!(after.start.y, after.end.y);
    assert_eq!(doc.caret_at(0, after.center()).unwrap().position(), after.position());
    let hit = doc.highlights(&[Selection::new(after.position(), pos(0))]).unwrap();
    assert_eq!(hit.len(), 1);
    assert!((hit[0].bounds.height - (after.start.y - first.start.y)).abs() < 1e-6);
    assert_eq!(hit[0].source.bytes(), 0.."紅".len());
}

#[test]
fn navigation_preserves_the_goal_across_pages_and_short_lines() {
    let s = "The title of this publication.\n\nX\n\n:::pagebreak\n\nThe title of this publication.";
    let doc = view(s, "en", json!({"layout":{"layoutType":"single"}}));
    let first = doc.caret(pos(9), Affinity::Downstream).unwrap();
    let short = doc.move_caret(first, Motion::Down).unwrap();
    assert!(short.goal.is_some());
    let second = doc.move_caret(short, Motion::Down).unwrap();
    assert_eq!(second.caret.line.location.page, 1);
    assert_eq!(second.caret.offset.utf8, s.rfind("The title").unwrap() + 9);
    assert_eq!(doc.move_caret(second, Motion::TextStart).unwrap().caret.offset.utf8, 0);
    assert_eq!(doc.move_caret(first, Motion::TextEnd).unwrap().caret.offset.utf8, s.len());
    let start = doc.move_caret(first, Motion::LineStart).unwrap();
    assert_eq!(doc.move_caret(start, Motion::NextWord(WordStop::End)).unwrap().caret.offset.utf8, 3);
    assert_eq!(doc.move_caret(start, Motion::NextWord(WordStop::Start)).unwrap().caret.offset.utf8, 4);
    let hit = doc.hit_test(0, first.center()).unwrap();
    assert!(matches!(hit.target, Target::Text(_)));
    let mut session = engine().session(doc.document().clone()).unwrap();
    session.compose().unwrap();
    let next = session.edit(Edit::new(&doc, 0, 0..3, "Any")).unwrap();
    assert_eq!(next.snapshot.move_caret(first, Motion::Next).unwrap_err(), Error::StaleRevision);
}

#[test]
fn disjoint_selections_span_chapters_columns_and_page_windows() {
    let doc = Document::book(
        "Book",
        "en",
        vec![
            Chapter::new("a.md", "A", "First.\n\n:::columnbreak\n\nSecond."),
            Chapter::new("b.md", "B", ":::pagebreak\n\nLast part."),
        ],
        json!({}),
    )
    .unwrap();
    let view = engine().compose(&doc).unwrap();
    let end = Position::new(1, doc.chapter(1).unwrap().source.len().utf8);
    let selection = [Selection::new(end, pos(2)), Selection::new(pos(0), pos(1))];
    let full = view.highlights(&selection).unwrap();
    assert_eq!(full.len(), 4);
    assert_eq!(full[3].selection, 1);
    assert_eq!(view.fragment(full[1].location).unwrap().column, 1);
    assert_eq!(full[2].location.page, 1);
    assert_eq!(view.visible_highlights(&selection, 1..2).unwrap(), full[2..3]);
    assert!(view.highlights(&[Selection::new(end, end)]).unwrap().is_empty());
    assert_eq!(
        view.selected_source(selection[0], "|").unwrap(),
        "rst.\n\n:::columnbreak\n\nSecond.|:::pagebreak\n\nLast part."
    );
    assert_eq!(view.highlights(&[Selection::new(pos(999), end)]).unwrap_err(), Error::InvalidPosition);
}

#[test]
fn objects_and_cells_are_addressable_separately_from_captions() {
    let e = Engine::new();
    let doc = e.compose(&e.open(BOOK).unwrap()).unwrap();
    for page in doc.pages() {
        for table in page.tables() {
            for c in table.cells.iter() {
                let hit = doc.hit_test(page.index, c.bounds.center()).unwrap();
                assert_eq!(hit.target, Target::Cell(c.row, c.column));
                assert_eq!(hit.bounds, c.bounds);
            }
        }
        for image in page.images() {
            assert_eq!(doc.hit_test(page.index, image.bounds.center()).unwrap().target, Target::Image);
        }
    }
}

#[test]
fn invisible_opportunities_are_logical_stops_without_an_extra_painted_cell() {
    let source = "manu\u{ad}script";
    let view = view(source, "en", json!({}));
    let at = source.find('\u{ad}').unwrap();
    let after = at + '\u{ad}'.len_utf8();
    let a = view.caret(pos(at), Affinity::Downstream).unwrap();
    let b = view.caret(pos(after), Affinity::Upstream).unwrap();
    assert_eq!(a.center(), b.center());
    assert_eq!(view.move_caret(a, Motion::Next).unwrap().caret.position(), b.position());
    assert_eq!(view.move_caret(b, Motion::Previous).unwrap().caret.position(), a.position());
    assert!(view.highlights(&[Selection::new(pos(at), pos(after))]).unwrap().is_empty());
    assert_eq!(view.highlights(&[Selection::new(pos(0), pos(source.len()))]).unwrap().len(), 1);
    assert_eq!(view.caret_at(0, b.center()).unwrap().position(), pos(at));
    assert!(view.caret_at(0, Point::ZERO).is_none());
    assert!(view.nearest_caret(0, Point::ZERO).is_some());
}

#[test]
fn an_overwide_justified_last_line_shrinks_spaces_but_preserves_the_natural_measure() {
    let source = "1 The text of a short paragraph, measured from the supplied font. A paragraph must find the right breaks and fit its column.";
    let doc = view(source, "en", json!({}));
    let page = doc.page(0).unwrap();
    let (fragment, last) = page.lines().last().unwrap();
    let column = &page.columns[fragment.column];
    assert!(last.line.last);
    assert!(last.line.natural > last.line.advance);
    let measure = column.bounds.width;
    assert!((last.line.advance - measure).abs() < 0.0001);
    let end = doc.caret(pos(source.len()), Affinity::Upstream).unwrap();
    assert!((end.start.x - column.bounds.right()).abs() < 0.0001, "{end:?} vs {column:?}");
}

#[test]
fn glued_punctuation_and_adjacent_urls_keep_their_own_click_area_and_text() {
    let v = view("[a](https://a.com)[b](https://b.com). Word [c](https://c.com), yes.", "en", json!({}));
    let (f, l) = v.page(0).unwrap().lines().next().unwrap();
    let t = v.resolved_text(f.block).unwrap();
    let mut areas = Vec::new();
    for run in l.line.runs.iter().filter(|r| !r.space) {
        if let Some(i) = run.hyperlink_span() {
            let postext_engine::Inline::Link(h) = &t.spans[i as usize].role else { panic!("not a link") };
            areas.push((l.text()[run.text.clone()].to_owned(), h.as_ref()));
        }
    }
    assert_eq!(areas, [("a".into(), "https://a.com"), ("b.".into(), "https://b.com"), ("c,".into(), "https://c.com")]);
    let idx = l.text().find('.').unwrap();
    let stop = l.line.glyphs.iter().find(|g| g.cluster as usize == idx).unwrap();
    assert_eq!(stop.source_end, stop.source_start + 1);
}

#[test]
fn cjk_and_rtl_share_glyph_clusters_but_have_independent_caret_directions() {
    let arabic = "السَّلَام";
    let source = format!("ABC {arabic} 本。 end");
    let start = source.find(arabic).unwrap();
    let end = start + arabic.len();
    let selection = Selection::new(pos(start), pos(end));
    for (mode, inline) in [("horizontal-tb", Motion::Left), ("vertical-rl", Motion::Up), ("vertical-lr", Motion::Up)] {
        let doc = view(
            &source,
            "en",
            json!({"layout":{"layoutType":"single","writingMode":mode},"bodyText":{"textAlign":"left","hyphenation":{"enabled":false}}}),
        );
        let vertical = mode != "horizontal-tb";
        let first = doc.caret(pos(start), Affinity::Downstream).unwrap();
        assert_eq!(first.writing.vertical(), vertical);
        let line = &doc.line(first.line).unwrap().line;
        let run = line.runs.iter().find(|r| &line.text[r.text.clone()] == arabic).unwrap();
        assert!(run.rtl() && first.rtl);
        assert_eq!(run.rotation, u8::from(vertical));
        let glyphs = line.run_glyphs(run).unwrap();
        assert!(glyphs.windows(2).all(|pair| pair[0].cluster >= pair[1].cluster));
        assert_eq!(glyphs.iter().filter(|g| g.source() == (6..9)).count(), 3);
        assert_eq!(line.missing_glyphs(), 0);
        let mut current = first;
        let axis = |p: Point| if vertical { p.y } else { p.x };
        for (byte, _) in arabic.grapheme_indices(true).skip(1) {
            let next = doc.move_caret(current, inline).unwrap().caret;
            assert_eq!(next.position(), pos(start + byte), "{mode} {byte}");
            assert!(next.rtl && axis(next.center()) < axis(current.center()));
            assert_eq!(doc.move_caret(current, Motion::Next).unwrap().caret.position(), next.position());
            assert_eq!(doc.caret_at(0, next.center()).unwrap().position(), next.position());
            current = next;
        }
        let last = doc.caret(pos(end), Affinity::Upstream).unwrap();
        let delta = axis(first.center()) - axis(last.center());
        assert!((delta - run.advance).abs() < 1e-6);
        assert_eq!(doc.selected_source(selection, "").unwrap(), arabic);
        let areas = doc.highlights(&[selection]).unwrap();
        assert_eq!(areas.len(), 1);
        assert!(areas[0].rtl);
        let highlight = areas[0].bounds;
        let extent = if vertical { highlight.height } else { highlight.width };
        assert!((extent - delta).abs() < 1e-6);
        assert_eq!(areas[0].source.bytes(), start..end);
    }
}

#[test]
fn changing_the_following_script_preserves_arabic_shaping_across_revisions() {
    let source = "ABC السلام one end";
    let engine = engine();
    let mut session = engine.session(Document::markdown(source)).unwrap();
    let mut snapshot = session.compose().unwrap();
    let read = |view: &Snapshot| {
        let first = view.page(0).unwrap().lines().next().unwrap().1;
        let run = first.line.runs.iter().find(|r| &first.text()[r.text.clone()] == "السلام").unwrap();
        assert!(run.rtl());
        first.line.run_glyphs(run).unwrap().iter().map(|g| (g.id, g.cluster, g.source())).collect::<Vec<_>>()
    };
    let expected = read(&snapshot);
    let at = source.find("one").unwrap();
    let mut length = 3;
    for word in ["本。", "あいう。", "one"] {
        let next = session.edit(Edit::new(&snapshot, 0, at..at + length, word)).unwrap();
        assert!(!next.damage.is_empty());
        assert_eq!(read(&next.snapshot), expected);
        assert_eq!(read(&snapshot), expected);
        let fresh = engine.compose(session.document()).unwrap();
        assert_eq!(fresh.page(0), next.snapshot.page(0));
        snapshot = next.snapshot;
        length = word.len();
    }
}

#[test]
fn isolate_controls_survive_in_source_but_own_no_ink_or_glyph() {
    let s = "本 \u{2067}السلام 12\u{2069} あ";
    let view = view(s, "en", json!({}));
    let (_, line) = view.page(0).unwrap().lines().next().unwrap();
    assert_eq!(line.text(), s);
    assert_eq!(line.line.invisible.len(), 2);
    for (at, c) in s.char_indices().filter(|(_, c)| matches!(c, '\u{2067}' | '\u{2069}')) {
        let unit = s[..at].encode_utf16().count();
        assert!(line.line.invisible.contains(&(unit..unit + 1)));
        assert!(line.line.glyphs.iter().all(|g| !g.source().contains(&unit)));
        let selection = Selection::new(pos(at), pos(at + c.len_utf8()));
        assert_eq!(view.selected_source(selection, "").unwrap(), c.to_string());
        assert!(view.highlights(&[selection]).unwrap().is_empty());
    }
}

#[test]
fn mixed_vertical_selection_keeps_source_boundaries_through_upright_and_sideways_ink() {
    let text = "From café 先生 to the office 12";
    let at = text.find("先生").unwrap();
    let end = at + "先生".len();
    for mode in ["vertical-rl", "vertical-lr"] {
        let doc = view(
            text,
            "en",
            json!({
                "layout":{"layoutType":"single","writingMode":mode},
                "bodyText":{"fontFamily":"EB Garamond","textAlign":"left","hyphenation":{"enabled":false}}
            }),
        );
        let a = doc.caret(pos(at), Affinity::Downstream).unwrap();
        let b = doc.caret(pos(end), Affinity::Upstream).unwrap();
        assert_eq!(a.line, b.line);
        let line = &doc.line(a.line).unwrap().line;
        assert_eq!(line.missing_glyphs(), 0);
        let em = line.runs[0].size;
        assert!((b.center().y - a.center().y - 2. * em).abs() < 1e-6);
        let selection = Selection::new(pos(at), pos(end));
        assert_eq!(doc.selected_source(selection, "").unwrap(), "先生");
        let rects = doc.highlights(&[selection]).unwrap();
        assert!((rects.iter().map(|r| r.bounds.height).sum::<f64>() - 2. * em).abs() < 1e-6);
        for (byte, _) in text.grapheme_indices(true) {
            let caret = doc.caret(pos(byte), Affinity::Downstream).unwrap();
            assert_eq!(caret.offset.utf16, text[..byte].encode_utf16().count());
            let found = doc.caret_at(caret.line.location.page, caret.center()).unwrap();
            assert_eq!(found.position(), pos(byte), "{mode} {byte}");
        }
    }
}

#[test]
fn hit_after_trimmed_prose_returns_the_block_insertion_point() {
    for base in ["écho red", "echo **red**", "echo [red](https://example.org)", "# echo red", "> echo red"] {
        for tail in [" ", "　", " \t　\t"] {
            let first = format!("{base}{tail}");
            let source = format!("{first}\n\nNext paragraph.");
            let doc = view(&source, "en", json!({}));
            let end = pos(first.len());
            let printed = pos(first.find("red").unwrap() + 3);
            let c = doc.caret(printed, Affinity::Upstream).unwrap();
            let clicked = doc.caret_at(c.line.location.page, c.center()).unwrap();
            assert_eq!(clicked.position(), end, "{first:?}");
            assert_eq!(clicked.offset.utf16, first.encode_utf16().count());
            let restored = doc.caret(end, clicked.affinity).unwrap();
            assert_eq!(restored, clicked);
            assert_eq!(restored.center(), c.center());
            let hit = doc.hit_test(c.line.location.page, c.center()).unwrap();
            assert_eq!(hit.target, Target::Text(clicked));
            let sel = Selection::new(printed, end);
            assert!(doc.highlights(&[sel]).unwrap().is_empty());
            assert_eq!(doc.selected_source(sel, "").unwrap(), &source[printed.byte..end.byte]);
            assert_eq!(doc.move_caret(clicked, Motion::Next).unwrap().caret.position(), pos(first.len() + 2));
        }
    }
}

#[test]
fn an_upstream_caret_before_a_visible_space_preserves_the_preceding_rtl_edge() {
    for tail in ['\u{2003}', '\u{a0}'] {
        let start = "echo **red**";
        let s = format!("{start}{tail}");
        let doc = view(&s, "en", json!({"direction":"rtl","bodyText":{"textAlign":"left"}}));
        let at = pos(start.len());
        let before = doc.caret(pos(start.len() - 2), Affinity::Upstream).unwrap();
        let marker = doc.caret(at, Affinity::Upstream).unwrap();
        let space = doc.caret(at, Affinity::Downstream).unwrap();
        assert_eq!(marker.position(), at);
        assert_eq!(before.center(), marker.center());
        assert_ne!(before.center(), space.center());
        assert_eq!(doc.caret_at(0, marker.center()).unwrap().position(), at);
        assert_eq!(doc.caret_at(0, space.center()).unwrap().position(), at);
        let marks = doc.highlights(&[Selection::new(at, pos(s.len()))]).unwrap();
        assert_eq!(marks.len(), 1);
        assert_eq!(marks[0].source.bytes(), at.byte..s.len());
    }
}

#[test]
fn list_body_and_painted_line_can_end_at_different_source_positions() {
    for (source, body, line, end) in [
        ("- echo red\t", "echo red\t", "echo red", 10),
        ("- echo red 　\t　", "echo red 　\t　", "echo red 　 　", 14),
        ("> echo red\t", "echo red", "echo red", 11),
    ] {
        let doc = view(source, "en", json!({}));
        let block = doc.block_at(pos(4)).unwrap();
        assert_eq!(doc.source(block).unwrap().bytes(), 0..source.len());
        assert_eq!(doc.block(block).unwrap().text.value.as_ref(), body);
        let c = doc.caret(pos(source.len()), Affinity::Upstream).unwrap();
        let loc = c.line.location;
        let f = doc.fragment(loc).unwrap();
        let l = doc.line(c.line).unwrap();
        assert_eq!(doc.exchange_line_text(f, l), line);
        assert_eq!(doc.line_source(f, l).unwrap().utf16(), 0..end);
        let hit = doc.caret_at(loc.page, c.center()).unwrap();
        assert_eq!(hit.offset.utf16, end);
        assert_eq!(doc.chapter_position_at(loc.page, c.center()), Some(hit.position()));
    }
}

#[test]
fn revising_a_hidden_suffix_keeps_old_insertion_points_and_matches_a_fresh_book() {
    let engine = engine();
    let prefix = "écho ";
    let head = "red　";
    let mut session = engine.session(Document::markdown(format!("{prefix}{head}\n\nNext paragraph."))).unwrap();
    let mut doc = session.compose().unwrap();
    let endpoint = |doc: &Snapshot, end| {
        let c = doc.caret(pos(end), Affinity::Upstream).unwrap();
        assert_eq!(c.position(), pos(end));
        assert_eq!(doc.caret_at(c.line.location.page, c.center()), Some(c));
        c
    };
    let mut end = prefix.len() + head.len();
    let original = endpoint(&doc, end);
    for phrase in ["red", "**red**", "[red](https://example.org)　", "red \t　", head] {
        let next = session.edit(Edit::new(&doc, 0, prefix.len()..end, phrase)).unwrap();
        assert_eq!(endpoint(&doc, end).center(), original.center());
        let fresh = engine.compose(session.document()).unwrap();
        end = prefix.len() + phrase.len();
        doc = next.snapshot;
        assert_eq!(doc.page(0), fresh.page(0));
        assert_eq!(endpoint(&doc, end).center(), endpoint(&fresh, end).center());
    }
    assert_eq!(endpoint(&doc, end).center(), original.center());
}

#[path = "interactive/boundaries.rs"]
mod boundaries;
#[path = "interactive/line_clicks.rs"]
mod line_clicks;

#[test]
fn the_two_sides_of_a_mirrored_han_boundary_keep_distinct_source_positions() {
    let mut engine = Engine::new();
    engine
        .register_font(
            "Han",
            include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-language.ttf")
                .as_slice(),
        )
        .unwrap();
    let config = json!({"direction":"rtl","bodyText":{
        "fontFamily":"Han","fontSize":{"unit":"px","value":25},"lineHeight":{"unit":"px","value":42},
        "firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false},
        "optimalLineBreaking":false,"textAlign":"left"
    }});
    let view = |s: &str| {
        engine
            .compose(&Document::book("Test", "ar", vec![Chapter::new("one.md", "", s)], config.clone()).unwrap())
            .unwrap()
    };
    let s = "4.0. 本 GP";
    let p = view(s);
    // The logical end and the space before the Han letter share a
    // boundary. A click inside either side must follow its owner.
    let point = p.caret(pos(s.len()), Affinity::Upstream).unwrap().center();
    let gap = p.caret(pos(5), Affinity::Upstream).unwrap().center();
    assert!((gap.x - point.x).abs() < 1e-8);
    for (dx, at) in [(-1e-5, s.len()), (0., 5), (1e-5, 5)] {
        let here = Point::new(point.x + dx, point.y);
        let hit = p.caret_at(0, here).unwrap();
        assert_eq!(hit.position(), pos(at));
        assert_eq!(p.hit_test(0, here).unwrap().target, Target::Text(hit));
    }
    let s = "本 10:30.";
    let p = view(s);
    let highlighted = p.highlights(&[Selection::new(pos("本 ".len()), pos(s.len()))]).unwrap();
    let boxes = p.flow_regions(&highlighted).map(|r| r.bounds).collect::<Vec<_>>();
    assert_eq!(boxes.len(), 2);
    assert!((boxes[0].width - 61.725).abs() < 1e-8);
    assert!((boxes[1].width - 8.175).abs() < 1e-8);
    assert!(boxes[1].x < boxes[0].x);
}

#[test]
fn editing_a_rule_preserves_each_caret_and_the_previewed_ink() {
    use postext_engine::Reflow;
    for writing in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let engine = engine();
        let style = json!({
            "locale":"en", "cjk":{"region":"japan"}, "layout":{"layoutType":"single","writingMode":writing},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":{"unit":"px","value":12},
                "lineHeight":{"unit":"px","value":16},"textAlign":"left","hyphenation":{"enabled":false}}
        });
        let source = "先生\n\n先—生\n\n先生";
        let document = Document::book("Test", "en", vec![Chapter::new("x.md", "Chapter", source)], style).unwrap();
        let mut session = engine.session(document).unwrap();
        let mut snapshot = session.compose().unwrap();
        let at = source.find('—').unwrap();
        let mut old = "—";
        for strokes in ["——", "———", "——", "—"] {
            let edit = Edit::new(&snapshot, 0, at..at + old.len(), strokes);
            let preview = session.preview(edit.clone()).unwrap().expect("local preview");
            assert!(preview.preserves_flow, "{writing} {strokes}");
            let update = session.edit(edit).unwrap();
            assert_eq!(update.reflow, Reflow::Paragraph);
            let view = &update.snapshot;
            let fragment = view.fragment(view.locations(preview.block)[0]).unwrap();
            assert!(fragment.lines.iter().map(|l| &l.line).eq(preview.paragraph.lines.iter()));
            assert!(engine.compose(session.document()).unwrap().pages().eq(view.pages()));
            assert_eq!(view.statistics().measured, 1);
            let line = &fragment.lines[0].line;
            assert_eq!(line.glyphs.len(), 2 + strokes.chars().count());
            for i in 0..=strokes.chars().count() {
                let position = pos(at + i * '—'.len_utf8());
                let caret = view.caret(position, Affinity::Downstream).unwrap();
                assert_eq!(view.caret_at(0, caret.center()).unwrap().position(), position);
                if i < strokes.chars().count() {
                    let end = pos(position.byte + '—'.len_utf8());
                    let regions = view.highlights(&[Selection::new(position, end)]).unwrap();
                    assert_eq!(regions.len(), 1);
                    assert_eq!(regions[0].source.bytes(), position.byte..end.byte);
                }
            }
            assert_eq!(
                snapshot.caret(pos(at + old.len()), Affinity::Downstream).unwrap().position(),
                pos(at + old.len())
            );
            snapshot = update.snapshot;
            old = strokes;
        }
    }
}

#[path = "interactive/editing.rs"]
mod editing;
