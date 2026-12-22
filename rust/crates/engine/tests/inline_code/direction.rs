use super::{book, engine, settings};
use postext_engine::{Affinity, Alignment, Composer, FontLibrary, Position, Selection, Styles};
use serde_json::json;

#[test]
fn the_edition_uses_logical_edges_after_a_paragraph_override() {
    let e = engine();
    for page in ["ltr", "rtl"] {
        for block in ["", "ltr", "rtl"] {
            let rtl = if block.is_empty() { page } else { block } == "rtl";
            let content = "Write [`echo`](https://example.org/) here.";
            let md = if block.is_empty() {
                content.to_owned()
            } else {
                format!(":::paragraphs{{dir={block}}}\n{content}\n:::")
            };
            for align in ["left", "right", "start", "end", "justify", "center"] {
                let mut cfg = settings(324.);
                cfg["direction"] = json!(page);
                cfg["bodyText"]["textAlign"] = json!(align);
                let doc = e.compose(&book(&md, cfg)).unwrap();
                let l = doc.page(0).unwrap().lines().next().unwrap().1;
                let slack = 324. - l.line.advance;
                let end = matches!(align, "right" | "end");
                let offset = if align == "center" {
                    slack / 2.
                } else if rtl != end {
                    slack
                } else {
                    0.
                };
                assert!((l.origin().x - 18. - offset).abs() < 0.00001, "{page} {block} {align}");
                let b = l.code_bounds(0).unwrap();
                let start = md.find("echo").unwrap();
                for i in 1..4 {
                    let pos = Position::new(0, start + i);
                    let c = doc.caret(pos, Affinity::Downstream).unwrap();
                    assert!(b.x < c.center().x && c.center().x < b.x + b.width);
                    assert_eq!(doc.caret_at(0, c.center()).unwrap().position(), pos);
                }
                let marks =
                    doc.highlights(&[Selection::new(Position::new(0, start), Position::new(0, start + 4))]).unwrap();
                let [h] = marks.as_slice() else { panic!() };
                assert!((h.bounds.x - b.x - 2.2).abs() < 0.00001);
                assert!((h.bounds.width - b.width + 4.4).abs() < 0.00001);
                assert_eq!(h.source.bytes(), start..start + 4);
            }
        }
    }
}

#[test]
fn a_rust_style_can_still_choose_a_physical_edge() {
    let mut fonts = FontLibrary::new();
    fonts.register("EB Garamond", super::BODY).unwrap();
    let mut c = Composer::new(fonts);
    let mut style = (*Styles::resolve(&settings(324.), "en").unwrap().body).clone();
    style.rtl = true;
    for (align, right) in
        [(Alignment::Left, false), (Alignment::Start, true), (Alignment::Right, true), (Alignment::End, false)]
    {
        style.align = align;
        let p = c.plain("Write here.", &style, 324.).unwrap();
        let line = &p.lines[0];
        let offset = if right { 324. - line.advance } else { 0. };
        assert!((line.alignment - offset).abs() < 0.00001)
    }
}

#[test]
fn the_sideways_label_uses_the_body_baseline_in_both_column_directions() {
    for mode in ["vertical-rl", "vertical-lr"] {
        for (size, height) in [(12., 16.), (8., 22.), (15., 25.)] {
            let mut cfg = settings(324.);
            cfg["layout"]["writingMode"] = json!(mode);
            cfg["bodyText"]["fontSize"]["value"] = json!(size);
            cfg["bodyText"]["lineHeight"]["value"] = json!(height);
            let doc = engine().compose(&book("Write `echo` here.", cfg.clone())).unwrap();
            let l = doc.page(0).unwrap().lines().next().unwrap().1;
            let c = &l.line.code_boxes()[0];
            let b = l.code_bounds(0).unwrap();
            let expected = l.baseline() - size * 0.38;
            let first = &l.line.runs[0];
            assert!((l.glyph_origin(first.glyphs.start).unwrap().x - expected).abs() < 0.00001);
            assert!((l.exchange_baseline(doc.fonts()) - (height / 2. + size * 0.38)).abs() < 0.00001);
            assert!((b.x + c.frame.descent - expected).abs() < 0.00001, "{mode} {size} {height}");
            let g = &l.line.runs[c.runs.clone()][0];
            assert!((l.glyph_origin(g.glyphs.start).unwrap().x - expected).abs() < 0.00001);

            let lead = engine().compose(&book("`echo` here.", cfg)).unwrap();
            let lead = lead.page(0).unwrap().lines().next().unwrap().1;
            assert_eq!(l.line.alphabetic_baseline(), lead.line.alphabetic_baseline());
        }
    }
}

#[test]
fn latin_code_keeps_its_neighbours_in_logical_order_in_an_ltr_paragraph() {
    let mut e = engine();
    e.register_font(
        "Plex Arabic",
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf")
            .as_slice(),
    )
    .unwrap();
    e.register_font(
        "Plex Hebrew",
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansHebrew-Regular.ttf")
            .as_slice(),
    )
    .unwrap();
    for (font, before, after, advance) in
        [("Plex Arabic", "مرحبا", "هنا", 26.544), ("Plex Hebrew", "שלום", "כאן", 28.428)]
    {
        for label in ["echo", "echo now"] {
            let md = format!("{before} `{label}` {after}.");
            for rtl in [false, true] {
                let mut cfg = settings(324.);
                cfg["direction"] = json!(if rtl { "rtl" } else { "ltr" });
                cfg["bodyText"]["fontFamily"] = json!(font);
                let doc = e.compose(&book(&md, cfg)).unwrap();
                let l = doc.page(0).unwrap().lines().next().unwrap().1;
                let b = l.code_bounds(0).unwrap();
                let edge = if rtl { 342. - b.x - b.width } else { b.x - 18. };
                assert!((edge - advance).abs() < 1e-6, "{md} {rtl} {edge}");
                assert_eq!(l.text(), md.replace('`', ""));
                assert_eq!(l.line.code_boxes().len(), 1);
                let pos = Position::new(0, md.find("echo").unwrap() + 1);
                let c = doc.caret(pos, Affinity::Downstream).unwrap();
                assert_eq!(doc.caret_at(0, c.center()).unwrap().position(), pos);
            }
        }
    }
}

#[test]
fn label_padding_maps_inside_the_delimiters_and_round_trips() {
    let e = engine();
    for mode in ["horizontal-tb", "vertical-rl", "vertical-lr", "rtl"] {
        let vertical = mode.starts_with("vertical");
        let mut cfg = settings(324.);
        if mode == "rtl" {
            cfg["direction"] = json!("rtl");
        } else {
            cfg["layout"]["writingMode"] = json!(mode);
        }
        let md = "Before [`echo`](https://example.org) and **`i`** after.";
        let doc = e.compose(&book(md, cfg)).unwrap();
        let l = doc.page(0).unwrap().lines().next().unwrap().1;
        for (i, s) in ["echo", "i"].into_iter().enumerate() {
            let b = l.code_bounds(i).unwrap();
            let start = md.find(s).unwrap();
            for inset in [0.5, 1.8] {
                for end in [false, true] {
                    let mut p = postext_engine::Point::new(b.x + b.width / 2., b.y + b.height / 2.);
                    if vertical {
                        p.y = b.y + if end { b.height - inset } else { inset };
                    } else {
                        p.x = b.x + if end { b.width - inset } else { inset };
                    }
                    let caret = doc.caret_at(0, p).unwrap();
                    let expected = Position::new(0, if end { start + s.len() } else { start });
                    assert_eq!(caret.position(), expected, "{mode} {s} {end} {inset}");
                    assert_eq!(caret.affinity, if end { Affinity::Upstream } else { Affinity::Downstream });
                    assert_eq!(doc.caret(expected, caret.affinity).unwrap().center(), caret.center());
                }
            }
        }
    }
}

#[test]
fn logical_prefixes_survive_justification_and_reordering() {
    let mut e = engine();
    e.register_font(
        postext_engine::FontDescriptor::new("EB Garamond").style(700, false),
        include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice(),
    )
    .unwrap();
    let mut cfg = settings(143.);
    cfg["bodyText"]["textAlign"] = json!("justify");
    let md = concat!(
        "Build with `postext build --watch`, round-trip with **Word (`.docx`)** ",
        "and **InDesign (`.idml`)**, embed the React viewer, or port catalogues ",
        "with AI agents via **WebMCP** and `postext-port`."
    );
    let doc = e.compose(&book(md, cfg)).unwrap();
    let l = doc.page(0).unwrap().lines().nth(1).unwrap().1;
    let c = &l.line.code_boxes()[0];
    assert_eq!(&l.text()[c.text.clone()], ".docx");
    assert!((c.natural_start - 109.656).abs() < 1e-8);
    assert!((c.start - 114.9686015625).abs() < 1e-8);
    let mut cfg = settings(324.);
    cfg["direction"] = json!("rtl");
    let doc = e.compose(&book("Write `echo` here.", cfg)).unwrap();
    let l = doc.page(0).unwrap().lines().next().unwrap().1;
    let c = &l.line.code_boxes()[0];
    assert!((c.natural_start - 27.708).abs() < 1e-8);
    assert!((c.start - 30.468).abs() < 1e-8);
    assert!((l.code_bounds(0).unwrap().x - l.origin().x - c.start).abs() < 1e-8);
}

#[test]
fn one_measured_face_can_keep_multiple_scripts_and_separate_joins() {
    let source = "Read `x(α) y(я)` first.";
    let doc = engine().compose(&book(source, settings(324.))).unwrap();
    let line = &doc.page(0).unwrap().lines().next().unwrap().1.line;
    let items = line.code_segments(0).collect::<Vec<_>>();
    assert_eq!(items.iter().map(|s| s.text).collect::<Vec<_>>(), ["x(α)", " ", "y(я)"]);
    for i in [0, 2] {
        let s = &items[i];
        assert_eq!(s.runs.len(), 2);
        assert!(s.runs.iter().all(|run| run.font == s.run.font));
        assert!((s.advance - s.runs.iter().map(|run| run.advance).sum::<f64>()).abs() < 1e-8);
        assert_eq!(s.text, &line.text[s.bytes.clone()]);
    }
    assert!(line.code_segments(1).next().is_none());
    let source = "Read `x(אב)` now.";
    let doc = engine().compose(&book(source, settings(324.))).unwrap();
    let line = &doc.page(0).unwrap().lines().next().unwrap().1.line;
    let items = line.code_segments(0).collect::<Vec<_>>();
    assert_eq!(
        items.iter().map(|s| (s.text, s.run.rtl())).collect::<Vec<_>>(),
        [("x(", false), ("אב", true), (")", false)]
    );
}
