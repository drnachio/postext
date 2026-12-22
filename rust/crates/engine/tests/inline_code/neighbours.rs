use super::*;

// Unlike an ordinary discretionary, a literal control also belongs to
// the measured word. It can be the only content between the two edges.
#[test]
fn invisible_code_words_survive_edits_with_real_source_offsets() {
    for s in ["\u{ad}", "\u{200b}", "\u{ad}\u{200b}", "é\u{ad}", "a\u{200b}b", "e\u{301}\u{ad}z"] {
        let start = "Do `".len();
        let raw = format!("Do `{s}` now.");
        let config = settings(190.);
        let engine = engine();
        let mut session = engine.session(book(&raw, config.clone())).unwrap();
        let v = session.compose().unwrap();
        let (f, l) = v.page(0).unwrap().lines().next().unwrap();
        let [c] = l.line.code_boxes() else { panic!("{s:?}") };
        assert_eq!(&l.text()[c.text.clone()], s);
        assert_eq!(l.line.exchange_code_text(0).unwrap(), s.replace('\u{ad}', ""));
        assert_eq!(l.line.exchange_code_text(1), None);
        assert_eq!(v.exchange_line_text(f, l), format!("Do {} now.", s.replace('\u{ad}', "")));
        assert_eq!(v.line_source(f, l).unwrap().bytes(), 0..raw.len());
        assert_eq!(l.line.code_segments(0).map(|p| p.text).collect::<String>(), s);
        let runs = &l.line.runs[c.runs.clone()];
        let width = runs.iter().map(|r| r.advance).sum::<f64>();
        assert!((c.frame.width - width - 4.4).abs() < 1e-8);
        if s.chars().all(|c| matches!(c, '\u{ad}' | '\u{200b}')) {
            assert_eq!(width, 0.);
        }
        let bytes = start..start + s.len();
        for p in [bytes.start, bytes.end] {
            v.caret(Position::new(0, p), Affinity::Downstream).unwrap();
        }
        let changed = session.edit(Edit::new(&v, 0, bytes, "print")).unwrap();
        let fresh = engine.compose(&book("Do `print` now.", config)).unwrap();
        assert!(changed.snapshot.pages().eq(fresh.pages()));
        assert_eq!(changed.snapshot.diagnostics(), fresh.diagnostics());
        assert_eq!(&l.text()[c.text.clone()], s);
    }
}

#[test]
fn logical_source_keeps_the_control_even_when_the_legacy_interval_stops_earlier() {
    for word in ["\u{ad}", "e\u{ad}", "e\u{ad}\u{ad}", "\u{200b}", "e\u{ad}a"] {
        let first = format!("Do `{word}`");
        let v = view(&format!("{first} now."), 38.);
        let (f, l) = v.page(0).unwrap().lines().next().unwrap();
        assert_eq!(v.line_source(f, l).unwrap().bytes(), 0..first.len(), "{word:?}");
        let end = if word.ends_with('\u{ad}') { 4 + word.trim_end_matches('\u{ad}').len() } else { first.len() };
        assert_eq!(v.exchange_line_source(f, l).unwrap().bytes(), 0..end, "{word:?}");
    }
    let v = view("a\u{ad}b\u{200b}c `a\u{ad}b\u{200b}c`.", 280.);
    let (_, l) = v.page(0).unwrap().lines().next().unwrap();
    assert_eq!(l.text(), "abc a\u{ad}b\u{200b}c.");
}

const JAPANESE: &[u8] =
    include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");

fn japanese(raw: &str, width: f64) -> Snapshot {
    let mut config = settings(width);
    config["locale"] = json!("ja");
    config["bodyText"]["fontFamily"] = json!("Noto Serif JP");
    let mut engine = engine();
    engine.register_font("Noto Serif JP", JAPANESE).unwrap();
    engine.set_font_fallback(postext_engine::FontFallback::Declared);
    engine.compose(&book(raw, config)).unwrap()
}

#[test]
fn neighbouring_quotes_can_break_while_their_code_edge_stays_attached() {
    for (raw, width, expected) in [
        ("I read 私の本 and try `echo` with it.", 59., vec!["I read 私", "の本 and", "try echo", "with it."]),
        ("I read 私の本`echo` and will do so.", 47., vec!["I read", "私の", "本echo", "and", "will do", "so."]),
        ("I read `echo`私の本 and will do so.", 89., vec!["I read echo私の", "本 and will do", "so."]),
    ] {
        let v = japanese(raw, width);
        let lines = v.page(0).unwrap().lines().map(|(_, l)| l.text()).collect::<Vec<_>>();
        assert_eq!(lines, expected);
    }
}

#[test]
fn unicode_fallback_wraps_code_words_and_removes_only_interior_edges() {
    for (width, expected) in [(25., vec!["echo", "本"]), (31., vec!["echo", "本"]), (326., vec!["echo 本"])] {
        let v = japanese("I read 私の本 and try `echo 本` with it now.", width);
        let mut words = vec![];
        for (_, line) in v.page(0).unwrap().lines() {
            for c in line.line.code_boxes() {
                let width = line.line.runs[c.runs.clone()].iter().map(|r| r.advance).sum::<f64>();
                assert!((width + 4.4 - c.frame.width).abs() < 1e-8);
                words.push(&line.text()[c.text.clone()]);
            }
        }
        assert_eq!(words, expected);
    }
}

fn variant(change: Value, value: &str) -> Snapshot {
    let mut config = settings(300.);
    let mut named = config["bodyText"].clone();
    named["id"] = json!("note");
    named.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    config["paragraphStyles"] = json!([named]);
    engine().compose(&book(&format!(":::paragraphs{{style=note}}\nLuz `{value}` fin.\n:::"), config)).unwrap()
}

#[test]
fn the_capitalised_label_uses_the_cased_spelling_and_the_authored_source_units() {
    for (a, b) in [("echo", "ECHO"), ("iı", "II"), ("ıı Straße", "II STRAßE"), ("e\u{301}x", "E\u{301}X")] {
        let v = variant(json!({"textTransform":"uppercase"}), a);
        let expected = variant(json!({}), b);
        let (_, l) = v.page(0).unwrap().lines().next().unwrap();
        let (_, right) = expected.page(0).unwrap().lines().next().unwrap();
        let [c] = l.line.code_boxes() else { panic!() };
        assert_eq!(&l.text()[c.text.clone()], b);
        assert_eq!(l.text(), format!("LUZ {b} FIN."));
        assert_eq!(c.frame.width, right.line.code_boxes()[0].frame.width);
        let glyphs = |l: &postext_engine::PlacedLine| {
            let code = &l.line.code_boxes()[0];
            l.line.runs[code.runs.clone()]
                .iter()
                .flat_map(|r| &l.line.glyphs[r.glyphs.clone()])
                .map(|g| (g.id, g.source(), g.advance))
                .collect::<Vec<_>>()
        };
        assert_eq!(glyphs(l), glyphs(right));
    }
}

#[test]
fn small_caps_change_the_glyphs_without_changing_the_logical_code_word() {
    let word = "iı PATH Straße Café";
    let view = variant(json!({"smallCaps":true}), word);
    let (f, l) = view.page(0).unwrap().lines().next().unwrap();
    let mut parts = l.line.code_segments(0);
    let first = parts.next().unwrap();
    assert_eq!(first.text, "iı");
    assert_eq!(first.cased_text(), "II");
    assert_eq!(first.bytes.len(), 3);
    assert_eq!(first.run.size, 7.6 * 0.7);
    assert!(first.run.small_caps);
    assert_eq!(&l.text()[first.bytes], "iı");
    let reference = variant(json!({}), "II");
    let (_, printed) = reference.page(0).unwrap().lines().next().unwrap();
    let a = &l.line.glyphs[first.run.glyphs.clone()];
    let b = &printed.line.glyphs[printed.line.code_segments(0).next().unwrap().run.glyphs.clone()];
    assert_eq!(a.len(), 2);
    for (small, full) in a.iter().zip(b) {
        assert_eq!(small.id, full.id);
        assert!((small.advance - full.advance * 0.7).abs() < 1e-8);
        assert_eq!(small.source(), full.source());
    }
    assert_eq!(l.text(), format!("LUZ {word} FIN."));
    assert_eq!(view.exchange_line_text(f, l), l.text());
    assert_eq!(l.line.exchange_code_text(0).unwrap(), word);
    let mut painted = String::new();
    for piece in l.line.code_segments(0) {
        assert_eq!(piece.text, &l.text()[piece.bytes.clone()]);
        painted.push_str(&piece.cased_text());
    }
    assert_eq!(painted, "II PATH STRAßE CAFÉ");
    let v = variant(json!({"smallCaps":true}), "e\u{301}d");
    let (_, line) = v.page(0).unwrap().lines().next().unwrap();
    let segments: Vec<_> = line.line.code_segments(0).collect();
    assert_eq!(segments.len(), 1);
    assert_eq!(segments[0].cased_text(), "E\u{301}D");
}
