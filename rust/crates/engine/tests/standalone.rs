use postext_engine::{Engine, Result, paragraph::ParagraphSession};
use serde_json::json;

#[test]
fn korean_quoted_words_and_contextual_marks_use_the_same_rule_in_both_apis() -> Result<()> {
    use postext_engine::{Composer, FontLibrary, Styles};
    let mut engine = Engine::new();
    let mut fonts = FontLibrary::new();
    let korean: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-sans-kr-running.ttf");
    let marks: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    for (name, data) in [("Korean", korean), ("Marks", marks)] {
        engine.register_font(name, data)?;
        fonts.register(name, data)?;
    }
    let mut worker = Composer::new(fonts);
    let mut desk = ParagraphSession::new(&engine)?;
    // At 20 px, the Korean period takes 326 units instead of 325.
    // The full stop remains a legal cut in both modes. Quotes and
    // parentheses come from another face in this small font fixture.
    for (rule, text, width, first, advance) in [
        ("keep-all", "한지 ‘한’지 첫 장", 70., "한지", 36.8),
        ("normal", "한지 ‘한’지 첫 장", 70., "한지 ‘한’", 69.42),
        ("keep-all", "한지 (장)지 첫 장", 75., "한지", 36.8),
        ("normal", "한지 (장)지 첫 장", 75., "한지 (장)", 72.34),
        ("keep-all", "한지.장 첫 장", 60., "한지.", 43.32),
        ("normal", "한지.장 첫 장", 60., "한지.", 43.30),
        ("keep-all", "한지.장", 100., "한지.장", 61.72),
    ] {
        let style = Styles::resolve(
            &json!({"cjk":{"wordBreak":rule},"bodyText":{"textAlign":"left","fontFamily":"Korean",
                "fallbackFonts":["Marks"],"shapingLanguage":"document","fontSize":{"unit":"px","value":20},
                "firstLineIndent":{"unit":"px","value":0},"hyphenation":{"enabled":false}}}),
            "ko",
        )?;
        let paragraph = worker.plain(text, &style.body, width)?;
        let line = &paragraph.lines[0];
        assert_eq!(&*line.text, first, "{rule} {text}");
        assert!((line.advance - advance).abs() < 1e-6, "{rule} {text} {}", line.advance);
        for optimal in [false, true] {
            let mut req = json!({"text":text,"language":"ko","font":{"families":["Korean","Marks"],"px":20},
                "lineHeight":26,"widths":[width],"options":{"cjkWordBreak":rule,"textAlign":"left",
                    "optimal":optimal,"optimalRagged":true}});
            let reply = desk.measure(&req, Default::default())?;
            let top = &reply["lines"][0];
            assert_eq!(top["text"], first, "{rule} {text} optimal={optimal}");
            assert!((top["bbox"]["width"].as_f64().unwrap() - advance).abs() < 1e-6, "{rule} {text} {top}");
            if let Some(trace) = reply.get("breaks") {
                req["options"]["keepBreaks"] = trace.clone();
                assert_eq!(reply, desk.measure(&req, Default::default())?);
            }
        }
    }
    Ok(())
}

#[test]
fn shared_pairs_count_once_in_mixed_word_breaks() -> Result<()> {
    let mut engine = Engine::new();
    let data: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/fixtures/measurement/TestCells.ttf");
    engine.register_font("Cells", data)?;
    let mut desk = ParagraphSession::new(&engine)?;
    // Break addresses returned by 1.149.1 with the same font. A pair
    // may have a break on either side, never in the middle.
    for (text, last) in [
        ("부산까지……오늘", 6),
        ("부산까지⋯⋯오늘", 6),
        ("부산까지——오늘", 6),
        ("부산까지――오늘", 6),
        ("부산까지………오늘", 8),
        ("부산까지…………오늘", 8),
        ("부산까지……………오늘", 10),
        ("부산까지…⋯", 6),
        ("부산까지… …", 6),
        ("부산까지…A…", 8),
        ("부산까지……까지……", 8),
    ] {
        let mut req = json!({"text":text,"language":"ko","font":{"families":["Cells"],"px":16},
            "lineHeight":22,"widths":[416],"options":{"textAlign":"left","optimal":true,
                "optimalRagged":true,"breakAfterDashes":true,"cjkLineBreak":"basic",
                "cjkComposition":{"language":"ko","keepAll":true}}});
        let reply = desk.measure(&req, Default::default())?;
        assert_eq!(reply["breaks"], json!({"path":"rich","at":[last]}), "{text}");
        req["options"]["keepBreaks"] = reply["breaks"].clone();
        assert_eq!(reply, desk.measure(&req, Default::default())?, "{text}");
    }
    Ok(())
}

#[test]
fn shared_quotes_only_offer_cjk_breaks_in_the_same_word() -> Result<()> {
    use postext_engine::{Composer, FontLibrary, Styles};
    let mut engine = Engine::new();
    let mut fonts = FontLibrary::new();
    let data: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-sc-vertical.ttf");
    engine.register_font("Book", data)?;
    fonts.register("Book", data)?;
    let mut worker = Composer::new(fonts);
    let mut desk = ParagraphSession::new(&engine)?;
    let style = Styles::resolve(
        &json!({"bodyText":{"textAlign":"left","fontFamily":"Book",
            "fontSize":{"unit":"px","value":20},"firstLineIndent":{"unit":"px","value":0},
            "hyphenation":{"enabled":false}}}),
        "zh-Hans",
    )?;
    for (text, width, expected) in [
        ("）【”ABCDAB", 85., &["）【”", "ABCDAB"][..]),
        ("“A、B”ABCDAB", 85., &["“A、", "B”", "ABCDAB"]),
        ("“A、B”ABCDAB", 105., &["“A、B”", "ABCDAB"]),
        ("“AAA”BB。", 105., &["“AAA”", "BB。"]),
        // A Western word has no cut at the closing quote. Inside an
        // alphabetic sequence the apostrophe and middle dot stay internal.
        ("“A”ABCDAB", 105., &["“A”AB-", "CDAB"]),
        ("甲A’BCD", 85., &["甲", "A’BCD"]),
        ("甲A·BCD", 85., &["甲", "A·BCD"]),
        ("“A”ABCDAB 甲", 145., &["“A”ABCDAB 甲"]),
    ] {
        let paragraph = worker.plain(text, &style.body, width)?;
        let lines: Vec<_> = paragraph.lines.iter().map(|line| &*line.text).collect();
        assert_eq!(lines, expected, "{text} {width}");
        let request = json!({"text":text,"language":"zh-Hans","font":{"families":["Book"],"px":20},
            "lineHeight":26,"widths":[width],"options":{"textAlign":"left",
                "cjkComposition":style.body.cjk.as_ref()}});
        let reply = desk.measure(&request, Default::default())?;
        let lines: Vec<_> = reply["lines"].as_array().unwrap().iter().map(|line| &line["text"]).collect();
        assert_eq!(lines, expected, "{text} {width}");
    }
    Ok(())
}

#[test]
fn one_session_measures_independent_paragraphs_without_markup() -> Result<()> {
    let mut engine = Engine::new();
    let data: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    engine.register_font("Book", data)?;
    let mut desk = ParagraphSession::new(&engine)?;
    let mut request = json!({"text":"Brief words. The train left Paris after lunch and arrived in Madrid the next morning.",
        "font":{"families":["Book"],"px":16},"lineHeight":20,"widths":[112]});
    let got = desk.measure(&request, Default::default())?;
    assert_eq!(got["lines"][0]["text"], "Brief words. The ");
    request["text"] = json!("*literal*");
    let got = desk.measure(&request, Default::default())?;
    assert_eq!(got["lines"][0]["text"], "*literal*");
    Ok(())
}

#[test]
fn explicit_emphasis_faces_keep_own_advances_and_are_scoped_to_one_request() -> Result<()> {
    let mut engine = Engine::new();
    const NARROW: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/fixtures/measurement/Unit500.ttf");
    const WIDE: &[u8] = include_bytes!("../../../../packages/postext/src/__tests__/fixtures/measurement/Unit875.ttf");
    engine.register_font("Test", NARROW)?;
    engine.register_font("New", WIDE)?;
    let mut desk = ParagraphSession::new(&engine)?;
    let mut request = json!({
        "spans":[{"text":"xy"},{"text":"A","bold":true},{"text":"bc","italic":true},{"text":"d","bold":true,"italic":true}],
        "font":{"families":["Test"],"px":16,"variants":[
            {"families":["New"],"px":20},{"families":["Test"],"px":12},{"families":["New"],"px":16}
        ]},
        "lineHeight":24,"widths":[600]
    });
    let widths = |answer: serde_json::Value| {
        answer["lines"][0]["segments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|s| s["width"].as_f64().unwrap())
            .collect::<Vec<_>>()
    };
    assert_eq!(widths(desk.measure(&request, Default::default())?), vec![16., 17.5, 12., 14.]);
    request["font"].as_object_mut().unwrap().remove("variants");
    assert_eq!(widths(desk.measure(&request, Default::default())?), vec![16., 8., 16., 8.]);
    Ok(())
}

fn book() -> Result<ParagraphSession> {
    let mut engine = Engine::new();
    const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    engine.register_font("Book", ROMAN)?;
    ParagraphSession::new(&engine)
}

fn set(desk: &mut ParagraphSession, text: &str, options: serde_json::Value) -> Result<serde_json::Value> {
    let request = json!({
        "spans":[{"text":text}],
        "font":{"families":["Book"],"px":16},"lineHeight":20,"widths":[112],"options":options
    });
    let measured = desk.measure(&request, Default::default())?;
    let encoded = desk.measure_bytes(&request, Default::default())?;
    assert_eq!(encoded, serde_json::to_vec(&measured).unwrap());
    Ok(measured)
}

#[test]
fn breaks_count_utf16_validate_hashes_and_keep_the_original_text() -> Result<()> {
    let mut worker = book()?;
    let words = "One two three four five. Try the second chapter after this one.";
    let given = set(&mut worker, words, json!({"givenBreaks":[{"offset":3},{"offset":13}]}))?;
    assert_eq!(given["lines"][0]["text"], "One");
    assert_eq!(given["lines"][1]["text"], "two three");
    let changed = set(&mut worker, words, json!({"givenBreaks":[{"offset":3,"hash":"dead00"},{"offset":13}]}))?;
    assert_eq!(changed, set(&mut worker, words, json!({}))?);
    let cut = set(
        &mut worker,
        "The international office. It was warm.",
        json!({"givenBreaks":[{"offset":9,"hyphen":true}]}),
    )?;
    assert_eq!(cut["lines"][0]["text"], "The inter-");
    assert_eq!(cut["lines"][0]["hyphenated"], true);
    assert!(cut["lines"][0].get("hardBreak").is_none());
    assert!(set(&mut worker, "a𐀀b", json!({"breakAt":2})).is_err());
    let accented = set(&mut worker, "café on the square", json!({"breakAt":4}))?;
    assert_eq!(accented["lines"][0]["text"], "café");
    assert_eq!(accented["lines"][0]["hardBreak"], true);
    Ok(())
}

#[test]
fn forced_pieces_and_closed_joints_round_trip_their_own_break_addresses() -> Result<()> {
    let mut desk = book()?;
    let mut opts =
        json!({"textAlign":"justify","optimal":true,"hyphenate":true,"maxStretchRatio":2.5,"minShrinkRatio":0.6});
    let words = "One two\u{2028}three four five. Try the second chapter after this one.";
    let measured = set(&mut desk, words, opts.clone())?;
    assert_eq!(measured["breaks"], json!({"path":"rich","at":[4,16777223,16777233,16777242]}));
    opts["keepBreaks"] = measured["breaks"].clone();
    assert_eq!(measured, set(&mut desk, words, opts.clone())?);
    opts["keepBreaks"]["at"] = json!([4, 3]);
    assert!(set(&mut desk, words, opts.clone()).is_err());
    opts.as_object_mut().unwrap().remove("keepBreaks");
    let mut req = json!({"text":"The short\u{2009}sentence\u{2002}is here. Here it is, on one line.",
        "font":{"families":["Book"],"px":16},"lineHeight":20,"widths":[112],"options":opts});
    let measured = desk.measure(&req, Default::default())?;
    assert_eq!(measured["breaks"], json!({"path":"plain","at":[4,9,19,22]}));
    assert_eq!(measured["lines"][0]["segments"][2]["text"], "short\u{2009}");
    req["options"]["keepBreaks"] = measured["breaks"].clone();
    assert_eq!(measured, desk.measure(&req, Default::default())?);
    Ok(())
}

#[test]
fn alignment_stops_and_bare_addresses_are_local_to_the_paragraph() -> Result<()> {
    let mut desk = book()?;
    let req = json!({"spans":[{"text":"Paris"},{"text":"\t","tab":{}},{"text":"15.4"}],
        "font":{"families":["Book"],"px":16},"lineHeight":20,"widths":[112],
        "options":{"tabs":{"stops":[{"at":86,"decimalChar":".","align":"decimal","gapPx":0}]}}});
    let measured = desk.measure(&req, Default::default())?;
    assert_eq!(measured["lines"][0]["tabbed"], true);
    assert_eq!(measured["lines"][0]["segments"][1]["text"], "\t");
    assert!((measured["lines"][0]["bbox"]["width"].as_f64().unwrap() - 97.36).abs() < 1e-6);
    let url = "See https://example.org/only/a/really-long/proposal?query=test now. It was very clear.";
    let req = json!({"spans":[{"text":url}],"font":{"families":["Book"],"px":16},"lineHeight":20,"widths":[163]});
    let measured = desk.measure(&req, Default::default())?;
    let rest = &measured["lines"][2]["segments"][0];
    assert_eq!(rest["text"], "proposal?query=test");
    assert!((rest["width"].as_f64().unwrap() - 123.968).abs() < 1e-6);
    Ok(())
}
