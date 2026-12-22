use super::composer;
use postext_engine::{Composer, Document, Paragraph, Styles, WritingMode};
use serde_json::json;

fn set(c: &mut Composer, md: &str, mode: WritingMode, width: f64) -> Paragraph {
    let doc = Document::markdown(md.to_owned());
    let parsed = doc.parse(0).unwrap();
    let mut p = (*Styles::resolve(
        &json!({
            "cjk":{"region":"japan","uprightDigits":2},
            "bodyText":{"textAlign":"left","fontFamily":"Noto","fontSize":{"unit":"px","value":20},
                "firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false}}
        }),
        "ja",
    )
    .unwrap()
    .body)
        .clone();
    p.writing = mode;
    c.paragraph(parsed.block(0).unwrap(), &p, width).unwrap()
}

#[test]
fn explicit_orientation_survives_the_cjk_and_word_breakers() {
    let mut c = composer();
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        for s in
            ["本:tcy[1234]は:upright[ABC]と:sideways[本ABC]は", "Here :tcy[1234] :upright[ABC] :sideways[本ABC] ok"]
        {
            let paragraph = set(&mut c, s, mode, 1000.);
            let [line] = &*paragraph.lines else { panic!("Single line expected") };
            let runs = |needle: &str| line.runs.iter().filter(|r| line.run_text(r) == Some(needle)).collect::<Vec<_>>();
            let joined = runs("1234");
            assert!(
                joined.len() == 1 && joined[0].combined,
                "{s} {:?}",
                line.runs.iter().map(|r| (line.run_text(r), r.combined, r.rotation)).collect::<Vec<_>>()
            );
            assert!((joined[0].advance - 20.).abs() < 1e-6);
            assert!(joined[0].scale.x < 1.);
            assert_eq!(joined[0].rotation, 0);
            let start = line.text.find("本ABC").unwrap();
            let upright: Vec<_> = line
                .runs
                .iter()
                .filter(|r| {
                    r.text.start < start && line.run_text(r).is_some_and(|t| !t.is_empty() && "ABC".contains(t))
                })
                .collect();
            assert!(upright.iter().all(|r| r.rotation == 0 && !r.combined), "{s}");
            assert!((upright.iter().map(|r| r.advance).sum::<f64>() - 60.).abs() < 1e-6, "{s}");
            // Script changes can produce two shapes for one measured word.
            let sideways = line
                .runs
                .iter()
                .filter(|r| !r.text.is_empty() && (start..start + "本ABC".len()).contains(&r.text.start));
            let mut observed = String::new();
            for run in sideways {
                assert_eq!(run.rotation, 1, "{s} {:?}", line.run_text(run));
                observed.push_str(line.run_text(run).unwrap());
            }
            assert_eq!(observed, "本ABC");
            let begin = s.find("1234").unwrap();
            let at = s[..begin].encode_utf16().count();
            for (i, g) in line.glyphs[joined[0].glyphs.clone()].iter().enumerate() {
                assert_eq!(g.source_start as usize, at + i);
            }
        }
    }
}

#[test]
fn horizontal_prose_keeps_the_authored_text_and_normal_advances() {
    let mut c = composer();
    for (md, text) in [("本:tcy[1234]は", "本1234は"), ("See :upright[ABC] now", "See ABC now")] {
        let mode = WritingMode::Horizontal;
        let a = set(&mut c, md, mode, 1000.);
        let b = set(&mut c, text, mode, 1000.);
        assert_eq!(a.lines[0].text, b.lines[0].text);
        assert!(a.lines[0].runs.iter().all(|r| !r.combined && r.rotation == 0));
        assert!((a.lines[0].advance - b.lines[0].advance).abs() < 1e-6);
    }
}

#[test]
fn upright_cells_count_extended_graphemes_and_preserve_both_surrogate_units() {
    let mut c = composer();
    for md in ["本:upright[A\u{301}𠀀]と本", "See :upright[A\u{301}𠀀] now"] {
        let p = set(&mut c, md, WritingMode::VerticalRl, 1000.);
        let line = &p.lines[0];
        let start = line.text.find('A').unwrap();
        let runs: Vec<_> =
            line.runs.iter().filter(|r| r.text.start >= start && r.text.start < start + "A\u{301}𠀀".len()).collect();
        assert!((runs.iter().map(|r| r.advance).sum::<f64>() - 40.).abs() < 1e-10);
        assert!(runs.iter().all(|r| r.rotation == 0 && !r.combined));
        let at = md[..md.find('𠀀').unwrap()].encode_utf16().count();
        assert!(line.glyphs.iter().any(|g| g.source() == (at..at + 2)));
        assert!(line.glyphs.iter().all(|g| g.source().end != at + 1 && g.source().start != at + 1));
    }
}

#[test]
fn tcy_has_a_single_scale_across_script_runs() {
    let mut c = composer();
    for md in ["明:tcy[A本23]と本", "One :tcy[A本23] end"] {
        let p = set(&mut c, md, WritingMode::VerticalRl, 1000.);
        let line = &p.lines[0];
        let runs: Vec<_> = line.runs.iter().filter(|r| r.combined).collect();
        assert!(runs.len() >= 2, "{md}");
        assert!(runs.iter().all(|r| r.scale.x == runs[0].scale.x && r.scale.x < 1. && r.advance > 0.), "{md} {runs:?}");
        assert!((runs.iter().map(|r| r.advance).sum::<f64>() - 20.).abs() < 1e-6);
        for r in runs {
            assert!(line.glyphs[r.glyphs.clone()].iter().all(|g| g.advance >= 0.));
        }
    }
}

#[test]
fn the_first_ideograph_can_use_a_different_face_without_moving_the_axis() {
    use postext_engine::{FontDescriptor, FontLibrary};
    const SC: &[u8] =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-sans-sc-language.ttf");
    for bold in [false, true] {
        let mut fonts = FontLibrary::new();
        // One stack resolves 中 through fallback. The other chooses
        // a heavy instance of the same family. Only the regular face
        // supplies the family's 0.380 em axis. SC would give 0.381.
        fonts.register("Test", super::LATIN).unwrap();
        let other = if bold { FontDescriptor::new("Test").style(700, false) } else { FontDescriptor::new("SC") };
        let face = fonts.register(other, SC).unwrap();
        let mut worker = Composer::new(fonts);
        let source = if bold { "**中**ABC" } else { "中ABC" };
        let parsed = Document::markdown(source.to_owned()).parse(0).unwrap();
        let styles = Styles::resolve(
            &json!({"bodyText":{
                "fontFamily":"Test","fontSize":{"unit":"px","value":12},"lineHeight":{"unit":"px","value":16}
            }}),
            "en",
        )
        .unwrap();
        let mut style = (*styles.body).clone();
        for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
            style.writing = mode;
            let block = worker.paragraph(parsed.block(0).unwrap(), &style, 300.).unwrap();
            let line = &block.lines[0];
            assert_eq!(line.missing_glyphs(), 0);
            let first = &line.runs[0];
            assert_eq!(first.font, face);
            assert_eq!(first.rotation, 0);
            let latin = line.runs.iter().find(|r| line.run_text(r) == Some("ABC")).unwrap();
            assert_eq!(latin.rotation, 1);
            // 12 pt / 16 pt, y=18 on the published control, x=326 after rotation.
            assert!((line.alphabetic_baseline() - 12.56).abs() < 1e-8);
            assert!((line.glyphs[latin.glyphs.start].origin.x - 3.44).abs() < 1e-8);
        }
    }
}

fn stroke_style(family: &str, language: &str) -> Styles {
    Styles::resolve(
        &json!({
            "cjk":{"region":"japan"},
            "bodyText":{"textAlign":"left","fontFamily":family,"fontSize":{"unit":"px","value":12},
              "lineHeight":{"unit":"px","value":16},"firstLineIndent":{"unit":"px","value":0}}
        }),
        language,
    )
    .unwrap()
}

#[test]
fn the_joined_rule_uses_em_units_once_and_turns_with_the_frame() {
    let mut worker = composer();
    let mut style = (*stroke_style("EB Garamond", "en").body).clone();
    for mode in [WritingMode::Horizontal, WritingMode::VerticalRl, WritingMode::VerticalLr] {
        style.writing = mode;
        let block = worker.plain("先——生", &style, 300.).unwrap();
        let line = &block.lines[0];
        assert_eq!(line.missing_glyphs(), 0);
        let mut strokes = 0;
        for run in line.runs.iter() {
            if !line.run_text(run).unwrap().contains('—') {
                continue;
            }
            assert_eq!(run.rotation, u8::from(mode.vertical()));
            assert!((run.scale.x - 1.141176470588235).abs() < 1e-8, "{run:?}");
            for g in line.run_glyphs(run).unwrap() {
                let (along, cross) = if mode.vertical() { (g.origin.y, g.origin.x) } else { (g.origin.x, g.origin.y) };
                assert_eq!(g.source(), 1 + strokes..2 + strokes);
                assert!((g.advance - 12.).abs() < 1e-8);
                assert!((along - (11.915294117647058 + strokes as f64 * 11.16)).abs() < 1e-8, "{g:?}");
                let expected = if mode.vertical() { 8. - 4.56 + 2.016 } else { 12.8 - 2.016 };
                assert!((cross - expected).abs() < 1e-8, "{mode:?} {g:?}");
                strokes += 1;
            }
        }
        assert_eq!(strokes, 2);
    }
}

#[test]
fn a_single_stroke_can_turn_or_use_a_real_vertical_alternate() {
    let mut worker = composer();
    for (family, mark, turn, scale) in [("EB Garamond", '—', 1, 12. / 11.4), ("Noto", '―', 0, 1.)] {
        let mut style = (*stroke_style(family, "ja").body).clone();
        let text = format!("先{mark}生");
        for mode in [WritingMode::VerticalLr, WritingMode::Horizontal, WritingMode::VerticalRl] {
            style.writing = mode;
            let block = worker.plain(&text, &style, 300.).unwrap();
            let line = &block.lines[0];
            let run = line.runs.iter().find(|r| line.run_text(r).unwrap().contains(mark)).unwrap();
            assert_eq!(run.rotation, if mode.vertical() { turn } else { 0 }, "{family} {mode:?}");
            assert!((run.scale.x - if mode.vertical() { scale } else { 1. }).abs() < 1e-8, "{run:?}");
            let g = line.glyphs.iter().find(|g| g.source() == (1..2)).unwrap();
            assert_ne!(g.id, 0);
            if mode.vertical() {
                let (x, y) = if turn == 1 { (5.456, 12.) } else { (2., 22.56) };
                assert!((g.origin.x - x).abs() < 1e-8 && (g.origin.y - y).abs() < 1e-8, "{family} {g:?}");
            }
        }
    }
}

#[test]
fn composition_samples_the_axis_in_the_same_order_as_the_measurement_host() {
    const SC: &[u8] =
        include_bytes!("../../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-sans-sc-language.ttf");
    let mut fonts = postext_engine::FontLibrary::new();
    fonts.register("SC", SC).unwrap();
    let mut worker = Composer::new(fonts);
    let mut style = (*stroke_style("SC", "zh").body).clone();
    style.writing = WritingMode::VerticalRl;
    let block = worker.plain("中", &style, 100.).unwrap();
    assert!((block.lines[0].alphabetic_baseline() - 12.56).abs() < 1e-8);
}

#[path = "orientation/cells.rs"]
mod cells;
