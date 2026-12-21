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
