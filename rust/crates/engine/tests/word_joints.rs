use postext_engine::{Chapter, Document, Engine, FontDescriptor, Snapshot};
use serde_json::{Value, json};

fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font(
        "EB Garamond",
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice(),
    )
    .unwrap();
    e.register_font(
        FontDescriptor::new("EB Garamond").style(700, false),
        include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice(),
    )
    .unwrap();
    e
}
fn cfg(width: usize) -> Value {
    let pt = |v: usize| json!({"unit":"pt","value":v});
    json!({"page":{"width":pt(width+36),"height":pt(364),"dpi":72,
              "margins":{"top":pt(18),"left":pt(18),"bottom":pt(18),"right":pt(18)}},
           "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
           "bodyText":{"textAlign":"justify","fontSize":pt(12),"lineHeight":pt(16),"firstLineIndent":pt(0),
               "snapToGrid":false,"hyphenation":{"enabled":false}}})
}
#[test]
fn the_exchange_tree_keeps_measured_intervals_without_reshaping_the_glyphs() {
    let e = engine();
    for word in ["of\u{ad}fice", "A\u{ad}V", "porta-objectes", "in\u{ad}ter\u{ad}na\u{ad}tion"] {
        let v = e.compose(&book(word, cfg(200))).unwrap();
        let (_, l) = v.page(0).unwrap().lines().next().unwrap();
        let measured = l.line.segments().collect::<Vec<_>>();
        let tree = v.document_tree();
        let first = &tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
        let parts = first["segments"].as_array().unwrap();
        assert!(measured.len() >= 2, "{word:?}");
        assert_eq!(parts.len(), measured.len(), "{word:?}: {parts:?}");
        for (s, m) in parts.iter().zip(measured) {
            assert_eq!(s["text"], m.text);
            assert!((s["width"].as_f64().unwrap() - m.advance).abs() < 1e-8, "{s} vs {}", m.advance);
        }
    }
}

fn book(s: &str, c: Value) -> Document {
    Document::book("Addresses", "en", vec![Chapter::new("one.md", "", s)], c).unwrap()
}
fn words(v: &Snapshot) -> Vec<&str> {
    v.page(0).unwrap().lines().map(|(_, l)| l.text()).collect()
}

#[test]
fn the_label_can_break_without_changing_the_link_or_the_source() {
    let e = engine();
    let label = "10.1006/ijhc.2001.0458";
    let url = "https://doi.org/10.1006/ijhc.2001.0458";
    let markdown = format!("echo [{label}]({url}) now.");
    for (width, expected) in [
        (55, vec!["echo", "10.1006/", "ijhc.2001", ".0458 now."]),
        (36, vec!["echo", "10.100-", "6/ijhc", ".2001", ".0458", "now."]),
    ] {
        let v = e.compose(&book(&markdown, cfg(width))).unwrap();
        assert_eq!(words(&v), expected);
        let mut joined = String::new();
        let mut previous = 0;
        for (f, l) in v.page(0).unwrap().lines() {
            let range = v.line_source(f, l).unwrap().bytes();
            assert!(range.start >= previous && range.end <= markdown.len());
            previous = range.end;
            for r in l.line.runs.iter() {
                if let Some(i) = r.hyperlink_span() {
                    let text = v.resolved_text(f.block).unwrap();
                    assert_eq!(text.spans[i as usize].hyperlink(), Some(url));
                    assert!(r.advance > 0.);
                    joined.push_str(l.line.run_text(r).unwrap().trim_end_matches('-'));
                }
            }
        }
        assert_eq!(joined, label);
        assert!(v.diagnostics().iter().all(|d| d.code != "numberOverflow"));
    }
}

#[test]
fn plain_and_formatted_slashes_use_their_own_break_rules() {
    let e = engine();
    let rich = "echo **abc/defghij** now.";
    let mut c = cfg(37);
    let v = e.compose(&book(rich, c.clone())).unwrap();
    assert_eq!(words(&v), ["echo", "abc/", "defghij", "now."]);
    c["bodyText"]["breakAfterSlashes"] = json!(false);
    let pinned = e.compose(&book(rich, c)).unwrap();
    assert_eq!(words(&pinned), ["echo", "abc/de-", "fghij", "now."]);
    let plain = e.compose(&book("echo 10.123/example.pdf now.", cfg(55))).unwrap();
    assert_eq!(words(&plain), ["echo", "10.123/exa", "mple.pdf", "now."]);
}

#[test]
fn a_dictionary_may_help_an_overwide_host_without_cutting_at_the_scheme() {
    let e = engine();
    for (width, prefix) in [(24, "http-"), (55, "https://ex-"), (72, "https://exam-")] {
        let v = e.compose(&book("echo https://example.org/10.1006/ijhc.2001.0458 now.", cfg(width))).unwrap();
        assert_eq!(words(&v)[1], prefix);
        assert!(!words(&v).contains(&"s://"));
    }
}

#[test]
fn a_joiner_survives_an_emergency_split_in_a_plain_word() {
    let e = engine();
    let v = e.compose(&book("echo country\u{2060}side now.", cfg(36))).unwrap();
    assert_eq!(words(&v), ["echo", "countr", "y\u{2060}side", "now."]);
    let (f, l) = v.page(0).unwrap().lines().nth(2).unwrap();
    assert_eq!(v.line_source(f, l).unwrap().utf16(), 11..17);
}

#[test]
fn shaped_glyphs_cross_segment_boundaries_without_duplicating_ink() {
    let e = engine();
    for (marked, plain, expected) in [
        ("of\u{ad}fice", "office", &["of", "fice"][..]),
        ("a\u{ad}v\u{ad}a", "ava", &["a", "v", "a"][..]),
        ("caf\u{ad}été", "cafété", &["caf", "été"][..]),
        ("coun\u{ad}try\u{ad}side", "countryside", &["coun", "try", "side"][..]),
    ] {
        let full = e.compose(&book(plain, cfg(220))).unwrap();
        let divided = e.compose(&book(marked, cfg(220))).unwrap();
        let line = |v: &Snapshot| v.page(0).unwrap().lines().next().unwrap().1.line.clone();
        let reference = line(&full);
        let l = line(&divided);
        let ink = |l: &postext_engine::Line| {
            l.glyphs.iter().map(|g| (g.id, g.cluster, g.cluster_end, g.origin)).collect::<Vec<_>>()
        };
        assert_eq!(ink(&l), ink(&reference));
        assert_eq!(l.runs.len(), 1);
        let mut x = 0.;
        let mut parts = vec![];
        for s in l.segments() {
            assert_eq!(s.text, &l.text[s.bytes]);
            assert!(std::ptr::eq(s.run, &l.runs[0]));
            assert!((s.start - x).abs() < 1e-8);
            x += s.advance;
            parts.push(s.text);
        }
        assert_eq!(parts, expected);
        assert!((x - l.advance).abs() < 1e-8);
        if plain == "office" {
            assert!(l.glyphs.iter().any(|g| g.cluster < 2 && g.cluster_end > 2));
        }
    }
}

#[test]
fn a_discretionary_must_leave_room_for_the_hyphen_itself() {
    let v = engine().compose(&book("echo coun\u{ad}try\u{ad}side now.", cfg(24))).unwrap();
    assert_eq!(words(&v), ["echo", "cou-", "ntry-", "side", "now."]);
    let mut previous = 0;
    for (f, l) in v.page(0).unwrap().lines() {
        assert!(!l.line.overfull);
        let r = v.line_source(f, l).unwrap().utf16();
        assert!(r.start >= previous);
        previous = r.end;
        if l.text() == "ntry-" {
            assert_eq!(r, 8..14);
        }
    }
}

#[test]
fn thin_spaces_keep_their_advance_and_their_source_in_both_solvers() {
    let e = engine();
    let text = "echo red\u{2009}blue\u{2009}ink now.";
    for width in [28, 48, 75, 140] {
        for optimal in [true, false] {
            let mut c = cfg(width);
            c["bodyText"]["optimalLineBreaking"] = json!(optimal);
            let v = e.compose(&book(text, c)).unwrap();
            let mut words = vec![];
            for (f, l) in v.page(0).unwrap().lines() {
                let source = v.line_source(f, l).unwrap();
                assert_eq!(&text[source.bytes()], l.text());
                for s in l.line.segments().filter(|s| s.text.contains('\u{2009}')) {
                    assert!(!s.run.space);
                    let width = if s.text.starts_with("red") { 15.84 } else { 21.084 };
                    assert!((s.advance - width).abs() < 1e-8);
                    words.push(s.text);
                }
            }
            assert_eq!(words, ["red\u{2009}", "blue\u{2009}"]);
            if width == 75 && optimal {
                let (_, l) = v.page(0).unwrap().lines().next().unwrap();
                assert!((l.line.space_ratio.unwrap() - 0.67).abs() < 1e-8);
            }
        }
    }
}

#[test]
fn an_em_space_can_start_or_fill_a_line_and_own_its_source() {
    let e = engine();
    for text in ["echo 300\u{2003}000\u{2003}000 now.", "echo red\u{2003}blue\u{2003}ink now."] {
        let v = e.compose(&book(text, cfg(28))).unwrap();
        let mut seen = false;
        for (f, l) in v.page(0).unwrap().lines() {
            let src = v.line_source(f, l).unwrap();
            assert_eq!(&text[src.bytes()], l.text());
            seen |= l.text().starts_with('\u{2003}');
        }
        assert!(seen);
    }
}

fn with_ideographic_space() -> Engine {
    let mut engine = engine();
    engine
        .register_font(
            "Noto Serif JP",
            include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf")
                .as_slice(),
        )
        .unwrap();
    engine
}

#[test]
fn the_ideographic_gap_keeps_its_face_advance_and_editable_edges() {
    use postext_engine::{Affinity, Edit, Position, Selection};
    let text = "echo red\u{3000}blue\u{3000}ink now.";
    let engine = with_ideographic_space();
    for optimal in [true, false] {
        let mut c = cfg(48);
        c["bodyText"]["optimalLineBreaking"] = json!(optimal);
        let mut session = engine.session(book(text, c.clone())).unwrap();
        let v = session.compose().unwrap();
        let (f, first) = v.page(0).unwrap().lines().next().unwrap();
        assert_eq!(v.line_source(f, first).unwrap().utf16(), 0..9);
        let l = &first.line;
        assert_eq!(&*l.text, "echo red\u{3000}");
        assert!((l.natural - 38.604).abs() < 1e-8);
        assert!((l.advance - 50.604).abs() < 1e-8);
        assert_eq!((l.hanging_advance, l.measure), (12., 60.));
        assert!(l.space_ratio.is_none() && !l.overfull);
        assert!((l.ragged_space_ratio.unwrap() - 4.915).abs() < 1e-8);
        let last = l.segments().last().unwrap();
        assert_eq!(last.text, "red\u{3000}");
        assert_eq!(last.runs.len(), 2);
        assert_ne!(last.run.font, last.runs[1].font);
        assert!((last.advance - 26.64).abs() < 1e-8);
        assert_eq!(l.run_text(&last.runs[1]), Some("\u{3000}"));
        let start = Position::new(0, 8);
        let end = Position::new(0, 11);
        let range = &v.highlights(&[Selection::new(start, end)]).unwrap()[0];
        assert!((range.bounds.width - 12.).abs() < 1e-8);
        assert_eq!(range.source.bytes(), 8..11);
        for (pos, affinity) in [(start, Affinity::Downstream), (end, Affinity::Upstream)] {
            let at = v.caret(pos, affinity).unwrap().center();
            assert_eq!(v.caret_at(0, at).unwrap().position(), pos);
            assert!(v.hit_test(0, at).is_some());
        }
        let mut outside = v.caret(end, Affinity::Upstream).unwrap().center();
        outside.x += 1.;
        assert!(v.caret_at(0, outside).is_none());
        let next = session.edit(Edit::new(&v, 0, 8..11, " ")).unwrap();
        let fresh = engine.compose(&book(&text.replacen('\u{3000}', " ", 1), c)).unwrap();
        assert!(next.snapshot.pages().eq(fresh.pages()));
        assert_eq!(next.snapshot.diagnostics(), fresh.diagnostics());
        assert_eq!(l.hanging_advance, 12.);
    }
}

#[test]
fn a_full_advance_that_fits_does_not_inflate_the_measure() {
    let e = with_ideographic_space();
    let raw = "echo red\u{3000}blue\u{3000}ink now.";
    let v = e.compose(&book(raw, cfg(58))).unwrap();
    let (_, line) = v.page(0).unwrap().lines().next().unwrap();
    assert_eq!(line.text(), "echo red\u{3000}");
    assert_eq!((line.line.measure, line.line.hanging_advance), (58., 0.));
    assert!((line.line.natural - 50.604).abs() < 1e-8);
    let rich = e.compose(&book("echo **red\u{3000}blue\u{3000}ink** now.", cfg(48))).unwrap();
    assert!(rich.page(0).unwrap().lines().all(|(_, line)| line.line.hanging_advance == 0.));
    let full = e.compose(&book("echo 300\u{3000}000\u{3000}000 now.", cfg(75))).unwrap();
    let (_, line) = full.page(0).unwrap().lines().next().unwrap();
    assert!((line.line.advance - 87.).abs() < 1e-8);
    assert!((line.line.space_ratio.unwrap() - 2.865).abs() < 1e-8);
}

#[test]
fn right_and_centre_alignment_leave_trailing_tracking_for_the_caret() {
    use postext_engine::{Affinity, Position};
    let engine = with_ideographic_space();
    for align in ["left", "center", "right"] {
        for t in [-0.06, 3.] {
            let mut c = cfg(150);
            c["headings"] = json!({"textAlign":align, "levels":[{"level":1,"letterSpacing":{"unit":"pt","value":t},
                "fontSize":{"unit":"pt","value":12},"breakBefore":{"enabled":false}}]});
            let v = engine.compose(&book("# Title", c)).unwrap();
            let (_, line) = v.page(0).unwrap().lines().next().unwrap();
            let l = &line.line;
            assert!((l.letter_spacing - t).abs() < 1e-8);
            let factor = match align {
                "right" => 1.,
                "center" => 0.5,
                _ => 0.,
            };
            let x = 18. + (150. - l.advance + t) * factor;
            assert!((line.origin().x - x).abs() < 1e-8);
            for (at, want) in [(2, x), (7, x + l.advance)] {
                let pos = Position::new(0, at);
                let pt = v.caret(pos, Affinity::Downstream).unwrap().center();
                assert!((pt.x - want).abs() < 1e-8);
                assert_eq!(v.caret_at(0, pt).unwrap().position(), pos);
            }
        }
    }
}

#[test]
fn a_fixed_cell_detached_by_a_tight_measure_has_no_word_space_ratio() {
    use postext_engine::{Position, Selection};
    let text = "echo red\u{2003}blue\u{2003}ink now.";
    let engine = engine();
    for optimal in [true, false] {
        let mut c = cfg(28);
        c["bodyText"]["optimalLineBreaking"] = json!(optimal);
        let v = engine.compose(&book(text, c)).unwrap();
        let (f, l) = v.page(0).unwrap().lines().nth(3).unwrap();
        let line = &l.line;
        assert_eq!(l.text(), "\u{2003}ink");
        assert_eq!(v.line_source(f, l).unwrap().utf16(), 13..17);
        assert!(line.required_space_ratio().is_none());
        let pieces = line.segments().map(|s| s.text).collect::<Vec<_>>();
        assert_eq!(pieces, ["\u{2003}", "ink"]);
        let byte = text.rfind('\u{2003}').unwrap();
        let selection = Selection::new(Position::new(0, byte), Position::new(0, byte + 3));
        let marks = v.highlights(&[selection]).unwrap();
        assert_eq!(marks.len(), 1);
        assert!((marks[0].bounds.width - 12.).abs() < 1e-8);
        assert_eq!(marks[0].source.bytes(), byte..byte + 3);
    }
}

#[test]
fn the_selected_soft_hyphen_does_not_consume_the_following_ideographic_cell() {
    use postext_engine::{Edit, Position, Selection};
    let text = "echo coun\u{ad}try\u{3000}blue now.";
    let engine = with_ideographic_space();
    let mut session = engine.session(book(text, cfg(64))).unwrap();
    let v = session.compose().unwrap();
    assert_eq!(words(&v), ["echo coun-", "try\u{3000}", "blue now."]);
    let (f, line) = v.page(0).unwrap().lines().nth(1).unwrap();
    assert_eq!(v.line_source(f, line).unwrap().utf16(), 10..14);
    let cell = line.line.segments().next().unwrap();
    assert_eq!(cell.text, "try\u{3000}");
    assert_eq!(cell.runs.len(), 2);
    assert!((line.line.advance - 25.032).abs() < 1e-8);
    let at = text.find('\u{3000}').unwrap();
    let range = Selection::new(Position::new(0, at), Position::new(0, at + 3));
    let marks = v.highlights(&[range]).unwrap();
    assert!((marks[0].bounds.width - 12.).abs() < 1e-8);
    let removed = session.edit(Edit::new(&v, 0, at..at + 3, " ")).unwrap();
    let fresh = engine.compose(&book(&text.replace('\u{3000}', " "), cfg(64))).unwrap();
    assert!(removed.snapshot.pages().eq(fresh.pages()));
    let restored = session.edit(Edit::new(&removed.snapshot, 0, at..at + 1, "\u{3000}")).unwrap();
    assert!(restored.snapshot.pages().eq(v.pages()));
    assert_eq!(restored.snapshot.diagnostics(), v.diagnostics());
}

#[test]
fn division_marks_inside_a_word_never_appear_against_a_wide_space() {
    let engine = with_ideographic_space();
    for optimal in [true, false] {
        let mut c = cfg(18);
        c["bodyText"]["optimalLineBreaking"] = json!(optimal);
        let v = engine.compose(&book("a great\u{3000}\u{3000}word.", c)).unwrap();
        assert_eq!(words(&v), ["a", "gre-", "at", "\u{3000}", "\u{3000}", "wo-", "rd."]);
        let ranges = v.page(0).unwrap().lines().map(|(f, l)| v.line_source(f, l).unwrap().utf16()).collect::<Vec<_>>();
        assert_eq!(ranges, [0..1, 2..5, 5..7, 7..8, 8..9, 9..11, 11..14]);
    }
}

#[test]
fn an_unused_soft_hyphen_can_share_a_run_with_the_next_measured_interval() {
    use postext_engine::{Position, Selection};
    let text = "echo coun\u{ad}try\u{3000}blue now.";
    let engine = with_ideographic_space();
    let mut c = cfg(115);
    c["bodyText"]["textAlign"] = json!("right");
    let v = engine.compose(&book(text, c)).unwrap();
    let (_, l) = v.page(0).unwrap().lines().next().unwrap();
    assert_eq!(l.text(), "echo country\u{3000}blue now.");
    let segments = l.line.segments().collect::<Vec<_>>();
    let (a, b) = (&segments[2], &segments[3]);
    assert_eq!((a.text, b.text), ("coun", "try\u{3000}"));
    assert_eq!((a.runs.len(), b.runs.len()), (1, 2));
    assert!(std::ptr::eq(a.run, b.run));
    assert_eq!(l.line.run_text(&b.runs[1]), Some("\u{3000}"));
    assert!((a.start + a.advance - b.start).abs() < 1e-8);
    assert!((b.advance - 24.552).abs() < 1e-8);
    let at = text.find('\u{3000}').unwrap();
    let range = Selection::new(Position::new(0, at), Position::new(0, at + 3));
    let marks = v.highlights(&[range]).unwrap();
    assert_eq!(marks.len(), 1);
    assert!((marks[0].bounds.width - 11.88).abs() < 1e-8);
}

#[test]
fn unprinted_bare_breaks_stay_between_the_adjacent_source_ranges() {
    let v = with_ideographic_space().compose(&book("one re\u{200b}turn\u{3000}red now.", cfg(49))).unwrap();
    assert_eq!(words(&v), ["one re", "turn\u{3000}red", "now."]);
    let ranges = v.page(0).unwrap().lines().map(|(f, l)| v.line_source(f, l).unwrap().utf16()).collect::<Vec<_>>();
    assert_eq!(ranges, [0..6, 7..15, 16..20]);
}

#[test]
fn emergency_fitting_keeps_a_full_em_cell_that_fits_by_kerning() {
    let e = with_ideographic_space();
    for optimal in [true, false] {
        let mut c = cfg(49);
        c["bodyText"]["optimalLineBreaking"] = json!(optimal);
        let v = e.compose(&book("one **ground\u{3000}\u{3000}red** now.", c)).unwrap();
        assert_eq!(words(&v), ["one", "ground\u{3000}", "\u{3000}red", "now."]);
        let (_, l) = v.page(0).unwrap().lines().nth(1).unwrap();
        assert!((l.line.advance - 48.9).abs() < 1e-8);
    }
}

#[test]
fn an_emergency_break_at_a_typed_hyphen_does_not_make_it_discretionary() {
    let e = engine();
    let code = "**Part** ABCDEFGHIJKLMNOPQRSTUVWXYZABCDEFGHIJKLMNOP-0123456789012345678901234567890 fits.";
    let mut typed = 0;
    for width in (66..171).step_by(7) {
        let v = e.compose(&book(code, cfg(width))).unwrap();
        for (_, line) in v.pages().flat_map(|p| p.lines()) {
            let at = line.line.source.end;
            if line.text().ends_with('-') && code[..at].ends_with('-') {
                assert!(line.line.hyphenated && line.line.hard_hyphen, "{width}: {}", line.text());
                assert!(!line.line.inserted_hyphen);
                typed += 1;
            }
        }
    }
    assert!(typed > 0);
}

#[test]
fn a_repeated_hyphen_belongs_to_the_link_of_the_continued_word() {
    let e = engine();
    let md = "Veja o [guarda-chuva](https://example.org/g) e o [homem-aranha](https://example.org/h) aqui.";
    let mut seen = 0;
    for width in (44..100).step_by(3) {
        let mut settings = cfg(width);
        settings["bodyText"]["repeatHyphen"] = json!(true);
        let doc = Document::book("Links", "pt", vec![Chapter::new("one.md", "", md)], settings).unwrap();
        let tree = e.compose(&doc).unwrap().document_tree();
        for line in tree["pages"][0]["columns"][0]["blocks"][0]["lines"].as_array().unwrap() {
            if line["repeatedHyphen"] != true {
                continue;
            }
            let word = line["text"].as_str().unwrap().split_whitespace().next().unwrap();
            let first = &line["segments"][0];
            assert_eq!(first["text"], word, "{width}");
            assert_eq!(
                first["href"],
                if word.starts_with("-ch") { "https://example.org/g" } else { "https://example.org/h" }
            );
            assert!(first["width"].as_f64().unwrap() > 5.);
            seen += 1;
        }
    }
    assert!(seen > 0);
}

#[test]
fn the_optimal_ragged_measurement_keeps_a_closed_dash_with_its_prefix() {
    let mut e = Engine::new();
    let song: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-language.ttf");
    e.register_font("Song", song).unwrap();
    let mut config = cfg(660);
    config["bodyText"] = json!({"fontFamily":"Song","textAlign":"left","fontSize":{"unit":"px","value":20},
        "lineHeight":{"unit":"px","value":36},"firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false},
        "shapingLanguage":"host"});
    let doc =
        Document::book("Numbers", "zh-Hans", vec![Chapter::new("one.md", "", "a—2001 n")], config.clone()).unwrap();
    let v = e.compose(&doc).unwrap();
    let line = &v.document_tree()["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
    assert_eq!(line["segments"][0]["text"], "a—");
    assert_eq!(line["segments"][1]["text"], "2001");
    assert!((line["segments"][0]["width"].as_f64().unwrap() - 28.78).abs() < 1e-8);

    config["bodyText"]["textAlign"] = json!("justify");
    let doc = Document::book("Numbers", "en", vec![Chapter::new("one.md", "", "a—2001 n")], config.clone()).unwrap();
    let v = e.compose(&doc).unwrap();
    let line = &v.document_tree()["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
    assert_eq!(line["segments"][0]["text"], "a—");
    assert_eq!(line["segments"][1]["text"], "2001");

    // This face does not adapt the figures to their neighbours.
    let e = engine();
    config["bodyText"]["fontFamily"] = json!("EB Garamond");
    for (align, optimal) in [("justify", true), ("left", false), ("justify", false)] {
        config["bodyText"]["textAlign"] = json!(align);
        config["bodyText"]["optimalLineBreaking"] = json!(optimal);
        let doc =
            Document::book("Numbers", "en", vec![Chapter::new("one.md", "", "a—2001 n")], config.clone()).unwrap();
        let v = e.compose(&doc).unwrap();
        let line = &v.document_tree()["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
        assert_eq!(line["segments"][0]["text"], "a", "{align} {optimal}");
        assert_eq!(line["segments"][1]["text"], "—");
        assert_eq!(line["segments"][2]["text"], "2001");
    }
}
