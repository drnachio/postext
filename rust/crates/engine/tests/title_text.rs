//! Longer texts of a title design: a dropped letter, even lines, indents
//! and a text turned on its side.
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, px, view};
use postext_engine::{
    PlacedLine, Snapshot,
    paint::{Command, Owner},
};
use serde_json::{Value, json};

fn titled(own: Value, text: &str) -> Snapshot {
    let mut element = json!({"id":"lead","kind":"text","content":"{attr.lead}","fontFamily":"EB Garamond","fontWeight":400,
        "fontSize":px(18.),"lineHeight":1.3,"align":"left","overflow":"wrap",
        "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":px(300.)}}});
    for (key, value) in own.as_object().unwrap() {
        element[key] = value.clone();
    }
    let level = json!({"level":1,"advancedDesign":{"enabled":true,"slot":{"elements":[element]}}});
    view(
        &format!("# Bees {{lead=\"{text}\"}}\n\nAfter."),
        json!({"headings":{"fontFamily":"Open Sans","fontWeight":600,"levels":[level]}}),
        &[],
    )
}
fn rows(v: &Snapshot) -> Vec<PlacedLine> {
    let page = v.page(0).unwrap();
    page.fragments[page.heading_bands[0].fragment].lines.to_vec()
}

#[test]
fn a_dropped_letter_stands_beside_the_lines_it_spans() {
    let lines = rows(&titled(json!({"dropCap":{"lines":3}}), STORY));
    let (cap, text) = lines.split_first().unwrap();
    assert_eq!(cap.text(), "T");
    assert!(text[0].text().starts_with("he bees"));
    let left = |i: usize| text[i].origin().x;
    assert!(left(0) > cap.bounds.x + 10. && (left(0) - left(2)).abs() < 1e-6);
    assert!(left(3) < left(0) - 10.);
    // It stands on the baseline of the last line it spans.
    assert!((cap.baseline() - text[2].baseline()).abs() < 1e-6);
}

#[test]
fn even_lines_fill_the_measure_but_the_last_does_not() {
    let lines = rows(&titled(json!({"align":"justify"}), STORY));
    let (last, full) = lines.split_last().unwrap();
    assert!(full.iter().all(|l| (l.line.advance - 300.).abs() < 0.01), "{:?}", full[0].line.advance);
    assert!(last.line.advance < 299.);
}

#[test]
fn a_turned_text_runs_down_the_page() {
    let own = json!({"writingMode":"vertical-rl","placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"height":px(200.)}}});
    let lines = rows(&titled(own, "The bees leave"));
    assert!(lines[0].line.writing.vertical());
    assert!(lines[0].bounds.height > lines[0].bounds.width, "{:?}", lines[0].bounds);
}

#[test]
fn a_word_wider_than_its_measure_is_cut_on_a_row_of_its_own() {
    let words = |hyphenate: bool, text: &str| {
        let own = json!({"hyphenate":hyphenate,"fontSize":px(30.),
            "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":px(120.)}}});
        rows(&titled(own, text)).iter().map(|l| l.text().trim_end().to_owned()).collect::<Vec<_>>()
    };
    let word = "An unconstitutional act";
    let plain = words(false, word);
    assert_eq!((plain[0].as_str(), plain.concat().replace(' ', "").as_str()), ("An", "Anunconstitutionalact"));
    let divided = words(true, word);
    assert!(divided[0] == "An" && divided[1].ends_with('-'), "{divided:?}");
    // The hyphen inside a word that fits is no place to part it.
    assert_eq!(words(false, "All the to-day"), ["All the", "to-day"]);
}

#[test]
fn a_letter_told_to_span_countless_lines_and_an_endless_word_still_end() {
    let word = "bee".repeat(800);
    assert!(!rows(&titled(json!({"dropCap":{"lines":1e12}}), STORY)).is_empty());
    let lines = rows(&titled(json!({"overflow":"wrap"}), &word));
    assert_eq!(lines.iter().map(|l| l.text().trim_end_matches(['-', '\u{ad}']).len()).sum::<usize>(), word.len());
}

#[test]
fn a_text_is_cut_at_its_box_only_when_it_asks_for_that() {
    for (overflow, cuts) in [("clip", 1), ("wrap", 0)] {
        let own = json!({"overflow":overflow,"placement":{"anchor":{"to":"container","edge":"top-left"},
            "size":{"width":px(120.),"height":px(12.)}}});
        let v = titled(own, "Bees in the meadow");
        let mut found = vec![];
        v.display_list(0)
            .unwrap()
            .replay(|cmd| -> Result<(), ()> {
                if let Command::Push(group) = cmd
                    && matches!(group.owner, Owner::TextCut)
                {
                    found.push(group.clip.unwrap().height);
                }
                Ok(())
            })
            .unwrap();
        assert_eq!(found.len(), cuts, "{overflow}");
        assert!(found.iter().all(|h| (h - 12.).abs() < 0.01), "{found:?}");
    }
}

/// The rows of a text 90 pixels wide, and whether each divides its last word.
fn narrow(text: &str, hyphenate: bool) -> Vec<(String, bool)> {
    let place = json!({"anchor":{"to":"container","edge":"top-left"},"size":{"width":px(90.)}});
    let own = json!({"hyphenate": hyphenate, "placement": place});
    rows(&titled(own, text)).iter().map(|l| (l.text().to_owned(), l.line.word_divided.is_some())).collect()
}

#[test]
fn a_word_wider_than_its_title_prefers_a_written_break_to_a_dictionary_hyphen() {
    let check = |text: &str, expected: &[(&str, bool)]| {
        let expected: Vec<_> = expected.iter().map(|(t, d)| (t.to_string(), *d)).collect();
        assert_eq!(narrow(text, true), expected, "{text}");
    };
    // A written separator stays on the first row and costs no emergency cut.
    check("well-known-hyphenated-word", &[("well-known-", false), ("hyphenated-", false), ("word", false)]);
    check(
        "https://example.org/very/long/path",
        &[("https://ex-", true), ("ample.org/", false), ("very/long/", false), ("path", false)],
    );
    // A no-break space is, before any syllable.
    check(
        "Fig.\u{a0}internationalization\u{a0}33",
        &[("Fig.", false), ("internation-", true), ("alization\u{a0}33", false)],
    );
    // Without hyphens it parts between letters.
    assert!(narrow("internationalization", false).iter().all(|(t, _)| !t.contains('-')));
}

#[test]
fn a_thai_title_ends_its_lines_where_its_words_end() {
    let rows = narrow("ภาษาไทยเป็นภาษาที่มีระดับเสียงของคำแน่นอนหรือวรรณยุกต์", true);
    let words = ["ภาษา", "ไทย", "เป็น", "ที่", "มี", "ระดับ", "เสียง", "ของ", "คำ", "แน่นอน", "หรือ", "วรรณยุกต์"];
    assert!(rows.len() > 1 && rows.iter().all(|r| !r.1), "{rows:?}");
    assert!(rows.iter().all(|(t, _)| words.iter().any(|w| t.ends_with(w))), "{rows:?}");
}

#[test]
fn the_last_letter_in_a_label_has_no_tracking_after_it() {
    let title = "ATOM";
    let plain = rows(&titled(json!({"overflow":"clip"}), title))[0].line.natural;
    for tracking in [6., -2.] {
        let measure = plain + 3. * tracking;
        for extra in [0., -1.] {
            for overflow in ["clip", "ellipsis-end"] {
                let v = titled(
                    json!({"overflow":overflow,"letterSpacing":px(tracking),
                    "placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":px(measure+extra)}}}),
                    title,
                );
                let lines = rows(&v);
                let row = &lines[0];
                if overflow == "clip" {
                    assert!(
                        (row.line.natural - tracking - measure).abs() < 0.01,
                        "{} / {} / {measure}",
                        row.text(),
                        row.line.natural
                    );
                }
                let lost = !v.design_text_notices().is_empty();
                assert_eq!(lost, extra < 0., "{tracking} {extra} {overflow} {}", row.text());
                if overflow == "ellipsis-end" && lost {
                    assert!(row.text().ends_with('…'));
                } else {
                    assert_eq!(row.text(), title);
                }
            }
        }
    }
}

#[test]
fn narrow_plain_and_styled_titles_prefer_the_written_joint() {
    for inline in [false, true] {
        for hyphenate in [false, true] {
            let item = json!({"id":"t","kind":"text","content":"{titleText}","fontFamily":"EB Garamond",
                "fontSize":px(18.),"fontWeight":400,"align":"left","overflow":"wrap","hyphenate":hyphenate,
                "inlineMarks":inline,"placement":{"anchor":{"to":"container","edge":"top-left"},"size":{"width":px(59.)}}});
            let config = json!({"headings":{"levels":[{"level":1,"advancedDesign":{"enabled":true,"slot":{"elements":[item]}}}]}});
            let heading = if inline {
                "A **well-known** *state-of-the-art* red/green"
            } else {
                "A well-known state-of-the-art red/green"
            };
            let doc = view(&format!("# {heading}\n\nText."), config, &[]);
            let lines = rows(&doc);
            let text: Vec<_> = lines.iter().map(|l| l.text().trim()).collect();
            assert!(
                text.contains(&"well-") && text.contains(&"known") && text.contains(&"red/"),
                "{inline} {hyphenate}: {text:?}"
            );
            assert!(text.iter().all(|t| !t.starts_with(['-', '/'])), "{text:?}");
            assert_eq!(text.concat().replace(' ', ""), "Awell-knownstate-of-the-artred/green");
            assert!(lines.iter().all(|l| l.line.word_divided.is_none()), "{text:?}");
        }
    }
}

#[test]
fn an_emergency_cut_keeps_a_written_hyphen_off_the_left_edge() {
    // At some widths the letters before the hyphen fit exactly but
    // their hyphen does not. Leave a whole grapheme with the joint.
    for width in [58, 60, 62] {
        let own = json!({"hyphenate":false,"placement":{"anchor":{"to":"container","edge":"top-left"},
            "size":{"width":px(f64::from(width))}}});
        for word in ["meadow-brook", "meadow‐brook", "meadow/brook"] {
            let v = titled(own.clone(), word);
            let lines = rows(&v);
            let text: Vec<_> = lines.iter().map(|l| l.text().trim()).collect();
            assert!(text.iter().all(|t| !t.starts_with(['-', '‐', '/'])), "{width}: {text:?}");
            assert_eq!(text.concat(), word);
        }
    }
}
