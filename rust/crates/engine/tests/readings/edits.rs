//! Local updates must preserve source and placement even though the
//! pronunciation does not appear in the paragraph's plain text.
use super::{MODES, lines, setup};
use postext_engine::{BlockId, Edit, Engine, Reflow, Snapshot};

fn compare(engine: &Engine, view: &Snapshot) {
    let fresh = engine.compose(view.document()).unwrap();
    assert!(fresh.pages().eq(view.pages()));
    assert_eq!(view.diagnostics(), fresh.diagnostics());
    assert!(view.anchors().eq(fresh.anchors()));
    let (a, b) = (view.chapter(0).unwrap(), fresh.chapter(0).unwrap());
    assert_eq!(a.len(), b.len());
    for index in 0..a.len() {
        let id = BlockId { chapter: 0, index };
        assert_eq!(a.block(index), b.block(index));
        assert_eq!(view.source(id), fresh.source(id));
        assert_eq!(view.locations(id), fresh.locations(id));
    }
}

#[test]
fn an_isolated_base_or_reading_edits_the_same_paragraph() {
    for mode in MODES {
        for (text, old, new) in [
            ("{先生|せん|せい}は本を見た。", "せん", "せ"),
            ("私の{先生|せん|せい}の{本|ほん}。", "先生", "先人"),
            (":ruby[先生]{rt=\"せんせい\" pos=under group}の本。", "せんせい", "せん"),
            ("「:ruby[先生]{rt=\"せん|せい\" mode=mono}」の本。", "せい", "せ"),
            ("私の{先生|せん|せい}の:ruby[本]{rt=\"ほん\" align=start}。", "本", "人"),
            ("私の{本|ほんとう}の本。", "ほんとう", "ほん"),
        ] {
            let raw = format!("先生の本。\r\n\r\n{text}\r\n\r\n私の本。");
            let (e, b, _) = setup(mode, Some(&raw));
            let mut session = e.session(b).unwrap();
            let before = session.compose().unwrap();
            let initial = lines(&before);
            let start = raw.find(text).unwrap() + text.find(old).unwrap();
            let edit = Edit::new(&before, 0, start..start + old.len(), new);
            let preview = session.preview(edit.clone()).unwrap().unwrap_or_else(|| panic!("{mode} {text}"));
            assert!(preview.preserves_flow, "{mode} {text}");
            assert_eq!(session.document().revision(), 0);
            let update = session.edit(edit).unwrap();
            assert_eq!(update.reflow, Reflow::Paragraph, "{mode} {text}");
            let view = &update.snapshot;
            let fragment = view.fragment(view.locations(preview.block)[0]).unwrap();
            assert!(fragment.lines.iter().map(|l| &l.line).eq(preview.paragraph.lines.iter()));
            assert_eq!(view.statistics().measured, 1);
            assert_eq!(update.damage.len(), 1);
            for version in [&before, view] {
                let f = version.fragment(version.locations(preview.block)[0]).unwrap();
                for line in f.lines.iter() {
                    for i in 0..line.line.readings().len() {
                        let ink = f.transform.bounds(line.reading_bounds(i).unwrap());
                        let bounds = update.damage[0].bounds;
                        assert!(bounds.contains(ink.origin()));
                        assert!(bounds.right() >= ink.right() && bounds.bottom() >= ink.bottom());
                    }
                }
            }
            assert_eq!(lines(&before), initial);
            compare(&e, view);
        }
    }
}

#[test]
fn syntax_outside_a_reading_prevents_local_reuse_in_either_revision() {
    let plain = "私の{先生|せん|せい}の本。";
    for wider in [
        "私の[{先生|せん|せい}](https://example.test/)の本。",
        "私の[本]と{先生|せん|せい}の本。",
        "私の{先生|せん|せい}の本。 | 本",
        "私の{先生|せん|せい}の本。 [@book]",
        "私の{先生|せん|せい}の本。\n| --- |",
        "私の{先生|せん|せいの本。",
        "私の:rubY[本]{rt=\"ほん\"}と{先生|せん|せい}。",
        "私の:ruby[[本](https://example.test/)]{rt=\"ほん\"}。",
        "私の:ruby[先生]{rt=\"せんせい\" id=book}の本。",
        "私の:ruby[先生]{rt=\"せんせい\"}の本。:index[名前]",
        "私の{先生|せん|せい}の本。:ref{id=other}",
    ] {
        for (old, new) in [(plain, wider), (wider, plain)] {
            let (e, b, _) = setup("horizontal-tb", Some(old));
            let mut s = e.session(b).unwrap();
            let v = s.compose().unwrap();
            let edit = Edit::new(&v, 0, 0..old.len(), new);
            assert!(s.preview(edit.clone()).unwrap().is_none(), "{old} → {new}");
            let update = s.edit(edit).unwrap();
            assert_ne!(update.reflow, Reflow::Paragraph, "{old} → {new}");
            compare(&e, &update.snapshot);
        }
    }
}

#[test]
fn an_address_written_on_a_reading_makes_no_link() {
    let plain = "私の{先生|せん|せい}の本。";
    let next = "私の:ruby[先生]{rt=\"せんせい\" href=\"https://example.test/\"}の本。";
    for (old, new) in [(plain, next), (next, plain)] {
        let (e, b, _) = setup("horizontal-tb", Some(old));
        let mut s = e.session(b).unwrap();
        let v = s.compose().unwrap();
        let update = s.edit(Edit::new(&v, 0, 0..old.len(), new)).unwrap();
        compare(&e, &update.snapshot);
        for line in lines(&update.snapshot) {
            assert!(!format!("{line:?}").contains("example.test"), "{line:?}");
        }
    }
}

#[test]
fn a_new_line_or_missing_reading_glyph_requires_revalidation() {
    let raw = "私の{先生|せん|せい}の本。\n\n本。";
    for mode in MODES {
        for next in ["ほんとうのほんとうのほんとうのほんとうのほんとうのほんとうのほんとうのほんとう", "🦊"]
        {
            let (e, b, _) = setup(mode, Some(raw));
            let mut s = e.session(b).unwrap();
            let v = s.compose().unwrap();
            let start = raw.find("せん|せい").unwrap();
            let edit = Edit::new(&v, 0, start..start + "せん|せい".len(), next);
            let preview = s.preview(edit.clone()).unwrap().expect("isolated paragraph");
            assert!(!preview.preserves_flow, "{mode} {next}");
            let update = s.edit(edit).unwrap();
            assert_ne!(update.reflow, Reflow::Paragraph);
            compare(&e, &update.snapshot);
        }
    }
}

#[test]
fn the_jis_control_keeps_the_uncovered_base_visible() {
    // The pinned JP subset contains 明 but lacks 日. A valid reading
    // edit must not erase the diagnostic or bypass the wider pass.
    let raw = "明日{本|ほんとう}の本。";
    for mode in MODES {
        let (e, b, _) = setup(mode, Some(raw));
        let mut s = e.session(b).unwrap();
        let v = s.compose().unwrap();
        let start = raw.find("ほんとう").unwrap();
        let edit = Edit::new(&v, 0, start..start + "ほんとう".len(), "ほん");
        let p = s.preview(edit.clone()).unwrap().expect("isolated paragraph");
        assert_eq!(p.paragraph.missing_glyphs(), 1);
        assert!(!p.preserves_flow);
        let update = s.edit(edit).unwrap();
        assert_ne!(update.reflow, Reflow::Paragraph);
        compare(&e, &update.snapshot);
    }
}
