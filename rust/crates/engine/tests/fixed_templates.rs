//! A receiver takes on the target design and retains the original
//! manuscript, even if it is named differently or opens after a peer.
use postext_engine::{
    CancellationToken, Chapter, ComposedFrame, Document, Edit, Engine, Error, Position, Selection, Snapshot,
};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", FACE).unwrap();
    e
}
fn px(n: i32) -> Value {
    json!({"unit":"px","value":n})
}
fn place(x: i32, y: i32) -> Value {
    json!({"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(y)}})
}
fn frame(name: &str, w: i32, h: i32) -> Value {
    json!({"name":name,"width":px(w),"height":px(h),"placement":place(76,99)})
}
fn send(name: &str, rule: &str) -> Value {
    let mut f = frame(name, 620, 126);
    f["overflow"] = json!({"continueIn":rule,"mark":false});
    f
}
fn rows(prefix: &str, count: usize) -> String {
    (1..=count).map(|k| format!("{prefix} {k}")).collect::<Vec<_>>().join("  \n")
}
fn story(slot: &str, text: &str) -> String {
    format!(":::frame{{slot={slot}}}\n{text}\n:::")
}
fn doc(body: &str, templates: Value) -> (Document, String) {
    let config = json!({
        "page":{"width":px(1200),"height":px(1560)},"layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
          "firstLineIndent":px(0),"textAlign":"left","hyphenation":{"enabled":false}},
        "pageTemplates":templates
    });
    let text = format!("::::page{{template=p}}\n{body}\n::::");
    (Document::book("Atlas", "en", vec![Chapter::new("x.md", "", text.clone())], config).unwrap(), text)
}
fn at<'a>(v: &'a Snapshot, p: usize, name: &str) -> &'a ComposedFrame {
    v.page(p).unwrap().composed.as_ref().unwrap().frame(name).unwrap()
}
fn template(v: &Snapshot, p: usize) -> &str {
    &v.page(p).unwrap().composed.as_ref().unwrap().template
}

#[test]
fn the_receiving_template_owns_geometry_but_selections_follow_the_manuscript() {
    let body = rows("Café", 14);
    let (book, text) = doc(
        &story("body", &body),
        json!([
            {"id":"p","area":"trim","frames":[send("body","template:q")]},
            {"id":"q","area":"trim","page":{"width":px(1050),"height":px(1310)},
                "variants":{"verso":{"frames":[{"name":"story","placement":place(232,155)}]}},
                "frames":[frame("story",620,168)]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 5);
    let start = text.find("Café").unwrap();
    let end = start + body.len();
    let selected = v.highlights(&[Selection::new(Position::new(0, start), Position::new(0, end))]).unwrap();
    assert_eq!(selected.len(), 14);
    let mut words = vec![];
    for i in 0..v.page_count() {
        let name = if i == 0 { "body" } else { "story" };
        assert_eq!(template(&v, i), if i == 0 { "p" } else { "q" });
        let page = v.page(i).unwrap();
        let f = at(&v, i, name);
        assert_eq!(f.rect.x, if i % 2 == 1 { 232. } else { 76. });
        assert_eq!(v.frame_predecessor(i, name).map(|(p, _)| p.index), i.checked_sub(1));
        assert_eq!(v.frame_successor(i, name).map(|(p, _)| p.index), (i + 1 < v.page_count()).then_some(i + 1));
        for (frag, line) in page.lines() {
            let src = v.line_source(frag, line).unwrap();
            assert_eq!(text[src.bytes()].trim(), line.text());
            assert_eq!(v.hit_test(i, line.bounds.center()).unwrap().block, frag.block);
            assert_eq!(v.caret_at(i, line.bounds.center()).unwrap().position().chapter, 0);
            words.push(line.text());
        }
    }
    assert_eq!(words.join("  \n"), body);
    assert_eq!(at(&v, 1, "story").id.as_ref(), "cp0:body~1");
}

#[test]
fn prefer_flow_to_a_chain_tail_and_do_not_reuse_an_idle_frame_id() {
    for first in [true, false] {
        let mut f = frame("body", 620, 126);
        f["next"] = json!("mid");
        let mut flow = frame("column", 620, 168);
        flow["flow"] = json!(true);
        let mut pair = vec![frame("mid", 620, 168), flow];
        if first {
            pair.reverse();
        }
        let (book, _) = doc(
            &story("body", &rows("Word", 16)),
            json!([
                {"id":"p","frames":[f,send("mid","template:q")]},{"id":"q","frames":pair}
            ]),
        );
        let v = engine().compose(&book).unwrap();
        let (p, r) = v.frame_successor(0, "mid").unwrap();
        assert_eq!(p.index, 1);
        assert_eq!(&*r.name, "column");
        assert_ne!(r.id, at(&v, 1, "mid").id);
        assert!(v.frame_source(1, "mid").is_none());
        assert_eq!(v.frame_predecessor(1, "column").unwrap().1.name.as_ref(), "mid");
        assert!(v.frame_successor(1, "mid").is_none());
        assert_eq!(v.frame_predecessor(2, "column").unwrap().1.name.as_ref(), "column");
    }
}
#[test]
fn a_repeated_chain_has_one_address_per_frame_in_both_directions() {
    // #2753. The sender's slot also names the second frame of every new sheet.
    let mut a = frame("a", 620, 126);
    a["next"] = json!("b");
    a["flow"] = json!(true);
    let mut b = send("b", "next-page");
    b["placement"] = place(76, 254);
    let (book, text) = doc(&rows("Mill", 17), json!([{"id":"p","frames":[a,b]}]));
    let mut session = engine().session(book).unwrap();
    let original = session.compose().unwrap();
    let offset = text.find("Mill 9").unwrap();
    let edited = session.edit(Edit::new(&original, 0, offset..offset + 4, "Hill")).unwrap().snapshot;
    assert!(edited.pages().eq(engine().compose(edited.document()).unwrap().pages()));
    for v in [&original, &edited] {
        assert_eq!(v.page_count(), 3);
        let mut ids = std::collections::BTreeSet::new();
        let mut previous = None;
        for page in 0..3 {
            for name in ["a", "b"] {
                let frame = at(v, page, name);
                assert!(ids.insert(&frame.id), "duplicate {}", frame.id);
                if let Some((p, prior)) = previous {
                    let before = at(v, p, prior);
                    assert_eq!(before.continues_to.as_ref(), Some(&frame.id));
                    assert_eq!(frame.continued_from.as_ref(), Some(&before.id));
                    let (next, to) = v.frame_successor(p, prior).unwrap();
                    assert_eq!((next.index, to.name.as_ref()), (page, name));
                    let (prev, from) = v.frame_predecessor(page, name).unwrap();
                    assert_eq!((prev.index, from.name.as_ref()), (p, prior));
                }
                previous = Some((page, name));
            }
        }
        assert!(v.frame_predecessor(0, "a").is_none());
        assert!(v.frame_successor(2, "b").is_none());
    }
}

#[test]
fn separate_sheets_of_one_generation_cannot_share_a_chain_tail() {
    // Two stories take different templates on their first turn. Both
    // receiving chains have a frame named "end" on a different sheet.
    let mut column = frame("column", 620, 126);
    column["next"] = json!("end");
    let end = frame("end", 620, 126);
    let body = format!("{}\n\n{}", story("left", &rows("A", 9)), story("right", &rows("B", 9)));
    let (book, _) = doc(
        &body,
        json!([
            {"id":"p","frames":[send("left","template:q"),send("right","template:r")]},
            {"id":"q","frames":[column,end]},
            {"id":"r","frames":[column,end]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 3);
    for p in [1, 2] {
        let (page, frame) = v.frame_successor(p, "column").unwrap();
        assert_eq!((page.index, frame.name.as_ref()), (p, "end"));
        let (page, frame) = v.frame_predecessor(p, "end").unwrap();
        assert_eq!((page.index, frame.name.as_ref()), (p, "column"));
    }
    assert_ne!(at(&v, 1, "end").id, at(&v, 2, "end").id);
}

#[test]
fn queue_collisions_consume_pages_and_keep_peers_ahead_of_new_transfers() {
    let body = format!("{}\n\n{}", story("left", &rows("A", 9)), story("body", &rows("B", 8)));
    let (book, _) = doc(
        &body,
        json!([
            {"id":"p","frames":[send("left","template:q"),send("body","template:q")]},
            {"id":"q","frames":[frame("body",620,168)]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 5);
    for (p, slot, expected) in [(1, "left", "A 4"), (2, "body", "B 4"), (3, "left", "A 7"), (4, "body", "B 7")] {
        let from = v.frame_predecessor(p, "body").unwrap();
        assert_eq!(from.0.index, p.saturating_sub(2));
        if p < 3 {
            assert_eq!(from.1.name.as_ref(), slot);
        }
        assert_eq!(v.page(p).unwrap().lines().next().unwrap().1.text(), expected);
        assert_eq!(v.frame_successor(from.0.index, &from.1.name).unwrap().0.index, p);
    }
    let mut bounded = engine();
    bounded.options_mut().max_pages = 4;
    assert!(matches!(bounded.compose(&book), Err(Error::Limit("pages"))));
}

#[test]
fn alternate_rules_override_inheritance_and_no_progress_leaves_visible_overset() {
    let mut second = send("body", "template:r");
    second["height"] = px(168);
    let make = |h| {
        doc(
            &story("body", &rows("Line", 18)),
            json!([
                {"id":"p","overflowTemplate":"q","frames":[send("body","next-page")]},
                {"id":"q","frames":[second]},
                {"id":"r","frames":[frame("tail",620,h)]}
            ]),
        )
        .0
    };
    let v = engine().compose(&make(252)).unwrap();
    assert_eq!((0..v.page_count()).map(|i| template(&v, i)).collect::<Vec<_>>(), ["p", "q", "r", "r"]);
    assert_eq!(v.frame_successor(1, "body").unwrap().1.name.as_ref(), "tail");
    let small = engine().compose(&make(34)).unwrap();
    assert_eq!(small.page_count(), 3);
    let tail = at(&small, 2, "tail");
    assert!(tail.overflow > 0.);
    assert!(small.frame_successor(2, "tail").is_none());
    assert!(small.diagnostics().iter().any(|d| d.code == "frame-overflow"));
    assert_eq!(small.pages().flat_map(|p| p.lines()).count(), 18);
}

#[test]
fn rebreaking_cannot_tighten_tracking_independently_on_the_later_sheet() {
    let body="Wildflowers bloom as spring approaches. They grow along the edge of the road. Bees visit the yellow flowers and stop on the blue ones. ".repeat(4);
    let (book, text) = doc(
        &story("body", body.trim_end()),
        json!([
            {"id":"p","frames":[send("body","template:q")]},{"id":"q","frames":[frame("story",1020,168)]}
        ]),
    );
    let v = engine().compose(&book).unwrap();
    assert_eq!(v.page_count(), 3);
    assert_eq!(v.page(2).unwrap().lines().last().unwrap().1.text(), "ones.");
    for (f, l) in v.pages().flat_map(|p| p.lines()) {
        assert_eq!(l.line.letter_spacing, 0.);
        assert_eq!(&text[v.line_source(f, l).unwrap().bytes()], l.text());
    }
}

#[test]
fn cancelled_transfer_preserves_the_snapshot_and_retry_agrees_with_a_fresh_job() {
    let (book, text) = doc(
        &story("body", &rows("Line", 11)),
        json!([
            {"id":"p","overflowTemplate":"q","frames":[send("body","next-page")]},
            {"id":"q","frames":[frame("body",620,168)]}
        ]),
    );
    let mut session = engine().session(book).unwrap();
    let old = session.compose().unwrap();
    let at = text.find("Line 5").unwrap();
    let edit = Edit::new(&old, 0, at..at, "New  \nTwo  \nAnother  \n");
    let token = CancellationToken::new();
    let attempt = session.edit_with(edit.clone(), &token, |event| {
        if event.page.is_some_and(|p| p.index == 1) {
            token.cancel();
        }
    });
    assert!(matches!(attempt, Err(Error::Cancelled)));
    assert_eq!(session.snapshot().unwrap().revision(), old.revision());
    let update = session.edit(edit).unwrap();
    let fresh = engine().compose(update.snapshot.document()).unwrap();
    assert!(fresh.page_count() > old.page_count());
    assert!(fresh.pages().eq(update.snapshot.pages()));
    assert_eq!(fresh.diagnostics(), update.snapshot.diagnostics());
    assert_eq!(words_in(&old), rows("Line", 11));
    assert!(words_in(&fresh).contains("New  \nTwo  \nAnother  \nLine 5"));
}
fn words_in(v: &Snapshot) -> String {
    v.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text()).collect::<Vec<_>>().join("  \n")
}

#[test]
fn scalar_boundaries_survive_reflow_across_templates_and_utf16_edits() {
    let body = concat!(
        "Wildflowers bloom as spring approaches softly. They grow along the edge of the road. ",
        "Bees visit the 🦉 Café flowers and stop on the blue ones. "
    )
    .repeat(4);
    let (book, text) = doc(
        &story("body", body.trim_end()),
        json!([
            {"id":"p","frames":[send("body","template:q")]},
            {"id":"q","frames":[frame("body",434,262)]}
        ]),
    );
    let mut session = engine().session(book).unwrap();
    let v = session.compose().unwrap();
    let first = v.page(0).unwrap().lines().map(|(_, l)| l.text()).collect::<Vec<_>>();
    assert_eq!(
        first,
        [
            "Wildflowers bloom as spring approaches softly.",
            "They grow along the edge of the road. Bees visit",
            "the 🦉 Café flowers and stop on the blue ones."
        ]
    );
    assert_eq!(v.page(1).unwrap().lines().nth(3).unwrap().1.text(), "🦉 Café flowers and stop on the blue");
    for (f, l) in v.pages().flat_map(|p| p.lines()) {
        let source = v.line_source(f, l).unwrap();
        assert_eq!(&text[source.bytes()], l.text());
        assert_eq!(source.utf16().len(), l.text().encode_utf16().count());
    }
    let mut birds = text.match_indices('🦉').map(|(i, _)| i);
    let from = Position::new(0, birds.next().unwrap());
    let to = Position::new(0, birds.next().unwrap());
    let carets = [from, to].map(|p| v.caret(p, postext_engine::Affinity::Downstream).unwrap());
    for (caret, pos) in carets.iter().zip([from, to]) {
        assert_eq!(caret.position(), pos);
        assert_eq!(caret.offset.utf16, text[..pos.byte].encode_utf16().count());
    }
    assert_eq!(carets.map(|c| c.line.location.page), [0, 1]);
    let selected = v.highlights(&[Selection::new(from, to)]).unwrap();
    assert!(selected.len() >= 4);
    let u = text[..to.byte].encode_utf16().count();
    assert!(matches!(Edit::utf16(&v, 0, u..u + 1, ""), Err(Error::InvalidPosition)));
    let updated = session.edit(Edit::utf16(&v, 0, u..u + 2, "👩‍🔬").unwrap()).unwrap().snapshot;
    let fresh = engine().compose(updated.document()).unwrap();
    assert!(updated.pages().eq(fresh.pages()));
    assert_eq!(updated.page(0).unwrap().lines().map(|(_, l)| l.text()).collect::<Vec<_>>(), first);
    assert_eq!(words_in(&updated).matches("👩‍🔬").count(), 1);
    assert_eq!(words_in(&v).matches('🦉').count(), 4);
}

#[test]
fn greedy_exchange_separators_never_move_ink_or_the_next_source_position() {
    let body = ["Blackbirds sing at dawn under the apple\u{200b} trees. Their calls wake the town."; 3].join(" ");
    let text = format!("::::page{{template=p}}\n{}\n::::", story("body", &body));
    let book = Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("x.md", "", text.clone())],
        json!({
            "page":{"width":px(1300),"height":px(2120)},"layout":{"layoutType":"single"},
            "header":{"elements":[]},"footer":{"elements":[]},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(42),
              "firstLineIndent":px(0),"textAlign":"left","optimalLineBreaking":false,"hyphenation":{"enabled":false}},
            "pageTemplates":[{"id":"p","area":"trim","frames":[frame("body",370,1800)]}]
        }),
    )
    .unwrap();
    let v = engine().compose(&book).unwrap();
    let lines = v.page(0).unwrap().lines().collect::<Vec<_>>();
    assert_eq!(lines.len(), 8);
    let (f, wrapped) = lines[3];
    assert_eq!(wrapped.text(), "sing at dawn under the apple");
    assert_eq!(v.exchange_line_text(f, wrapped), "sing at dawn under the apple ");
    assert_eq!(v.line_source(f, wrapped).unwrap().utf16(), 127..155);
    assert_eq!(v.line_source(lines[4].0, lines[4].1).unwrap().utf16(), 157..184);
    assert_eq!(v.line_source(lines[7].0, lines[7].1).unwrap().utf16().end, 265);
    for (f, l) in lines {
        let source = v.line_source(f, l).unwrap();
        assert_eq!(text[source.bytes()].replace('\u{200b}', ""), l.text());
        assert_eq!(v.exchange_line_text(f, l).trim_end(), l.text());
        assert_eq!(
            v.caret(Position::new(0, source.start.utf8), postext_engine::Affinity::Downstream).unwrap().offset,
            source.start
        );
    }
}

#[test]
fn generation_sixteen_runs_fit_and_keeps_the_unread_tail_across_revisions() {
    use postext_engine::ContinuationPolicy;
    let (book, text) = doc(&story("body", &rows("Oak", 51)), json!([{"id":"p","frames":[send("body","next-page")]}]));
    let mut e = engine();
    assert_eq!(e.continuation_policy(), ContinuationPolicy::Publication);
    let mut work = e.session(book).unwrap();
    // Changing the engine after creating the session must not change its policy.
    e.set_continuation_policy(ContinuationPolicy::UntilPageLimit);
    let original = work.compose().unwrap();
    assert_eq!(original.page_count(), 17);
    assert!(original.diagnostics().is_empty());
    let pos = text.find("Oak 51").unwrap() + "Oak 51".len();
    let extra = "  \nOak 52";
    let edit = Edit::new(&original, 0, pos..pos, extra);
    let token = CancellationToken::new();
    let attempt = work.edit_with(edit.clone(), &token, |p| {
        if p.page.is_some_and(|page| page.index == 16) {
            token.cancel();
        }
    });
    assert!(matches!(attempt, Err(Error::Cancelled)));
    assert_eq!(work.snapshot().unwrap().revision(), original.revision());
    let changed = work.edit(edit).unwrap();
    let v = &changed.snapshot;
    assert!(changed.damage.iter().any(|d| d.page == 16));
    assert_eq!(v.page_count(), 17);
    let last = at(v, 16, "body");
    assert_eq!(last.scale, 0.9);
    assert!(last.overflow > 0.5);
    assert!(last.continues_to.is_none());
    assert_eq!(v.page(16).unwrap().lines().count(), 4);
    assert_eq!(v.page(16).unwrap().lines().last().unwrap().1.text(), "Oak 52");
    let [warning] = v.diagnostics() else { panic!("{:?}", v.diagnostics()) };
    assert_eq!(warning.code, "frameContinuationLimit");
    assert_eq!(warning.page, Some(16));
    assert_eq!(warning.source, v.frame_source(16, "body"));
    let fresh = engine().compose(v.document()).unwrap();
    assert!(fresh.pages().eq(v.pages()));
    assert_eq!(fresh.diagnostics(), v.diagnostics());
    assert_eq!(e.compose(v.document()).unwrap().page_count(), 18);
    e.options_mut().max_pages = 17;
    assert!(matches!(e.compose(v.document()), Err(Error::Limit("pages"))));
    e.set_continuation_policy(ContinuationPolicy::Publication);
    assert!(e.compose(v.document()).unwrap().pages().eq(v.pages()));
    e.options_mut().max_pages = 16;
    assert!(matches!(e.compose(v.document()), Err(Error::Limit("pages"))));
    let back = work.edit(Edit::new(v, 0, pos..pos + extra.len(), "")).unwrap().snapshot;
    assert!(back.pages().eq(original.pages()));
    assert!(back.diagnostics().is_empty());
    assert_eq!(v.diagnostics().len(), 1);
}

#[test]
fn the_column_wrapper_follows_the_original_story_into_a_new_design() {
    for (opening, receiving, expected) in [(1, 3, 17), (2, 1, 13), (2, 3, 13), (3, 2, 9)] {
        let mut a = send("body", "template:q");
        a["columns"] = json!(opening);
        a["columnGap"] = px(24);
        let mut b = send("leaf", "template:q");
        b["columns"] = json!(receiving);
        let (book, _) = doc(&story("body", &rows("Oak", 78)), json!([{"id":"p","frames":[a]},{"id":"q","frames":[b]}]));
        let v = engine().compose(&book).unwrap();
        assert_eq!(v.page_count(), expected);
        assert!(v.pages().all(|p| p.columns.len() == opening));
        assert_eq!(v.pages().map(|p| p.lines().count()).sum::<usize>(), 78);
        assert_eq!(v.diagnostics().iter().any(|d| d.code == "frameContinuationLimit"), opening == 1);
    }
}

#[test]
fn a_template_can_choose_a_preset_and_override_one_axis_only() {
    let e = engine();
    for (name, width) in [("84x108/16", 205. / 25.4 * 300.), ("12x19", 12. / 2.54 * 300.), ("custom", 1200.)] {
        let (book, _) = doc(
            &story("body", "A book."),
            json!([
                {"id":"p","area":"trim","page":{"sizePreset":name,"height":px(1610)},
                  "frames":[frame("body",620,126)]}
            ]),
        );
        let v = e.compose(&book).unwrap();
        let p = v.page(0).unwrap();
        assert_eq!((p.trim.width, p.trim.height), (width, 1610.), "{name}");
        assert_eq!(v.styles().page.width, 1200.);
        assert_eq!(v.styles().page.height, 1560.);
        assert_eq!(p.content.width, width - v.styles().page.margins.left - v.styles().page.margins.right);
        assert!(p.composed.is_some());
    }
}

#[cfg(feature = "publication")]
#[test]
fn sheet_export_uses_the_physical_size_of_the_current_template() {
    use postext_engine::Format;
    let (book, _) = doc(
        &story("body", "Impression."),
        json!([
            {"id":"p","area":"trim","page":{"sizePreset":"84x108/16"},
              "frames":[frame("body",620,126)]}
        ]),
    );
    let mut config = book.config().clone();
    config["page"]["dpi"] = json!(254);
    let v = engine().compose(&book.with_config(config).unwrap()).unwrap();
    let svg = String::from_utf8(v.export(Format::Svg).unwrap().bytes).unwrap();
    assert!(svg.contains(r#"viewBox="0 0 2050 2600""#), "{}", &svg[..210]);
    #[cfg(feature = "pdf")]
    {
        let pdf = v.export(Format::Pdf).unwrap();
        let s = String::from_utf8_lossy(&pdf.bytes);
        let media = s.split_once("/MediaBox [").unwrap().1.split_once(']').unwrap().0;
        let points: Vec<f64> = media.split_ascii_whitespace().map(|n| n.parse().unwrap()).collect();
        for (pt, mm) in points.iter().zip([0., 0., 205., 260.]) {
            assert!((pt - mm / 25.4 * 72.).abs() < 0.001, "{media}");
        }
        assert_eq!(points.len(), 4);
    }
}
