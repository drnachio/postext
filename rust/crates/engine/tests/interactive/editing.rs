use super::*;

#[test]
fn editing_spaces_have_real_carets_without_widening_the_printed_line() {
    for (lang, words, family, mode) in [
        ("en", "Café", "EB Garamond", "horizontal-tb"),
        ("ar", "سلام", "Amiri", "horizontal-tb"),
        ("ja", "日本", "Noto", "vertical-rl"),
    ] {
        let config = json!({"layout":{"layoutType":"single","writingMode":mode},"bodyText":{"fontFamily":family}});
        let source = format!("{words}   ");
        let doc = Document::book("Test", lang, vec![Chapter::new("x.md", "Chapter", source.as_str())], config).unwrap();
        let print = engine().compose(&doc).unwrap();
        let edited = doc.clone().into_editing(true);
        assert_eq!(doc.manifest(), edited.manifest());
        let view = engine().compose(&edited).unwrap();
        let carets = (words.len()..=source.len())
            .map(|at| {
                let caret = view.caret(pos(at), Affinity::Downstream).unwrap();
                assert_eq!(caret.offset.utf8, at, "{lang} at {at}");
                assert_eq!(caret.offset.utf16, source[..at].encode_utf16().count());
                assert_eq!(
                    view.caret_at(caret.line.location.page, caret.center()).unwrap().position(),
                    pos(at),
                    "{lang} at {at}"
                );
                caret
            })
            .collect::<Vec<_>>();
        let row = &view.line(carets[0].line).unwrap().line;
        let spaces = row.hanging_spaces.as_ref().unwrap();
        assert_eq!(spaces.source.len(), 3);
        let before = print.caret(pos(0), Affinity::Downstream).unwrap();
        let ordinary = &print.line(before.line).unwrap().line;
        assert!(ordinary.hanging_spaces.is_none());
        assert_eq!(row.text, ordinary.text);
        assert!((row.advance - ordinary.advance).abs() < 0.001);
        assert!(spaces.advance > 0.);
        for pair in carets.windows(2) {
            let delta = pair[1].center() - pair[0].center();
            assert!((delta.x.hypot(delta.y) - spaces.advance).abs() < 0.001);
        }
        let selection = [Selection::new(pos(words.len()), pos(source.len()))];
        assert!(!view.highlights(&selection).unwrap().is_empty());
    }
}

#[test]
fn blank_paragraphs_and_the_line_after_a_forced_break_are_editable() {
    for (text, at) in [("", 0), ("\n\nTwo", 0), ("One\n\n\n\nTwo", 5), ("One\n\n", 5), ("One\\\n\nTwo", 5)] {
        let doc = Document::markdown(text).into_editing(true);
        let mut session = engine().session(doc).unwrap();
        let before = session.compose().unwrap();
        let stop = before.caret(pos(at), Affinity::Downstream).unwrap();
        assert_eq!(stop.offset.utf8, at, "{text:?}");
        let line = &before.line(stop.line).unwrap().line;
        assert!(line.text.is_empty() && line.hanging_spaces.is_some(), "{text:?}");
        let mut after = text.to_owned();
        after.insert_str(at, "Été  ");
        let edited = session.edit(Edit::new(&before, 0, at..at, "Été  ")).unwrap().snapshot;
        let fresh = engine().compose(&Document::markdown(after).into_editing(true)).unwrap();
        assert_eq!(edited.document_tree(), fresh.document_tree(), "{text:?}");
    }
}

fn editing_blocks(source: &str) -> Vec<Value> {
    let doc = Document::markdown(source).into_editing(true);
    let tree = engine().compose(&doc).unwrap().document_tree();
    assert_eq!(tree["editing"], true);
    tree["pages"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|p| p["columns"].as_array().unwrap())
        .flat_map(|c| c["blocks"].as_array().unwrap())
        .cloned()
        .collect()
}

#[test]
fn shuffled_matching_columns_have_distinct_caret_maps_even_for_identical_labels() {
    let source = "A page 👋\n\n:::exercise\nMatch.\n\n- Bee -> House  \n- Bird -> House  \n- Fox -> Den\n:::\n";
    let blocks = editing_blocks(source);
    let mut both = vec![];
    for cell in blocks.iter().filter_map(|b| b["designOverlay"]["blocks"].as_array()).flatten() {
        if cell["sourceText"] != "House  " {
            continue;
        }
        let start = cell["sourceStart"].as_u64().unwrap() as usize;
        assert_eq!(cell["sourceEnd"], start + 7);
        assert_eq!(cell["sourceMap"], json!((start..start + 7).collect::<Vec<_>>()));
        both.push(start);
    }
    both.sort_unstable();
    let expected: Vec<_> = source.match_indices("House").map(|(i, _)| source[..i].encode_utf16().count()).collect();
    assert_eq!(both, expected);
}

#[test]
fn word_banks_keep_their_own_offsets_after_shuffling_and_keep_answer_copies_detached() {
    let source = "A page 👋\n\n:::exercise{bank}\nFill in.\n\n1. Liquid [[water]].\n\n::bank[stone | wind]\n\n::bank[stone | café  ]\n:::\n";
    let blocks = editing_blocks(source);
    let bank = blocks.iter().find(|b| b["lines"][0]["hangingSpaces"]["count"] == 2).unwrap();
    let start = source[..source.find(":::").unwrap()].encode_utf16().count();
    assert_eq!(bank["sourceStart"], start);
    assert_eq!(bank["sourceEnd"], start);
    let map = bank["sourceMap"].as_array().unwrap();
    let offsets =
        |word: &str| source.match_indices(word).map(|(i, _)| source[..i].encode_utf16().count()).collect::<Vec<_>>();
    let mut authored = vec![];
    for (i, s) in bank["lines"].as_array().unwrap().iter().flat_map(|l| l["segments"].as_array().unwrap()).enumerate() {
        let chip = &s["chip"];
        if chip.is_null() {
            continue;
        }
        let label = chip["runs"][0]["text"].as_str().unwrap();
        if label == "water" {
            assert!(chip.get("sourceOffsets").is_none());
            assert_eq!(map[i], offsets("[[water")[0]);
        } else {
            assert_eq!(chip["sourceOffsets"], json!((0..label.encode_utf16().count()).collect::<Vec<_>>()));
            authored.push(map[i].as_u64().unwrap() as usize);
        }
    }
    let mut expected = offsets("stone");
    expected.extend(offsets("wind"));
    expected.extend(offsets("café"));
    expected.sort_unstable();
    authored.sort_unstable();
    assert_eq!(authored, expected);
    let end = offsets("  ]")[0];
    assert_eq!(&map[map.len() - 2..], &[json!(end), json!(end + 1)]);
}

#[test]
fn the_editing_view_distinguishes_forced_returns_from_soft_wraps_and_spaces_in_syntax() {
    for (source, map, lines) in [
        ("Hi \nNext", vec![0, 1, 2, 3, 4, 5, 6, 7], vec!["Hi  Next"]),
        ("Flow\n  lines", vec![0, 1, 2, 3, 4, 7, 8, 9, 10, 11], vec!["Flow lines"]),
        ("A  \n  B", vec![0, 1, 6], vec!["A", "B"]),
        ("One\\\n  ", vec![0, 1, 2, 3, 5, 6], vec!["One", ""]),
        ("A \\\n  \\\n  X", vec![0, 1, 2, 4, 5, 6, 8, 9, 10], vec!["A", "", "  X"]),
        ("A\\\r\n B", vec![0, 1, 4, 5], vec!["A", " B"]),
        ("A\\\\  ", vec![0, 1, 4], vec!["A", ""]),
        ("#  **a**  ", vec![2, 5, 8, 9], vec![" a"]),
        ("  ***one***    ", vec![0, 1, 5, 6, 7, 11, 12, 13, 14], vec!["  one"]),
        ("A   \\*  b", vec![0, 1, 2, 3, 5, 6, 7, 8], vec!["A   *  b"]),
    ] {
        let blocks = editing_blocks(source);
        let b = &blocks[0];
        assert_eq!(b["sourceMap"], json!(map), "{source:?}");
        let found: Vec<_> = b["lines"].as_array().unwrap().iter().map(|line| line["text"].as_str().unwrap()).collect();
        assert_eq!(found, lines, "{source:?}");
    }
}
