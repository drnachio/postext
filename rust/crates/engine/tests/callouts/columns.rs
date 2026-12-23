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
