use postext_engine::{Affinity, Chapter, Command, Document, Edit, Engine, Position, Selection, Snapshot};
use serde_json::{Value, json};
use std::sync::Arc;
const BODY: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PHRASE: &str = "echo now countryside end.";
const NEXT: &str = "\n\n:::pagebreak\n\n";

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", BODY).unwrap();
    e
}
fn cfg(width: f64) -> Value {
    let pt = |v: f64| json!({"unit":"pt","value":v});
    json!({"page":{"width":pt(width+36.),"height":pt(364.),"dpi":72,
              "margins":{"top":pt(18.),"left":pt(18.),"bottom":pt(18.),"right":pt(18.)}},
           "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
           "bodyText":{"textAlign":"justify","fontSize":pt(12.),"lineHeight":pt(16.),"firstLineIndent":pt(0.),
               "hyphenation":{"enabled":false}}})
}
fn book(s: &str, config: Value) -> Document {
    Document::book("Rivers", "en", vec![Chapter::new("one.md", "", s)], config).unwrap()
}

fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}

#[test]
fn same_break_different_placement_on_each_side_of_three() {
    for (width, ratio, loose) in [(49.07, 2.99583333333333, false), (49.09, 3.00416666666667, true)] {
        let v = engine().compose(&book(PHRASE, cfg(width))).unwrap();
        let p = v.page(0).unwrap();
        let (_, l) = p.lines().next().unwrap();
        assert_eq!(l.text(), "echo now");
        close(l.line.required_space_ratio().unwrap(), ratio);
        assert_eq!(l.line.ragged_space_ratio.is_some(), loose);
        assert_eq!(l.line.space_ratio.is_some(), !loose);
        close(l.line.advance, if loose { 44.28 } else { width });
        let mut findings = p.ragged_lines();
        if loose {
            close(findings.next().unwrap().2, ratio);
        }
        assert!(findings.next().is_none());
    }
}

#[test]
fn natural_word_position_controls_paint_caret_hit_and_selection() {
    let mut c = cfg(60.);
    c["bodyText"]["maxJustifyTracking"] = json!(30);
    let v = engine().compose(&book(PHRASE, c)).unwrap();
    let p = v.page(0).unwrap();
    let (f, l, r) = p.ragged_lines().next().unwrap();
    close(r, 6.5);
    close(l.line.natural, 44.28);
    close(l.line.advance, l.line.natural);
    assert_eq!(l.line.tracking, 0.);
    let d = v.diagnostic(0).unwrap();
    assert_eq!(d.code, "raggedLine");
    assert_eq!(d.page, Some(0));
    assert_eq!(d.source, v.line_source(f, l));
    assert_eq!(d.source.unwrap().utf16(), 0..8);
    assert!(d.message.contains("echo now"));
    let pos = Position::new(0, 5);
    let start = v.caret(pos, Affinity::Downstream).unwrap();
    close(start.center().x, 41.964);
    assert_eq!(v.caret_at(0, start.center()).unwrap().position(), pos);
    let boxes = v.highlights(&[Selection::new(pos, Position::new(0, 8))]).unwrap();
    assert_eq!(boxes.len(), 1);
    close(boxes[0].bounds.x, 41.964);
    close(boxes[0].bounds.width, 20.316);
    let mut seen = false;
    v.paint(0, None, |cmd| {
        if let Command::Glyphs(g) = cmd
            && g.text == "now"
        {
            seen = true;
            close(g.origin.x + g.run.start, 41.964);
        }
        Ok(())
    })
    .unwrap();
    assert!(seen);
}

#[test]
fn authored_tracking_survives_and_last_lines_keep_their_own_spaces() {
    let mut c = cfg(63.);
    let mut style = c["bodyText"].clone();
    style["id"] = json!("tracked");
    style["letterSpacing"] = json!({"value":0.2,"unit":"pt"});
    c["paragraphStyles"] = json!([style]);
    let raw = format!(":::paragraphs{{style=tracked}}\n{PHRASE}\n:::");
    let bare = engine().compose(&book(&raw, c.clone())).unwrap();
    c["bodyText"]["maxJustifyTracking"] = json!(30);
    c["paragraphStyles"][0]["maxJustifyTracking"] = json!(30);
    let v = engine().compose(&book(&raw, c.clone())).unwrap();
    let first = |v: &Snapshot| v.page(0).unwrap().lines().next().unwrap().1.line.clone();
    let l = first(&v);
    close(l.letter_spacing, 0.2);
    close(l.tracking, 0.);
    assert!(l.ragged_space_ratio.is_some());
    close(l.advance, first(&bare).advance);
    assert!(l.advance > 44.28);
    for text in ["echo now", "echo now  \nend."] {
        let last = engine().compose(&book(text, c.clone())).unwrap();
        assert_eq!(last.page(0).unwrap().ragged_lines().count(), 0);
    }
    c["bodyText"]["textAlign"] = json!("left");
    assert_eq!(engine().compose(&book(PHRASE, c)).unwrap().page(0).unwrap().ragged_lines().count(), 0);
}

fn check(v: &Snapshot, expected: &Snapshot, count: usize) {
    assert!(v.pages().eq(expected.pages()));
    assert_eq!(v.diagnostic_count(), count);
    for i in (0..count).rev() {
        assert_eq!(v.diagnostic(i).as_ref(), expected.diagnostics().get(i));
    }
    assert!(v.diagnostic(count).is_none());
    assert!(v.diagnostic(usize::MAX).is_none());
    assert_eq!(v.diagnostics(), expected.diagnostics());
    assert_eq!(v.diagnostic(count - 1).as_ref(), v.diagnostics().last());
}

#[test]
fn same_length_text_replacement_and_unicode_shifts_leave_old_sheets_intact() {
    let e = engine();
    let mut source = [PHRASE, "Été", PHRASE, "Tea.", PHRASE].join(NEXT);
    let mut s = e.session(book(&source, cfg(60.))).unwrap();
    let original = s.compose().unwrap();
    let last = original.retain_page(4).unwrap();
    let old = original.diagnostics().to_vec();
    let mut prev = original.clone();
    assert_eq!(old.len(), 3);
    for (from, to, count) in [("echo", "once", 3), ("Été", "June", 3), ("once", "echoing", 2), ("echoing", "echo", 3)]
    {
        let at = source.find(from).unwrap();
        let update = s.edit(Edit::new(&prev, 0, at..at + from.len(), to)).unwrap();
        source.replace_range(at..at + from.len(), to);
        let fresh = e.compose(&book(&source, cfg(60.))).unwrap();
        let v = update.snapshot;
        check(&v, &fresh, count);
        assert_eq!(v.statistics().composed_pages, 1);
        assert!(Arc::ptr_eq(&last, &v.retain_page(4).unwrap()));
        assert_eq!(original.diagnostics(), old);
        let d = v.diagnostic(count - 1).unwrap();
        assert_eq!(d.page, Some(4));
        let offset = source.rfind(PHRASE).unwrap();
        assert_eq!(d.source.unwrap().bytes(), offset..offset + 8);
        assert_eq!(d.source.unwrap().utf16().start, source[..offset].encode_utf16().count());
        prev = v;
    }
}

#[test]
fn an_unrelated_static_finding_moves_independently_of_ragged_lines() {
    let e = engine();
    let source = [PHRASE, "孤", PHRASE].join(NEXT);
    let mut s = e.session(book(&source, cfg(60.))).unwrap();
    let prev = s.compose().unwrap();
    assert_eq!(prev.diagnostic(0).unwrap().code, "missing-glyphs");
    let before = prev.diagnostics()[0].source.unwrap();
    let v = s.edit(Edit::new(&prev, 0, 0..4, "echoing")).unwrap().snapshot;
    let fresh = e.compose(&book(&source.replacen("echo", "echoing", 1), cfg(60.))).unwrap();
    check(&v, &fresh, 2);
    assert_eq!(v.diagnostics()[0].source.unwrap().start.utf8, before.start.utf8 + 3);
    assert_eq!(v.diagnostics()[1].page, Some(2));
    assert_eq!(v.statistics().composed_pages, 1);
}

#[test]
fn forced_plain_boxes_retain_the_grapheme_fit_and_actual_shaped_advances() {
    for (width, word, prefix, reserved, ink) in [
        (43.32, "countryside", "countrys", 40.392, 40.152),
        (43.33, "countryside", "countrysi", 43.332, 43.092),
        (31., "affliction", "afflicti", 29.832, 28.452),
        (22., "e\u{301}tiquette", "e\u{301}tiq", 17.652, 17.652),
    ] {
        let text = format!("echo {word} now.");
        let v = engine().compose(&book(&text, cfg(width))).unwrap();
        let (f, l) = v.page(0).unwrap().lines().nth(1).unwrap();
        assert_eq!(l.text(), prefix);
        close(l.bounds.width, reserved);
        close(l.line.natural, reserved);
        close(l.line.advance, ink);
        close(l.line.glyphs.iter().map(|g| g.advance).sum(), ink);
        let source = v.line_source(f, l).unwrap();
        assert_eq!(source.bytes(), 5..5 + prefix.len());
        assert_eq!(source.utf16(), 5..5 + prefix.encode_utf16().count());
        let end = Position::new(0, 5 + prefix.len());
        let caret = v.caret(end, Affinity::Upstream).unwrap();
        close(caret.center().x, 18. + ink);
        assert_eq!(v.caret_at(0, caret.center()).unwrap().position(), end);
        let selection = v.highlights(&[Selection::from(source)]).unwrap();
        assert_eq!(selection.len(), 1);
        close(selection[0].bounds.width, ink);
    }
}

#[test]
fn long_word_prefix_fitting_is_bounded_and_restarts_at_the_line_edge() {
    for (extra, fit) in [("", 39.552), ("s", 39.54)] {
        let word = format!("{}{extra}", "ToffeeOffice".repeat(8));
        let v = engine().compose(&book(&format!("echo {word} now."), cfg(43.33))).unwrap();
        let (_, l) = v.page(0).unwrap().lines().nth(2).unwrap();
        assert_eq!(l.text(), "ficeToffe");
        close(l.line.natural, fit);
        close(l.line.advance, 39.54);
        let all = v.pages().flat_map(|p| p.lines().map(|(_, l)| l.text())).collect::<String>();
        assert_eq!(all.replace(' ', ""), format!("echo{word}now."));
    }
}

#[test]
fn a_grid_setting_only_for_named_styles_does_not_change_word_placement() {
    let e = engine();
    let mut config = cfg(60.);
    config["paragraphStyles"] = json!([{"id":"normal","snapToGrid":false}]);
    let clean = e.compose(&book(PHRASE, config.clone())).unwrap();
    config["bodyText"]["snapToGrid"] = json!(false);
    let with_typo = e.compose(&book(PHRASE, config)).unwrap();
    assert!(clean.pages().eq(with_typo.pages()));
    let (first, rest) = with_typo.diagnostics().split_first().unwrap();
    assert_eq!(first.code, "unknownConfigKey");
    assert_eq!(first.message, r#"bodyText.snapToGrid: unknown setting "snapToGrid" — ignored"#);
    assert_eq!(with_typo.diagnostic_line(0), None);
    assert_eq!(rest, clean.diagnostics());
    assert_eq!(with_typo.diagnostic_line(1), clean.diagnostic_line(0));
}
