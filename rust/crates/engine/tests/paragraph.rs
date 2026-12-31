use postext_engine::{Composer, Document, Error, FontDescriptor, FontLibrary, Measures, Styles, WritingMode};
use serde_json::json;
use unicode_segmentation::UnicodeSegmentation;

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const HEAVY: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf");
const ARABIC: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const JAPANESE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
fn composer() -> Composer {
    let mut fonts = FontLibrary::new();
    fonts.register("EB Garamond", LATIN).unwrap();
    fonts.register(FontDescriptor::new("EB Garamond").style(700, false), HEAVY).unwrap();
    fonts.register("Amiri", ARABIC).unwrap();
    fonts.register("Noto", JAPANESE).unwrap();
    Composer::new(fonts)
}

#[test]
fn materializes_positions_and_preserves_ligatures() {
    let mut c = composer();
    let style = Styles::resolve(&json!({}), "en").unwrap();
    let p = c.plain("Office, AV, fiction.", &style.body, 1600.0).unwrap();
    assert_eq!(p.lines.len(), 1);
    let line = &p.lines[0];
    assert!(line.glyphs.iter().any(|g| g.cluster_end > g.cluster + 1));
    assert_eq!(line.glyphs[0].pen, 0.0);
    assert!((line.glyphs.iter().map(|g| g.advance).sum::<f64>() - line.advance).abs() < 1e-8);
    assert!((line.baseline - 40.0).abs() < 1e-8);
    assert_eq!(line.source, 0..20);
    assert_eq!(line.missing_glyphs(), 0);
    c.clear_cache();
    assert_eq!(c.plain("Office, AV, fiction.", &style.body, 1600.0).unwrap(), p);
}

#[test]
fn reference_paragraph_with_runt_adjustment_and_intraword_breaks() {
    let mut c = composer();
    let styles = Styles::resolve(&json!({}), "en").unwrap();
    let text =
        "Handwriting typography internationalization biographies necessarily demonstrates publication and monographs. "
            .repeat(8);
    let width = styles.page.frames(0, false)[0].width;
    let p = c.plain(text.trim(), &styles.body, width).unwrap();
    assert_eq!(p.lines.len(), 15);
    assert_eq!(p.tightened, Some(10.0));
    assert_eq!(p.lines[1].text.as_ref(), "necessarily demonstrates publication and monographs. Hand-");
    assert_eq!(p.lines[1].source, 56..113);
    assert_eq!(p.lines[2].source, 113..176);
    assert!(p.lines[1].hyphenated);
    assert!((p.lines[0].natural - 713.0666666666666).abs() < 1e-8);
    assert!((p.lines[0].space_ratio.unwrap() - 2.021770962840169).abs() < 1e-8);
    for line in p.lines.iter().filter(|l| !l.last) {
        assert!((line.offset + line.advance - width).abs() < 1e-8);
    }
}

#[test]
fn source_intervals_survive_marks_and_explicit_breaks() {
    let doc = Document::markdown("The **first** line.  \nSecond line.");
    let parsed = doc.parse(0).unwrap();
    let styles = Styles::for_document(&doc).unwrap();
    let mut c = composer();
    let p = c.paragraph(parsed.block(0).unwrap(), &styles.body, 1600.0).unwrap();
    assert_eq!(p.lines.len(), 2);
    assert_eq!(p.lines[0].source, 0..19);
    assert_eq!(p.lines[1].source, 22..34);
    let bold = p.lines[0].runs.iter().find(|r| r.font.index() == 1).unwrap();
    assert_eq!(&p.lines[0].text[bold.text.clone()], "first");
    assert_eq!(p.lines[0].glyphs[bold.glyphs.start].source_start, 6);
    assert_eq!(p.lines[1].offset, 0.0);
}

#[test]
fn arabic_fallback_and_mixed_reading_order() {
    let styles = Styles::resolve(&json!({"bodyText":{"fontFamily":"Amiri"}}), "ar").unwrap();
    let mut c = composer();
    let p = c.plain("السلام AV السلام", &styles.body, 1600.0).unwrap();
    let l = &p.lines[0];
    assert!(l.rtl);
    assert!(l.runs.first().unwrap().rtl());
    assert!(l.runs.last().unwrap().rtl());
    assert!(l.runs.iter().any(|r| !r.rtl()));
    assert!(l.glyphs.first().unwrap().source_start > l.glyphs.last().unwrap().source_start);
    assert_eq!(&*l.text, "السلام AV السلام");
    let styles = Styles::resolve(&json!({}), "en").unwrap();
    let p = c.plain("AV السلام", &styles.body, 1600.0).unwrap();
    assert!(p.lines[0].runs.iter().any(|r| r.font.index() == 2));
}

#[test]
fn vertical_kinsoku_and_upright_substitution() {
    let styles=Styles::resolve(&json!({"bodyText":{"fontFamily":"Noto","fontSize":{"unit":"px","value":10},"firstLineIndent":{"unit":"px","value":0}},
       "layout":{"writingMode":"vertical-rl"},"cjk":{"punctuationWidth":"fullwidth","trimLineStart":false,"compressAdjacent":false,"lineBreak":"gb"}}),"zh-TW").unwrap();
    let mut c = composer();
    let p = c.plain("紅樓夢好讀。", &styles.body, 50.0).unwrap();
    assert_eq!(p.lines.len(), 2);
    assert_eq!(&*p.lines[0].text, "紅樓夢好");
    assert_eq!(&*p.lines[1].text, "讀。");
    assert_eq!(p.lines[0].writing, WritingMode::VerticalRl);
    assert!(p.lines[0].glyphs.last().unwrap().origin.y > p.lines[0].glyphs[0].origin.y);
}

#[test]
fn variable_widths_fail_explicitly_and_respect_graphemes() {
    let styles = Styles::resolve(&json!({"bodyText":{"hyphenation":{"enabled":false}}}), "en").unwrap();
    let mut c = composer();
    for width in [0.0, -1.0, f64::INFINITY, f64::NAN] {
        assert!(matches!(c.plain("A", &styles.body, width), Err(Error::Layout(_))));
    }
    let mut empty = Composer::new(FontLibrary::new());
    assert!(matches!(empty.plain("A", &styles.body, 100.0), Err(Error::MissingFont(_))));
    let input = "A\u{301}👩🏿‍🚀A\u{301}👩🏿‍🚀AB";
    let p = c.plain(input, &styles.body, 7.0).unwrap();
    assert_eq!(p.lines.iter().map(|l| l.text.as_ref()).collect::<String>(), input);
    assert!(p.lines.iter().all(|l| l.text.graphemes(true).count() == 1));
    let doc = Document::markdown("The word again and again until it works.");
    let b = doc.parse(0).unwrap();
    let m = Measures {
        widths: &[160.0, 300.0],
        indents: &[0.0, 10.0],
        avoid_hyphens: &[1],
        looseness: 0,
        whole_words: false,
    };
    let p = c.compose(b.block(0).unwrap(), &styles.body, &m).unwrap();
    assert!(p.lines.len() >= 2);
    assert_eq!(p.lines[1].offset, 10.0);
}

#[test]
fn arbitrary_mixed_runs_keep_bounded_source_positions() {
    let mut c = composer();
    let styles = Styles::resolve(&json!({}), "en").unwrap();
    let pieces = [
        "a",
        "fi",
        " ",
        "\u{ad}",
        "\u{200b}",
        "é",
        "a\u{301}",
        "🌕",
        "אב",
        "。",
        "हिन्दी",
        "السلام",
        "—",
        "zzz-",
        "ลอง",
        "メ",
        "1",
        "漢",
        "\u{200d}",
    ];
    let mut seed = 5329u32;
    for _ in 0..400 {
        let mut s = String::new();
        for _ in 0..16 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            s.push_str(pieces[(seed >> 8) as usize % pieces.len()]);
        }
        let p = c.plain(&s, &styles.body, 20.0 + (seed % 500) as f64).unwrap_or_else(|e| panic!("{s:?} {e}"));
        let len = s.encode_utf16().count();
        for l in p.lines.iter() {
            assert!(l.source.end <= len && l.source.start <= l.source.end, "{s:?}");
            for r in l.runs.iter() {
                assert!(l.run_text(r).is_some());
                assert!(l.run_glyphs(r).is_some());
            }
            for g in l.glyphs.iter() {
                assert!(g.origin.x.is_finite() && g.origin.y.is_finite() && g.advance.is_finite());
                assert!(g.source_start <= g.source_end && g.source_end as usize <= len);
            }
        }
    }
}

#[test]
fn tracking_moves_the_glyph_after_a_ligature_by_each_grapheme() {
    let mut c = composer();
    let mut style = Styles::resolve(&json!({}), "en").unwrap().body.as_ref().clone();
    for word in ["office", "éoffice", "e\u{301}office"] {
        style.text.tracking = 0.0;
        let a = c.plain(word, &style, 1200.).unwrap();
        style.text.tracking = -0.2;
        let b = c.plain(word, &style, 1200.).unwrap();
        let left = &a.lines[0].glyphs;
        let right = &b.lines[0].glyphs;
        assert_eq!(left.len(), right.len());
        let index = left.iter().position(|g| g.cluster_end > g.cluster + 1 && g.cluster > 0).expect("ligature") + 1;
        let x = &left[index];
        let before = String::from_utf16(&word.encode_utf16().take(x.cluster as usize).collect::<Vec<_>>()).unwrap();
        let expected = before.graphemes(true).count() as f64 * style.text.tracking;
        assert!(
            (right[index].pen - x.pen - expected).abs() < 1e-7,
            "{word} {:?} != {expected}",
            right[index].pen - x.pen
        )
    }
}

#[test]
fn emergency_breaks_consult_the_dictionary_without_enabling_ordinary_hyphenation() {
    let mut c = composer();
    let mut style = (*Styles::resolve(&json!({}), "en-us").unwrap().body).clone();
    style.hyphenate = false;
    style.first_indent = 0.;
    style.indent = 0.;
    style.tighten = None;
    std::sync::Arc::make_mut(&mut style.rules).exception(None, "type-setting");
    let text = "typesetting";
    let size = |c: &mut Composer, s: &str| c.plain(s, &style, 2000.).unwrap().lines[0].advance;
    let width = size(&mut c, "typeset");
    let result = c.plain(text, &style, width).unwrap();
    assert!(result.emergency);
    assert_eq!(&*result.lines[0].text, "type-");
    assert!(result.lines[0].hyphenated);
    assert_eq!(result.lines[0].source, 0..4);
    assert_eq!(result.lines[1].source.start, 4);
    let measure = size(&mut c, text) + 1.;
    let normal = c.plain("An old typesetting", &style, measure).unwrap();
    assert!(normal.lines.iter().all(|l| !l.hyphenated));
    assert_eq!(&*normal.lines.last().unwrap().text, text);
}

#[test]
fn an_escaped_opener_belongs_to_the_wrapped_line_but_the_glyph_keeps_its_offset() {
    let mut c = composer();
    for punctuation in ['$', '*', '_', '~', '^', '\x60'] {
        let md = format!("Price 🐟 paid \\{punctuation}40 per trip and \\{punctuation}50 to return.");
        let doc = Document::markdown(md.clone());
        let parsed = doc.parse(0).unwrap();
        let style = Styles::for_document(&doc).unwrap().body;
        let block = parsed.block(0).unwrap();
        let units: Vec<_> = md.encode_utf16().collect();
        let mut count = 0;
        for width in (160..=600).step_by(17) {
            let p = c.paragraph(block, &style, width as f64).unwrap();
            for pair in p.lines.windows(2) {
                let line = &pair[1];
                if !line.text.starts_with(punctuation) {
                    continue;
                }
                let at = line.source.start;
                assert_eq!(&units[at..at + 2], &[92, punctuation as u16]);
                assert_eq!(block.text.original(line.plain.start), Some(at + 1));
                assert_eq!(line.glyphs[0].source_start as usize, at + 1);
                assert!(units[pair[0].source.end..at].iter().all(|&n| n == 32));
                count += 1;
            }
        }
        assert!(count > 0, "{md}");
    }
}

#[test]
fn a_literal_backslash_in_code_is_a_printed_character() {
    let md = "Pay \x60a\\$b\x60 and \\$9.";
    let doc = Document::markdown(md);
    let parsed = doc.parse(0).unwrap();
    let text = &parsed.block(0).unwrap().text;
    assert_eq!(text.value.as_ref(), "Pay a\\$b and $9.");
    assert_eq!(text.original(5), Some(6));
    assert_eq!(text.original(6), Some(7));
    assert_eq!(text.original(13), Some(md.rfind('$').unwrap()));
}

#[test]
fn quotation_insets_reserve_only_the_requested_side_and_zero_overrides_body() {
    let source = postext_engine::Source::new("> A keeper trims the wick before dusk.");
    let mut composer = composer();
    for hanging in [false, true] {
        let config = json!({"bodyText":{"firstLineIndent":{"value":31,"unit":"px"},
            "hangingIndent":hanging,"blockquote":{"italic":false,
                "indent":{"value":75,"unit":"px"},"firstLineIndent":{"value":0,"unit":"px"}}}});
        let styles = Styles::resolve(&config, "en").unwrap();
        let parsed = postext_engine::Parser::new().read(0, &source, &config).unwrap();
        let b = parsed.block(0).unwrap();
        let q = styles.of(b);
        assert_eq!((q.first_indent, q.indent), (0., 0.));
        let p = composer.paragraph(b, &q, 440.).unwrap();
        let mut plain = (*q).clone();
        plain.inset = 0.;
        let same = composer.paragraph(b, &plain, 365.).unwrap();
        assert_eq!(p.lines.len(), same.lines.len());
        for (one, two) in p.lines.iter().zip(same.lines.iter()) {
            assert_eq!(one.text, two.text);
            assert_eq!(one.offset, two.offset + 75.);
        }
    }
}

#[test]
fn end_inset_shortens_the_measure_without_moving_the_start() {
    let settings = json!({"paragraphStyles":[{"id":"asymmetric","indent":{"value":23,"unit":"px"},
        "endIndent":{"value":41,"unit":"px"},"hangingIndent":{"value":53,"unit":"px"},
        "firstLineIndent":{"value":19,"unit":"px"}}]});
    let styles = Styles::resolve(&settings, "en").unwrap();
    let style = &styles.named["asymmetric"];
    let mut c = composer();
    let text = "One two three four five six seven eight nine ten";
    let p = c.plain(text, style, 362.).unwrap();
    let mut plain = (**style).clone();
    plain.inset = 0.;
    plain.end_inset = None;
    let no_edges = c.plain(text, &plain, 298.).unwrap();
    assert!(p.lines.len() >= 2);
    assert_eq!(p.lines.len(), no_edges.lines.len());
    for (i, line) in p.lines.iter().enumerate() {
        assert_eq!(line.offset, if i == 0 { 42. } else { 76. });
        assert_eq!(line.text, no_edges.lines[i].text);
    }
}

#[test]
fn synthetic_capitals_use_the_original_boundaries_and_display_only_casing() {
    let source = "Read :smallcaps[Go Straße Árvore ﬀ 🧭 𐐨] now.";
    let doc = Document::markdown(source);
    let parsed = doc.parse(0).unwrap();
    let b = parsed.block(0).unwrap();
    let style = Styles::for_document(&doc).unwrap().body;
    let mut c = composer();
    let set = c.paragraph(b, &style, 4000.).unwrap();
    let l = &set.lines[0];
    assert_eq!(&*l.text, "Read GO STRAßE ÁRVORE ﬀ 🧭 𐐨 now.");
    assert_eq!(&*b.text.value, "Read Go Straße Árvore ﬀ 🧭 𐐨 now.");
    assert_eq!(l.source, 0..source.encode_utf16().count());
    assert_eq!(l.plain.len(), b.text.units());
    for r in l.runs.iter().filter(|r| !r.space) {
        let s = l.run_text(r).unwrap();
        let lower = matches!(s, "O" | "TRA" | "E" | "RVORE");
        assert!((r.size - style.text.size * if lower { 0.7 } else { 1. }).abs() < 1e-8, "{s} at {}", r.size);
        assert!(!r.script_size);
    }
    let at = source[..source.find("o Straße").unwrap()].encode_utf16().count();
    let small = l.glyphs.iter().find(|g| g.source_start as usize == at).unwrap();
    assert_eq!(small.source(), at..at + 1);
    let original = c.plain("Read Go Straße Árvore ﬀ 🧭 𐐨 now.", &style, 4000.).unwrap();
    assert_ne!(original.lines[0].natural, l.natural);
}

#[test]
fn caps_keep_script_slots_and_do_not_leak_into_the_following_paragraph() {
    let mut c = composer();
    let mut style = (*Styles::resolve(&json!({}), "en").unwrap().body).clone();
    style.small_caps = true;
    let doc = Document::markdown("Greek ^raised^ and ~lower~ letters.");
    let input = doc.parse(0).unwrap();
    let set = c.paragraph(input.block(0).unwrap(), &style, 4000.).unwrap();
    let l = &set.lines[0];
    for key in ["RAISED", "LOWER"] {
        let r = l.runs.iter().find(|r| l.run_text(r) == Some(key)).unwrap();
        assert!(r.script_size);
        assert!((r.size - style.text.size * 0.583 * 0.7).abs() < 1e-8);
    }
    style.uppercase = true;
    let greek = c.plain("άλφα Ἀθήνα ΐ μια", &style, 4000.).unwrap();
    assert_eq!(&*greek.lines[0].text, "ΑΛΦΑ ΑΘΗΝΑ Ϊ ΜΙΑ");
    style.small_caps = false;
    style.uppercase = false;
    let plain = c.plain("Text in its own case", &style, 4000.).unwrap();
    assert_eq!(&*plain.lines[0].text, "Text in its own case");
}

#[test]
fn hyphens_at_small_cap_breaks_are_full_size_and_have_no_manuscript_character() {
    let mut c = composer();
    let mut style = (*Styles::resolve(&json!({}), "en").unwrap().body).clone();
    style.first_indent = 0.;
    style.indent = 0.;
    style.hyphenate = false;
    style.small_caps = true;
    style.tighten = None;
    std::sync::Arc::make_mut(&mut style.rules).exception(None, "alpha-betical");
    let width = c.plain("alpha-", &style, 2000.).unwrap().lines[0].advance;
    let split = c.plain("alphabetical", &style, width + 0.1).unwrap();
    let l = &split.lines[0];
    assert_eq!(&*l.text, "ALPHA-");
    assert_eq!(l.source, 0..5);
    assert_eq!(split.lines[1].source.start, 5);
    let hyphen = l.runs.last().unwrap();
    assert_eq!(l.run_text(hyphen), Some("-"));
    assert_eq!(hyphen.size, style.text.size);
    assert_eq!(l.glyphs[hyphen.glyphs.start].source(), 5..5);
    assert!((l.advance - width).abs() < 1e-6);
}

#[test]
fn a_capital_can_change_utf8_length_without_moving_an_editor_position() {
    use postext_engine::{Affinity, Engine, Position, Selection};
    let text = ":smallcaps[ſea and café]  \nOne more line.";
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", LATIN).unwrap();
    let view = engine.compose(&Document::markdown(text)).unwrap();
    let mut lines = view.page(0).unwrap().lines();
    let (b, l) = lines.next().unwrap();
    assert_eq!(l.text(), "SEA AND CAFÉ");
    assert_eq!(&text[view.line_source(b, l).unwrap().bytes()], ":smallcaps[ſea and café]");
    let byte = text.find("ea").unwrap();
    let pos = Position::new(0, byte);
    assert_eq!(view.caret(pos, Affinity::Downstream).unwrap().position(), pos);
    let selection = Selection::new(Position::new(0, text.find('ſ').unwrap()), pos);
    assert_eq!(view.highlights(&[selection]).unwrap().len(), 1);
    assert_eq!(lines.next().unwrap().1.text(), "One more line.");
}

#[test]
fn inline_samples_keep_their_advance_between_ideographs_in_either_axis() {
    let source = "先生:swatch{color=#c13 size=16px gap=4px}本と私";
    let p = Document::markdown(source).parse(0).unwrap();
    let mut c = composer();
    for mode in ["horizontal-tb", "vertical-rl"] {
        let styles=Styles::resolve(&json!({"bodyText":{"fontFamily":"Noto","fontSize":{"unit":"px","value":10},"firstLineIndent":{"unit":"px","value":0}},
           "layout":{"writingMode":mode},"cjk":{"punctuationWidth":"fullwidth","trimLineStart":false,"compressAdjacent":false,"lineBreak":"gb"}}),"zh-TW").unwrap();
        let set = c.paragraph(p.block(0).unwrap(), &styles.body, 41.).unwrap();
        let l = &set.lines[0];
        let r = l.runs.iter().find(|r| r.chip.is_some()).expect("inline color");
        assert_eq!(r.advance, 20., "{mode}");
        assert_eq!(&*l.text, "先生\u{2064}");
        assert_eq!(l.missing_glyphs(), 0);
        let b = r.ink.unwrap();
        assert_eq!((b.width, b.height), (16., 16.));
    }
}

#[test]
fn a_rtl_color_sample_places_the_gap_on_the_physical_left() {
    let p = Document::markdown("سلام :swatch{color=#abc size=15px gap=5px} سلام").parse(0).unwrap();
    let style = Styles::resolve(&json!({"direction":"rtl","bodyText":{"fontFamily":"Amiri"}}), "ar").unwrap();
    let set = composer().paragraph(p.block(0).unwrap(), &style.body, 1200.).unwrap();
    let r = set.lines[0].runs.iter().find(|r| r.chip.is_some()).unwrap();
    let c = r.chip.as_ref().unwrap();
    assert_eq!((c.left, c.right), (5., 0.));
    assert!((r.ink.unwrap().x - r.start - 5.).abs() < 1e-8);
}

#[test]
fn fallback_to_the_general_solver_preserves_sideways_rtl_shaping() {
    let mut c = composer();
    c.typesetter()
        .register_font(
            "Books",
            &include_bytes!(
                "../../../../packages/postext-pdf/src/__tests__/fixtures/color/noto-emoji-colrv1-subset.ttf"
            )[..],
        )
        .unwrap();
    let mut p = (*Styles::resolve(&json!({}), "en").unwrap().body).clone();
    let arabic = "السلام";
    let shaped = |c: &mut Composer, text: &str, style: &postext_engine::ParagraphStyle| {
        let result = c.plain(text, style, 700.).unwrap();
        let l = &result.lines[0];
        let r = l.runs.iter().find(|r| &l.text[r.text.clone()] == arabic).unwrap();
        assert!(r.rtl());
        assert_eq!(l.missing_glyphs(), 0);
        let ids = l.run_glyphs(r).unwrap().iter().map(|g| g.id).collect::<Vec<_>>();
        (r.rotation, ids)
    };
    let (_, expected) = shaped(&mut c, arabic, &p);
    for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
        p.writing = mode;
        for text in ["本 السلام あ", "本 السلام 📚 あ"] {
            let (rotation, ids) = shaped(&mut c, text, &p);
            assert_eq!(ids, expected, "{text}");
            assert_eq!(rotation, 1);
        }
    }
}

#[test]
fn weak_digits_keep_their_advance_between_rtl_runs_on_a_cjk_line() {
    let mut c = composer();
    c.typesetter()
        .register_font(
            "Hebrew",
            &include_bytes!(
                "../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansHebrew-Regular.ttf"
            )[..],
        )
        .unwrap();
    let mut p = (*Styles::resolve(&json!({}), "en").unwrap().body).clone();
    p.first_indent = 0.;
    let widths = ["السلام", "123", "שלום"].map(|s| c.plain(s, &p, 700.).unwrap().lines[0].natural);
    for text in ["あ السلام123שלום 本。", "あ السلام 123 שלום 本。"] {
        let result = c.plain(text, &p, 700.).unwrap();
        let l = &result.lines[0];
        let mut positions = vec![];
        for ((word, level), width) in [("السلام", 1), ("123", 2), ("שלום", 1)].into_iter().zip(widths) {
            let r = l.runs.iter().find(|r| &l.text[r.text.clone()] == word).unwrap();
            assert_eq!(r.level, level);
            assert!((r.advance - width).abs() < 1e-6);
            positions.push(r.start);
        }
        assert!(positions.windows(2).all(|p| p[0] > p[1]));
        assert!((l.runs.iter().map(|r| r.advance).sum::<f64>() - l.advance).abs() < 1e-6);
    }
}

#[test]
fn latin_words_turn_as_shaped_runs_and_keep_optimal_breaks() {
    let mut c = composer();
    let mut p = (*Styles::resolve(
        &json!({"bodyText":{
            "fontFamily":"EB Garamond","fontSize":{"unit":"px","value":32},"lineHeight":{"unit":"px","value":42},
            "textAlign":"left","firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false}
        }}),
        "en",
    )
    .unwrap()
    .body)
        .clone();
    for (text, width) in [
        (
            "Going back through the small towns of the valley, the road passes the old school and crosses the river near the market.",
            241.,
        ),
        ("Le café de l'hôtel A23, les affiches de 2025 et une tarte au citron.", 292.),
        ("Café office Cafe\u{301} and the view of green fields from the library.", 375.),
        ("Москва и Санкт-Петербург", 241.),
    ] {
        for optimal in [true, false] {
            p.optimal = optimal;
            p.writing = WritingMode::Horizontal;
            let horizontal = c.plain(text, &p, width).unwrap();
            assert!(horizontal.lines.len() > 1);
            for mode in [WritingMode::VerticalRl, WritingMode::VerticalLr] {
                p.writing = mode;
                let vertical = c.plain(text, &p, width).unwrap();
                assert_eq!(vertical.lines.len(), horizontal.lines.len(), "{text} {optimal}");
                for (v, h) in vertical.lines.iter().zip(horizontal.lines.iter()) {
                    assert_eq!(v.text, h.text);
                    assert_eq!(v.source, h.source);
                    assert_eq!(v.missing_glyphs(), 0, "{text}");
                    assert!(v.runs.iter().all(|run| run.rotation == 1 && !run.combined));
                    assert_eq!(v.glyphs.len(), h.glyphs.len());
                    for (a, b) in v.glyphs.iter().zip(h.glyphs.iter()) {
                        assert_eq!(
                            (a.id, a.cluster, a.cluster_end, a.source()),
                            (b.id, b.cluster, b.cluster_end, b.source())
                        );
                        assert!((a.advance - b.advance).abs() < 1e-6);
                        assert!((a.origin.y - b.origin.x).abs() < 1e-6);
                        // Turn the OpenType offset about the family's
                        // alphabetic axis. Horizontal leading does not
                        // determine that axis on a vertical sheet (#2572).
                        let turned = v.height / 2. - p.text.size * 0.38;
                        assert!((a.origin.x - (turned - (b.origin.y - h.baseline))).abs() < 1e-6);
                    }
                }
            }
        }
    }
}

#[test]
fn quoted_cells_and_paired_marks_keep_a_single_vertical_advance() {
    let mut c = composer();
    let style=Styles::resolve(&json!({"cjk":{"region":"japan","uprightDigits":2},
        "layout":{"writingMode":"vertical-rl"},"bodyText":{"fontFamily":"EB Garamond","textAlign":"left","hyphenation":{"enabled":false}}
    }),"en").unwrap();
    let p = &style.body;
    let a = c.plain("From page 12 to the old school !? the stop at 45", p, 4000.).unwrap();
    let line = &a.lines[0];
    assert_eq!(line.missing_glyphs(), 0);
    let joined = line
        .runs
        .iter()
        .filter(|r| r.combined)
        .map(|r| {
            assert_eq!(r.rotation, 0);
            assert!((r.advance - p.text.size).abs() < 1e-6);
            line.run_text(r).unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(joined, ["!?", "45"]);
    let b = c.plain("At the station it says 先生 now.", p, 4000.).unwrap();
    let l = &b.lines[0];
    assert_eq!(l.missing_glyphs(), 0);
    let cells = l.runs.iter().filter(|r| r.rotation == 0).map(|r| l.run_text(r).unwrap()).collect::<String>();
    assert_eq!(cells, "先生");
}

#[test]
fn directional_scratch_can_alternate_tabs_cells_and_unicode_without_leaking_levels() {
    let mut hot = composer();
    let mut cold = composer();
    let config = json!({"bodyText":{"tabStops":[{"position":"64%","align":"decimal","leader":"."}]}});
    let english = Styles::resolve(&config, "en").unwrap();
    let arabic = Styles::resolve(
        &json!({"direction":"rtl","bodyText":{"fontFamily":"Amiri","tabInterval":{"value":180,"unit":"px"}}}),
        "ar",
    )
    .unwrap();
    let mut vertical = (*english.body).clone();
    vertical.writing = WritingMode::VerticalRl;
    let controls = [
        (&*english.body, "Café\t7.80", 206.),
        (&*arabic.body, "السلام\t(9.25)", 480.),
        (&vertical, "「日」١٢ السلام", 250.),
        (&*english.body, "", 90.),
        (&*arabic.body, "a \u{2066}42\u{2069}\tب", 130.),
        (&*english.body, "😀\tA\u{301} 12", 230.),
        (&vertical, "「日本語」📚 السلام", 116.),
        (&*english.body, "x\t", 51.),
        (&*arabic.body, "٨٣\t١٢٫٥٠", 720.),
    ];
    let expected = controls.map(|(style, text, width)| {
        cold.clear_cache();
        cold.plain(text, style, width).unwrap()
    });
    for rotation in 0..controls.len() {
        if rotation == 4 {
            hot.clear_cache();
        }
        for i in 0..controls.len() {
            let at = (i + rotation) % controls.len();
            let (style, text, width) = controls[at];
            let line = hot.plain(text, style, width).unwrap();
            assert_eq!(line, expected[at], "rotation {rotation} at {text:?}");
        }
    }
}

#[path = "paragraph/orientation.rs"]
mod orientation;

#[path = "paragraph/ruby.rs"]
mod ruby;

#[path = "paragraph/arabic.rs"]
mod arabic;
#[path = "paragraph/joints.rs"]
mod joints;
#[path = "paragraph/script.rs"]
mod script;

#[test]
fn the_page_direction_preserves_cell_spacing_and_chooses_the_visual_period() {
    const HAN: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-language.ttf");
    let mut fonts = FontLibrary::new();
    fonts.register("Han", HAN).unwrap();
    let mut c = Composer::new(fonts);
    for rtl in [false, true] {
        let config = json!({"direction":if rtl {"rtl"} else {"ltr"},"bodyText":{
            "fontFamily":"Han","fontSize":{"unit":"px","value":25},"lineHeight":{"unit":"px","value":42},
            "firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false},
            "optimalLineBreaking":false,"textAlign":"left"
        }});
        let p = Styles::resolve(&config, "ar").unwrap();
        for (text, advance) in [("本 4.0", 67.225), ("GP本4.0", 107.9), ("年月 10 日", 113.2), ("本 10:30.", 101.15)]
        {
            let paragraph = c.plain(text, &p.body, 410.).unwrap();
            let line = &paragraph.lines[0];
            assert_eq!(line.missing_glyphs(), 0);
            assert_eq!(line.rtl, rtl);
            assert_eq!(line.text.as_ref(), text);
            assert!((line.natural - advance).abs() < 1e-8, "{text} rtl={rtl} {}", line.natural);
            assert!((line.advance - advance).abs() < 1e-8);
            let period = rtl && text.ends_with('.');
            assert_eq!(line.glyphs[0].source_start, if period { 7 } else { 0 });
            assert_eq!(
                line.runs[0].level,
                if period {
                    1
                } else if rtl {
                    2
                } else {
                    0
                }
            );
            if period {
                assert_eq!(line.glyphs[1].source_start, 0);
                assert_eq!(line.runs[1].level, 2);
            }
        }
        let split = c.plain("日本, 123 年", &p.body, 114.).unwrap();
        assert_eq!(split.lines[0].source, 0..3);
        assert_eq!(split.lines[0].text.as_ref(), "日本,");
    }
}

#[test]
fn the_repetition_mark_shares_its_word_across_an_authored_space() {
    let mut fonts = FontLibrary::new();
    fonts
        .register(
            "Noto Serif Thai",
            &include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/thai/noto-serif-thai-subset.ttf")
                [..],
        )
        .unwrap();
    let mut c = Composer::new(fonts);
    let config = json!({"bodyText":{"fontFamily":"Noto Serif Thai","textAlign":"left","firstLineIndent":{"value":0,"unit":"pt"}}});
    let style = Styles::resolve(&config, "th").unwrap();
    let text = "ทุก คน ทุก ๆ คน ทุก ๆ คน ทุก ๆ คน";
    for width in (160..460).step_by(9) {
        let p = c.plain(text, &style.body, width as f64).unwrap();
        assert!(p.lines.len() > 1);
        for line in p.lines.iter() {
            assert_eq!(line.missing_glyphs(), 0);
            let visible = &line.text;
            assert!(!visible.trim_start().starts_with('ๆ'), "{width} {visible:?}");
            let words = text.encode_utf16().skip(line.source.start).take(line.source.len()).collect::<Vec<_>>();
            assert_eq!(visible.trim(), String::from_utf16(&words).unwrap().trim(), "{width} {visible:?}");
        }
    }
}
