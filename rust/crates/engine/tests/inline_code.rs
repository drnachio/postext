#[path = "inline_code/direction.rs"]
mod direction;
#[path = "inline_code/neighbours.rs"]
mod neighbours;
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

#[cfg(feature = "publication")]
fn linked_code() -> Snapshot {
    view(
        "Try [`echo`](https://example.org/) now.\n\n[`postext build --watch and render twice`](https://example.org/build)\n\nSkip [`bad`](javascript:alert) and [`unknown`](#missing).",
        134.,
    )
}

#[cfg(feature = "publication")]
#[test]
fn readers_keep_the_authored_target_on_each_visible_piece() {
    use postext_engine::Format;
    let v = linked_code();
    for (fmt, file, fixed) in [
        (Format::Html, None, true),
        (Format::HtmlReflowable, None, false),
        (Format::Epub, Some("OEBPS/text/chapter-001.xhtml"), false),
        (Format::EpubFixed, Some("OEBPS/pages/page-0001.xhtml"), true),
    ] {
        let bytes = v.export(fmt).unwrap().bytes;
        let data = if let Some(name) = file {
            postext_compress::unzip(&bytes, 8_000_000)
                .unwrap()
                .into_iter()
                .find(|e| e.name == name.as_bytes())
                .unwrap()
                .data
        } else {
            bytes
        };
        let html = std::str::from_utf8(&data).unwrap();
        assert_eq!(html.matches("href=\"https://example.org/\"").count(), 1, "{fmt:?}");
        assert_eq!(html.matches("href=\"https://example.org/build\"").count(), if fixed { 2 } else { 1 }, "{fmt:?}");
        assert!(!html.contains("href=\"javascript:") && !html.contains("href=\"#missing\""));
    }
}

#[cfg(feature = "pdf")]
#[test]
fn wrapped_examples_have_a_link_annotation_per_row() {
    let v = linked_code();
    let data = v.export(postext_engine::Format::Pdf).unwrap().bytes;
    let pdf = String::from_utf8_lossy(&data);
    assert_eq!(pdf.matches("/Subtype /Link ").count(), 3);
    assert_eq!(pdf.matches("/URI (https://example.org/)").count(), 1);
    assert_eq!(pdf.matches("/URI (https://example.org/build)").count(), 2);
    assert!(!pdf.contains("/URI (javascript:"));
}

#[test]
fn boxes_own_only_their_own_glyph_runs() {
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let mut cfg = settings(300.);
        cfg["layout"]["writingMode"] = json!(mode);
        let v = engine().compose(&book("Try `echo` and [`read file`](#here) now. `exit`", cfg)).unwrap();
        let mut count = 0;
        for (_, l) in v.page(0).unwrap().lines() {
            let boxes = l.line.code_boxes();
            count += boxes.len();
            for (j, run) in l.line.runs.iter().enumerate() {
                assert_eq!(l.line.code_index(run), boxes.iter().position(|b| b.runs.contains(&j)), "{mode} {j}")
            }
        }
        assert_eq!(count, 3);
    }
}

#[cfg(feature = "pdf")]
#[test]
fn styled_and_plain_internal_examples_reach_the_heading() {
    use postext_engine::Format;
    let raw = "See [`echo`](#method) for details.\n\n:::pagebreak\n\n## Method {#method}\n\nText.";
    for styled in [true, false] {
        let mut cfg = settings(250.);
        if !styled {
            cfg["codeStyle"].as_object_mut().unwrap().remove("inline");
        }
        let v = engine().compose(&book(raw, cfg)).unwrap();
        assert_eq!(v.page_count(), 2);
        let id = v.anchor("method").unwrap();
        let name = format!("c{}b{}", id.chapter + 1, id.index + 1);
        for fmt in [Format::Html, Format::HtmlReflowable] {
            let html = String::from_utf8(v.export(fmt).unwrap().bytes).unwrap();
            let name = if fmt == Format::Html { "pt-a-method" } else { &name };
            assert!(html.contains(&format!("id=\"{name}\"")));
            assert!(html.contains(&format!("href=\"#{name}\"")));
        }
        let data = v.export(Format::Pdf).unwrap().bytes;
        let pdf = String::from_utf8_lossy(&data);
        let annot = pdf.lines().find(|line| line.contains("/Subtype /Link ")).unwrap();
        let (_, kids) = pdf.split_once("/Type /Pages /Kids [").unwrap();
        let second = kids.split_whitespace().nth(3).unwrap();
        assert!(annot.contains(&format!("[{second} 0 R /XYZ ")));
        assert!(!annot.contains("/URI"));
    }
}

#[cfg(feature = "pdf")]
#[test]
fn replacing_a_link_changes_only_the_destination_and_source_mapping() {
    use postext_engine::Format;
    let raw = "Café [`read file`](https://example.org/a) here.";
    let start = raw.find("org/a").unwrap() + 4;
    let e = engine();
    let mut session = e.session(book(raw, settings(230.))).unwrap();
    let before = session.compose().unwrap();
    let edited = session.edit(Edit::new(&before, 0, start..start + 1, "guide")).unwrap().snapshot;
    let fresh = e.compose(&book(&raw.replace("org/a", "org/guide"), settings(230.))).unwrap();
    assert!(edited.pages().eq(fresh.pages()));
    let left = before.page(0).unwrap().lines().next().unwrap().1;
    let right = edited.page(0).unwrap().lines().next().unwrap().1;
    assert_eq!(left.code_bounds(0), right.code_bounds(0));
    assert_eq!(left.text(), right.text());
    assert_eq!(left.line.glyphs.len(), right.line.glyphs.len());
    for (a, b) in left.line.glyphs.iter().zip(right.line.glyphs.iter()) {
        assert_eq!(a.origin, b.origin);
        let shift = if a.source().start >= start { 4 } else { 0 };
        assert_eq!(b.source(), a.source().start + shift..a.source().end + shift);
    }
    for (v, suffix) in [(&before, "a"), (&edited, "guide"), (&fresh, "guide")] {
        let bytes = v.export(Format::Pdf).unwrap().bytes;
        let pdf = String::from_utf8_lossy(&bytes);
        assert!(pdf.contains(&format!("/URI (https://example.org/{suffix})")));
        assert_eq!(pdf.matches("/Subtype /Link ").count(), 1);
    }
}

#[cfg(feature = "pdf")]
#[test]
fn the_link_covers_padding_even_outside_a_short_line() {
    let mut cfg = settings(230.);
    cfg["codeStyle"]["inline"]["paddingY"] = json!({"unit":"pt","value":15});
    let v = engine().compose(&book("Visit [`read`](https://example.org/) now.", cfg)).unwrap();
    let line = v.page(0).unwrap().lines().next().unwrap().1;
    let bounds = line.code_bounds(0).unwrap();
    assert!(bounds.height > line.line.height);
    let bytes = v.export(postext_engine::Format::Pdf).unwrap().bytes;
    let pdf = String::from_utf8_lossy(&bytes);
    let annot = pdf.lines().find(|line| line.contains("/Subtype /Link ")).unwrap();
    let (_, rect) = annot.split_once("/Rect [").unwrap();
    let coords =
        rect.split(']').next().unwrap().split_whitespace().map(|t| t.parse::<f64>().unwrap()).collect::<Vec<_>>();
    assert!((coords[2] - coords[0] - bounds.width).abs() < 0.0001);
    assert!((coords[3] - coords[1] - bounds.height).abs() < 0.0001);
}

#[test]
fn the_background_reaches_the_outer_edge_of_each_code_box() {
    use postext_engine::{Brush, Path, PathElement};
    for radius in [0., 0.07, 1.9] {
        let mut cfg = settings(80.);
        cfg["codeStyle"]["inline"]["borderRadius"] = json!({"unit":"pt","value":radius});
        let v = engine().compose(&book("`postext build --watch and render twice`", cfg)).unwrap();
        let frames: Vec<_> = v.page(0).unwrap().lines().flat_map(|(_, l)| l.line.code_boxes()).collect();
        assert!(frames.len() > 1);
        let mut n = 0;
        v.paint(0, None, |cmd| {
            if let Command::Path(path, brush) = cmd {
                let (inset, curve) = match brush {
                    Brush::Fill(c, _) if c == Color::rgb(236, 234, 228) => (0., radius > 0.),
                    Brush::Stroke(c, width) if c == Color::rgb(211, 208, 199) => (width / 2., radius > width / 2.),
                    _ => return Ok(()),
                };
                let b = frames[n / 2].frame.bounds();
                match path {
                    Path::Rect(r) => {
                        assert!(!curve);
                        assert_eq!(r, b.expand(-inset))
                    }
                    Path::Contours([PathElement::Move(a), PathElement::Line(z), ..]) => {
                        assert!(curve);
                        assert_eq!(a.y, inset);
                        assert!((a.x - radius).abs() < 1e-10);
                        assert!((z.x - (b.width - radius)).abs() < 1e-10);
                    }
                    _ => panic!("missing code frame"),
                }
                n += 1;
            }
            Ok(())
        })
        .unwrap();
        assert_eq!(n, 2 * frames.len());
    }
}

#[test]
fn an_explicit_family_replaces_the_text_cascade_only_on_its_own_run() {
    let mut engine = engine();
    engine.register_font("Signs", CODE).unwrap();
    let mut config = settings(342.);
    config["symbolFont"] = json!("Signs");
    config["chipStyles"] = json!([{"id":"key","fontFamily":"Open Sans"},{"id":"plain"}]);
    let source = "Read `printf` :chip[Return]{style=key} :chip[Press]{style=plain}.";
    let snapshot = engine.compose(&book(source, config)).unwrap();
    let page = snapshot.page_tree(0).unwrap();
    let line = &page["columns"][0]["blocks"][0]["lines"][0];
    let segments = line["segments"].as_array().expect("a line of words with code");
    let code = segments.iter().find(|s| s["kind"] == "chip").unwrap();
    let run = &code["chip"]["runs"][0];
    assert_eq!(run["text"], "printf");
    assert_eq!(run["fontString"], "400 7.6px Open Sans");
    let face = |word: &str| {
        segments.iter().map(|s| &s["chip"]["runs"][0]).find(|r| r["text"] == word).unwrap()["fontString"]
            .as_str()
            .unwrap()
    };
    assert!(face("Return").ends_with("px Open Sans"), "{}", face("Return"));
    assert!(face("Press").ends_with("px EB Garamond, Signs"), "{}", face("Press"));
}
