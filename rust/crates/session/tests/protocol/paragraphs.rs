use super::{Host, json};
use serde_json::Value;

const FACE: &[u8] = include_bytes!("../../../../../packages/postext/src/__tests__/fixtures/measurement/TestCells.ttf");

fn measure(spans: Value) -> Value {
    let host = &mut Host::default();
    json(host, json!({"op":"font","family":"Test"}), FACE);
    let response = json(
        host,
        json!({
            "op":"measureParagraph","font":{"families":["Test"],"px":16},"spans":spans,
            "widths":[300],"lineHeight":22,"options":{"textAlign":"left","optimal":true}
        }),
        &[],
    );
    assert_eq!(response["lines"].as_array().unwrap().len(), 1, "{response}");
    response["lines"][0].clone()
}

#[test]
fn targets_and_call_numbers_remain_attached_to_their_own_segments() {
    let line = measure(json!([
        {"text":"See "},
        {"text":"Fig. 1","ref":{"resourceId":"fig","anchor":true,"pageIndex":7}},
        {"text":" here"},
        {"text":"1","footnote":{"id":"first"},"script":"sup"},
        {"text":" and "},
        {"text":"2","footnote":{"id":"next"}}
    ]));
    let segments = line["segments"].as_array().unwrap();
    let find = |name: &str, value: &str| segments.iter().find(|p| p[name] == value).unwrap_or_else(|| panic!("{line}"));
    let label = find("refResourceId", "fig");
    assert_eq!(label["text"], "Fig. 1");
    assert_eq!(label["width"], 44.);
    assert_eq!(label["refAnchor"], true);
    assert_eq!(label["refPageIndex"], 7);
    let first = find("footnoteId", "first");
    assert_eq!(first["script"], "sup");
    assert!((first["width"].as_f64().unwrap() - 4.664).abs() < 1e-6);
    let next = find("footnoteId", "next");
    assert!(next.get("script").is_none());
    assert_eq!(next["width"], 8.);
}

#[test]
fn a_double_row_note_keeps_its_delimiters_and_a_ruby_keeps_its_reading() {
    let note = measure(json!([
        {"text":"寶玉"},
        {"text":"甲戌側批","warichu":{"id":1,"open":"〔","close":"〕","fontString":"400 8px \"Test\""}},
        {"text":"道。"}
    ]));
    assert_eq!(note["text"], "寶玉〔甲戌側批〕道。");
    assert_eq!(note["bbox"]["width"], 112.);
    let parts = &note["segments"];
    assert_eq!(parts[1]["inserted"], true);
    assert_eq!(parts[3]["inserted"], true);
    assert_eq!(parts[2]["warichu"]["upper"], "甲戌");
    assert_eq!(parts[2]["warichu"]["lower"], "側批");
    let ruby = measure(json!([
        {"text":"見"},
        {"text":"紅","ruby":{"id":1,"text":"hong","fontString":"400 8px \"Test\""}},
        {"text":"樓。"}
    ]));
    assert_eq!(ruby["segments"][1]["ruby"]["text"], "hong");
    assert_eq!(ruby["bbox"]["width"], 64.);
}

#[test]
fn markers_keep_their_own_scale_and_side_and_do_not_change_neighbors() {
    let line = measure(json!([
        {"text":"I "},
        {"text":"1","footnote":{"id":"a","scale":0.7}},
        {"text":" and "},
        {"text":"2","footnote":{"id":"b","place":"side"}},
        {"text":" then "},
        {"text":"3","footnote":{"id":"c"}}
    ]));
    let calls: Vec<_> = line["segments"].as_array().unwrap().iter().filter(|s| s.get("footnoteId").is_some()).collect();
    assert_eq!(calls.len(), 3, "{line}");
    assert!((calls[0]["width"].as_f64().unwrap() - 5.6).abs() < 1e-6);
    assert_eq!(calls[1]["width"], 0.);
    assert_eq!(calls[1]["sideMarker"]["runs"][0]["dx"], -8.);
    assert_eq!(calls[2]["width"], 8.);
    assert!(calls[2].get("sideMarker").is_none());
    assert!(calls.iter().all(|s| s.get("charStyle").is_none()));
}

#[test]
fn positioned_objects_use_their_advance_and_keep_the_render_supplied_for_this_call() {
    let rendered = json!({"tex":"a","displayMode":false,"widthPx":14.25,"svg":"<svg aria-label=\"a\"/>"});
    let line = measure(json!([
        {"text":"1 "},
        {"text":"\u{e1a0}","chip":{"spans":[{"text":"key"}],"widthText":"key key","blank":true,"blankLabel":"answer"}},
        {"text":"\u{fffc}","math":{"tex":"a"},"mathRender":rendered},
        {"text":"\u{2064}","swatch":{"color":"#ff0000","box":{"sidePx":7,"gapPx":3,"radiusPx":1,"borderWidthPx":1,"borderColor":"#efab78"}}},
        {"text":" 2"}
    ]));
    let parts = &line["segments"];
    assert_eq!(line["bbox"]["width"], 100.25, "{line}");
    assert_eq!(parts[2]["kind"], "chip");
    assert_eq!(parts[2]["width"], 52.);
    assert_eq!(parts[2]["chip"]["paddingX"], 14.);
    assert_eq!(parts[2]["chip"]["blankLabel"], "answer");
    assert_eq!(parts[3]["kind"], "math");
    assert_eq!(parts[3]["mathRender"], rendered);
    assert_eq!(parts[3]["width"], 14.25);
    assert_eq!(parts[4]["kind"], "swatch");
    assert_eq!(parts[4]["width"], 10.);
    assert_eq!(parts[4]["swatch"]["side"], 7.);
    assert_eq!(parts[4]["swatch"]["borderColor"], "#efab78");
}

#[test]
fn a_box_preserves_parsed_words_without_parsing_markup_again() {
    let line = measure(json!([
        {"text":"go "},
        {"text":"\u{e1a0}","chip":{
            "spans":[{"text":"*a*"},{"text":"b","bold":true}],
            "box":{"styleId":"tip","fontSizePx":14,"paddingXPx":3,"paddingYPx":2,
                   "borderWidthPx":1,"borderRadiusPx":2,"background":"#ff0000",
                   "borderColor":"#bad123","color":"#223344"}}},
        {"text":" !"}
    ]));
    let chip = &line["segments"][2]["chip"];
    assert_eq!(chip["styleId"], "tip");
    assert_eq!(chip["runs"][0]["text"], "*a*");
    assert_eq!(chip["runs"][1]["bold"], true);
    assert_eq!(chip["boxWidth"], 36.);
    assert_eq!(chip["borderWidth"], 1.);
    assert_eq!(chip["background"], "#ff0000");
}

#[test]
fn a_fixed_gap_is_not_a_justification_space_and_an_inserted_mark_keeps_its_flag() {
    let line = measure(json!([
        {"text":"1","script":"sup"},
        {"text":"\u{2002}","fixedSpace":true},
        {"text":"word"},{"text":"!","inserted":true}
    ]));
    assert_eq!(line["segments"][1]["kind"], "text");
    assert_eq!(line["segments"][1]["text"], "\u{2002}");
    assert_eq!(line["segments"][3]["inserted"], true);
}

#[test]
fn a_block_reuses_only_the_breaks_of_its_own_solver() {
    let host = &mut Host::default();
    json(host, json!({"op":"font","family":"Test"}), FACE);
    for (text, width, path, at, hyphenate, align) in [
        ("Different opportunities today", 98, "rich", vec![5, 13, 20], true, "left"),
        ("The last thing to see.", 92, "plain", vec![3, 7, 10], true, "left"),
        ("Long-term planning and choices", 98, "rich", vec![3, 7, 10], false, "left"),
        ("Long-term planning and choices", 98, "plain", vec![2, 6, 9], false, "justify"),
        ("Every\u{ad}thing is relative", 68, "rich", vec![1, 5, 8], false, "left"),
    ] {
        let mut query = json!({
            "op":"measureParagraph","font":{"families":["Test"],"px":16},"text":text,
            "language":"en-US","dictionary":"en-us","widths":[width],"lineHeight":22,
            "options":{"textAlign":align,"optimal":true,"optimalRagged":true,"hyphenate":hyphenate}
        });
        let result = json(host, query.clone(), &[]);
        let trace = json!({"path":path,"at":at});
        assert_eq!(result["breaks"], trace, "{text}: {result}");
        query["options"]["keepBreaks"] = trace;
        assert_eq!(json(host, query.clone(), &[]), result, "{text}");
        let other = if path == "plain" { "rich" } else { "plain" };
        query["options"]["keepBreaks"] = json!({"path":other,"at":[1,2]});
        assert_eq!(json(host, query, &[]), result, "{text}");
    }
}

#[test]
fn opposite_scripts_share_one_advance_even_with_dictionary_breaks_and_tiny_measures() {
    let host = &mut Host::default();
    json(host, json!({"op":"font","family":"Test"}), FACE);
    for (first, second) in [("sub", "sup"), ("sup", "sub")] {
        for optimal in [false, true] {
            for width in [18, 38, 300] {
                let request = json!({
                    "op":"measureParagraph","font":{"families":["Test"],"px":16},"spans":[
                        {"text":"x"},{"text":"maximum","script":first},{"text":"2","script":second},
                        {"text":" again"}
                    ],
                    "widths":[width],"lineHeight":22,"dictionary":"en-us",
                    "options":{"textAlign":"left","optimal":optimal,"optimalRagged":true,"hyphenate":true}
                });
                let result = json(host, request, &[]);
                let lines = result["lines"].as_array().unwrap();
                let line = lines
                    .iter()
                    .find(|l| l["text"].as_str().unwrap().contains("maximum2"))
                    .unwrap_or_else(|| panic!("{result}"));
                let runs = line["segments"].as_array().unwrap();
                let i = runs.iter().position(|v| v["text"] == "maximum").unwrap();
                assert_eq!(runs[i]["width"], 0.);
                assert_eq!(runs[i]["stacked"], true);
                assert_eq!(runs[i]["script"], first);
                assert_eq!(runs[i + 1]["script"], second);
                assert!((runs[i + 1]["width"].as_f64().unwrap() - 7. * 4.664).abs() < 1e-6);
                if width == 18 {
                    assert_eq!(line["text"], "maximum2");
                    assert!(result.get("breaks").is_none(), "{result}");
                }
            }
        }
    }
}

#[test]
fn a_chip_keeps_both_baselines_and_the_authors_source_offsets() {
    let line = measure(json!([{"text":"\u{e1a0}","chip":{
        "spans":[{"text":"T"},{"text":"0","script":"sub"},{"text":"2","script":"sup"}],
        "sourceOffsets":[6,8,11],"box":{"styleId":"k","fontSizePx":8,"borderWidthPx":1,"borderColor":"#295AA3"}
    }}]));
    let chip = &line["segments"][0]["chip"];
    assert_eq!(chip["sourceOffsets"], json!([6, 8, 11]));
    assert_eq!(chip["borderColor"], "#295AA3");
    let runs = &chip["runs"];
    assert_eq!(runs[1]["text"], "0");
    assert_eq!(runs[1]["width"], 0.);
    assert_eq!(runs[1]["stacked"], true);
    assert_eq!(runs[1]["baselineShift"], 2.);
    assert_eq!(runs[2]["text"], "2");
    assert_eq!(runs[2]["baselineShift"], -2.664);
}

#[test]
fn projected_cell_boundaries_survive_word_division_without_consuming_visible_ink() {
    let host = &mut Host::default();
    json(host, json!({"op":"font","family":"Test"}), FACE);
    for (text, width, expected) in [
        (
            "甲乙\u{200b}丙丁Pneumonoultramicroscopic甲乙",
            83,
            vec!["甲乙丙丁", "Pneumo-", "noultrami-", "croscopic", "甲乙"],
        ),
        ("甲乙abcd\u{200b}efgh乙", 64, vec!["甲乙abcd", "efgh乙"]),
        ("甲乙1234567890\u{200b}abcd乙", 90, vec!["甲乙", "1234567890", "abcd乙"]),
        ("甲乙120㎡，甲乙", 64, vec!["甲乙", "120㎡，甲", "乙"]),
        ("甲¥5,999。乙", 30, vec!["甲", "¥5,999", "。", "乙"]),
    ] {
        for styled in [false, true] {
            let mut request = json!({
                "op":"measureParagraph","font":{"families":["Test"],"px":16},"widths":[width],
                "lineHeight":22,"options":{"textAlign":"left"}
            });
            if styled {
                request["spans"] = json!([{"text":text}]);
            } else {
                request["text"] = json!(text);
            }
            let response = json(host, request, &[]);
            let lines = response["lines"].as_array().unwrap();
            let words = lines.iter().map(|l| l["text"].as_str().unwrap()).collect::<Vec<_>>();
            assert_eq!(words, expected, "{response}");
            for line in lines {
                assert_eq!(line["cjkComposed"], true);
                assert_eq!(
                    line["text"],
                    line["segments"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .map(|s| s["text"].as_str().unwrap())
                        .collect::<String>()
                );
                let over = line["text"] == "¥5,999";
                assert_eq!(line["numberOverflow"] == true, over);
                assert_eq!(line["wordOverflow"] == true, over);
                assert_eq!(line["hyphenated"], line["text"].as_str().unwrap().ends_with('-'));
            }
        }
    }
}

#[test]
fn adjacent_links_keep_separate_cells_even_across_a_double_row_note() {
    let linked = json!({"text":"甲乙丙丁戊己","links":[
        {"start":1,"end":3,"href":"#entry"},{"start":3,"end":5,"href":"#entry"}
    ]});
    for spans in [
        json!([linked]),
        json!([
            {"text":"甲戌側批","warichu":{"id":1,"open":"〔","close":"〕","fontString":"400 8px Test"}}, linked
        ]),
    ] {
        let line = measure(spans);
        let parts = line["segments"].as_array().unwrap();
        assert_eq!(
            parts[parts.len() - 4..].iter().map(|s| s["text"].as_str().unwrap()).collect::<Vec<_>>(),
            ["甲", "乙丙", "丁戊", "己"],
            "{line}"
        );
    }
}

#[test]
fn url_joints_take_each_lines_measure_and_leave_room_for_the_trailing_ideographs() {
    let host = &mut Host::default();
    json(host, json!({"op":"font","family":"Test"}), FACE);
    for repeat in [7, 40, 800] {
        let text = format!("参见https://example.org/{}end的说明", "segment/".repeat(repeat));
        let widths = [160, 112, 96, 164, 128];
        let response = json(
            host,
            json!({
                "op":"measureParagraph","font":{"families":["Test"],"px":16},"spans":[{"text":text}],
                "widths":widths,"lineHeight":22,"options":{"textAlign":"left"}
            }),
            &[],
        );
        let lines = response["lines"].as_array().unwrap();
        let words = lines.iter().map(|l| l["text"].as_str().unwrap()).collect::<Vec<_>>();
        assert_eq!(words.concat(), text);
        assert_eq!(&words[..4], ["参见https://example", ".org/segment/", "segment/", "segment/segment/"]);
        if repeat == 7 {
            assert_eq!(&words[4..], ["segment/segment/", "segment/end的说", "明"]);
        }
        for (i, line) in lines.iter().enumerate() {
            assert_eq!(line["cjkComposed"], true);
            assert!(line["bbox"]["width"].as_f64().unwrap() <= f64::from(widths[i.min(widths.len() - 1)]) + 1e-8);
        }
    }
}

#[test]
fn the_fallback_word_breaker_keeps_the_requested_japanese_policy() {
    let host = &mut Host::default();
    json(host, json!({"op":"font","family":"Test"}), FACE);
    let text = "The word ちょっと means a little, and the word ちょっと待って means wait a moment, please; both are common in speech.";
    for (level, second, third) in [("ja-very-strict", "word", "ちょっ"), ("ja-strict", "word ち", "ょっと")] {
        let response = json(
            host,
            json!({
                "op":"measureParagraph","font":{"families":["Test"],"px":16},"spans":[{"text":text}],
                "widths":[56],"lineHeight":22,"options":{"textAlign":"justify","optimal":true,"cjkLineBreak":level}
            }),
            &[],
        );
        let lines = &response["lines"];
        assert_eq!(lines[1]["text"], second);
        assert_eq!(lines[2]["text"], third);
    }
}

#[test]
fn silent_soft_hyphens_leave_tracking_and_kerning_intact() {
    let host = &mut Host::default();
    let garamond = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    json(host, json!({"op":"font","family":"Test"}), garamond);
    for (text, tracking, expected) in
        [("\u{ad}Alice", 1., 36.264), ("Alice\u{ad}", -0.5, 28.764), ("“\u{ad}Alice”", 0., 42.56)]
    {
        let response = json(
            host,
            json!({
                "op":"measureParagraph","font":{"families":["Test"],"px":16},"spans":[{"text":text}],
                "widths":[120],"lineHeight":22,"options":{"textAlign":"left","letterSpacingPx":tracking}
            }),
            &[],
        );
        let line = &response["lines"][0];
        assert_eq!(line["text"], text.replace('\u{ad}', ""));
        assert!((line["bbox"]["width"].as_f64().unwrap() - expected).abs() < 1e-7, "{line}");
    }
}
