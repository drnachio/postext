use postext_engine::{
    Affinity, Chapter, Color, Command, Document, Edit, Engine, FontDescriptor, Position, Selection, Snapshot,
};
use serde_json::{Value, json};
const BODY: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const CODE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf");
const BOLD: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-700.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    e.register_font("EB Garamond", BODY).unwrap();
    e.register_font("Open Sans", CODE).unwrap();
    e.register_font(FontDescriptor::new("Open Sans").style(700, false), BOLD).unwrap();
    e
}
fn settings(width: f64) -> Value {
    let pt = |v: f64| json!({"unit":"pt","value":v});
    json!({"page":{"width":pt(width+36.),"height":pt(364.),"dpi":72,
              "margins":{"top":pt(18.),"left":pt(18.),"bottom":pt(18.),"right":pt(18.)}},
           "layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
           "bodyText":{"textAlign":"left","fontSize":pt(12.),"lineHeight":pt(16.),"firstLineIndent":pt(0.),
               "snapToGrid":false,"hyphenation":{"enabled":false}},
           "codeStyle":{"fontFamily":"Open Sans","inline":{"fontSize":pt(7.6),
              "paddingX":{"unit":"em","value":0.25},"paddingY":{"unit":"em","value":0.1},
              "borderRadius":{"unit":"em","value":0.25},"borderWidth":pt(0.3),"color":{"hex":"#15171c"},
              "background":{"hex":"#eceae4"},"borderColor":{"hex":"#d3d0c7"}}}})
}
fn book(s: &str, cfg: Value) -> Document {
    Document::book("Code", "en", vec![Chapter::new("one.md", "", s)], cfg).unwrap()
}
fn view(s: &str, width: f64) -> Snapshot {
    engine().compose(&book(s, settings(width))).unwrap()
}
#[test]
fn boxes_keep_glyphs_and_byte_intervals_in_the_original_line() {
    let raw = "Écrire **[`echo`](https://example.org/)** ici.";
    let v = view(raw, 260.);
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    let [c] = l.line.code_boxes() else { panic!() };
    assert_eq!(&l.text()[c.text.clone()], "echo");
    let runs = &l.line.runs[c.runs.clone()];
    assert_eq!(runs.len(), 1);
    let r = &runs[0];
    assert_eq!(r.weight, 700);
    assert_eq!(r.size, 7.6);
    assert!((r.start - c.start - 2.2).abs() < 1e-8);
    assert!((r.advance + 4.4 - c.frame.width).abs() < 1e-8);
    assert_eq!(r.color, Color::rgb(21, 23, 28));
    assert!(r.hyperlink_span().is_some());
    let first = raw[..raw.find("echo").unwrap()].encode_utf16().count();
    let glyphs = &l.line.glyphs[r.glyphs.clone()];
    assert_eq!(glyphs.len(), 4);
    for (i, g) in glyphs.iter().enumerate() {
        assert_eq!(g.source(), first + i..first + i + 1)
    }
    let bounds = l.code_bounds(0).unwrap();
    assert!((bounds.x - l.origin().x - c.start).abs() < 1e-8);
    assert!((bounds.height - 10.1).abs() < 1e-8);
    assert!((bounds.y + 7.14 - l.baseline()).abs() < 1e-8);
    let mut contours = 0;
    let mut painted = 0;
    v.paint(0, None, |cmd| {
        match cmd {
            Command::Path(postext_engine::Path::Contours(_), _) => contours += 1,
            Command::Glyphs(g) if g.text == "echo" => {
                painted += 1;
                assert_eq!(g.glyphs, glyphs);
            }
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    assert_eq!((contours, painted), (2, 1));
}

#[test]
fn editing_and_selecting_part_of_a_code_span_works_on_both_axes() {
    let raw = "Café `echo` here.";
    let start = raw.find("echo").unwrap();
    for writing in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let mut cfg = settings(228.);
        cfg["layout"]["writingMode"] = json!(writing);
        let e = engine();
        let mut s = e.session(book(raw, cfg.clone())).unwrap();
        let before = s.compose().unwrap();
        let pos = |n| Position::new(0, start + n);
        let mut caret = vec![];
        for i in 1..4 {
            let c = before.caret(pos(i), Affinity::Downstream).unwrap();
            assert_eq!(before.caret_at(0, c.center()).unwrap().position(), pos(i));
            caret.push(c);
        }
        let h = before.highlights(&[Selection::new(pos(1), pos(3))]).unwrap();
        assert_eq!(h.len(), 1);
        assert_eq!(h[0].source.bytes(), start + 1..start + 3);
        let d = caret[0].center().distance_squared(caret[2].center()).sqrt();
        let extent = if writing == "horizontal-tb" { h[0].bounds.width } else { h[0].bounds.height };
        assert!((extent - d).abs() < 1e-8);
        let after = s.edit(Edit::new(&before, 0, start..start + 4, "print")).unwrap();
        let expected = e.compose(&book(&raw.replace("echo", "print"), cfg)).unwrap();
        assert!(after.snapshot.pages().eq(expected.pages()));
        assert_eq!(after.snapshot.diagnostics(), expected.diagnostics());
        assert_eq!(before.line(caret[0].line).unwrap().text(), "Café echo here.");
    }
}

#[test]
fn wrapping_removes_only_the_separator_and_duplicates_no_border_or_hyphen() {
    for (source, width, expected) in [
        ("Run `echo build --watch` in the shell.", 54., vec!["echo", "build --watch"]),
        ("Set `simp-chinese-informal` as notation.", 67., vec!["simp-", "chinese-informal"]),
        ("Run `echo build --watch` in the shell.", 180., vec!["echo build --watch"]),
        ("`echo` / `echo`", 180., vec!["echo", "echo"]),
    ] {
        let v = view(source, width);
        let mut actual = vec![];
        for (_, l) in v.page(0).unwrap().lines() {
            for c in l.line.code_boxes() {
                actual.push(&l.text()[c.text.clone()]);
                let sum = l.line.runs[c.runs.clone()].iter().map(|r| r.advance).sum::<f64>();
                assert!((sum + 4.4 - c.frame.width).abs() < 1e-8);
            }
        }
        assert_eq!(actual, expected);
    }
}

#[test]
fn repeated_labels_share_contours_without_sharing_text_offsets() {
    let v = view("`echo` and `echo` with **`echo`**.", 220.);
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    let [a, b, c] = l.line.code_boxes() else { panic!() };
    assert!(std::sync::Arc::ptr_eq(&a.frame, &b.frame));
    assert_ne!(a.text, b.text);
    assert_ne!(a.runs, b.runs);
    assert_ne!(a.start, b.start);
    assert!(!std::sync::Arc::ptr_eq(&a.frame, &c.frame));
}

#[test]
fn listing_settings_alone_keep_normal_prose() {
    let mut cfg = settings(300.);
    cfg["codeStyle"].as_object_mut().unwrap().remove("inline");
    let e = engine();
    let v = e.compose(&book("Use `echo` here.", cfg.clone())).unwrap();
    let first = v.page(0).unwrap().lines().next().unwrap().1;
    assert!(first.line.code_boxes().is_empty());
    assert!(first.line.runs.iter().all(|r| r.size == 12.));
    cfg["codeStyle"]["inline"] = json!({});
    let v = e.compose(&book("Use `echo` here.", cfg)).unwrap();
    let first = v.page(0).unwrap().lines().next().unwrap().1;
    let c = &first.line.code_boxes()[0];
    assert_eq!(c.frame.size, 10.8);
    assert_eq!(c.frame.border, 0.);
    assert_eq!(c.frame.padding, 0.);
    assert_eq!(c.frame.background, Color::CLEAR);
}

#[test]
fn collapsed_tabs_and_spaces_keep_the_actual_source_for_each_character() {
    let raw = "Type ` echo  file\there ` again.";
    let v = view(raw, 250.);
    let l = v.page(0).unwrap().lines().next().unwrap().1;
    let [c] = l.line.code_boxes() else { panic!() };
    assert_eq!(l.text(), "Type echo file here again.");
    assert_eq!(&l.text()[c.text.clone()], "echo file here ");
    let letters = &l.line.runs[c.runs.clone()];
    for label in ["echo", "file", "here"] {
        let r = letters.iter().find(|r| l.line.run_text(r).unwrap().starts_with(label)).unwrap();
        let g = l.line.glyphs[r.glyphs.start];
        assert_eq!(g.source().start, raw.find(label).unwrap());
    }
    for (raw, expected) in [
        ("` echo `", "echo"),
        ("Type `  ` here.", "Type here."),
        ("a` x  y `b", "a x y b"),
        ("Type **` echo `**", "Type echo"),
        ("`a\u{a0}\u{a0}b`", "a\u{a0}\u{a0}b"),
    ] {
        let v = view(raw, 250.);
        assert_eq!(v.page(0).unwrap().lines().next().unwrap().1.text(), expected, "{raw}");
    }
}
