//! Notes folded into a line, title marks, spread headings and the small
//! rules of a line's width.
use postext_engine::{Chapter, Document, Engine, Line, Snapshot};
use serde_json::{Value, json};
use std::sync::Arc;

const SERIF: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const SANS: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-600.ttf");

fn px(value: f64) -> Value {
    json!({"unit":"px","value":value})
}

fn view(markdown: &str, locale: &str, width: f64, config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", SERIF).unwrap();
    engine.register_font("Open Sans", SANS).unwrap();
    let side = px(50.);
    let mut settings = json!({
        "locale": locale,
        "page": {"width":px(width + 100.),"height":px(1000.),"dpi":150,
            "margins":{"top":side,"bottom":side,"left":side,"right":side}},
        "layout": {"layoutType":"single"},
        "headings": {"fontFamily":"Open Sans","fontWeight":600},
        "bodyText": {"fontFamily":"EB Garamond","fontSize":px(20.),"lineHeight":px(40.),"textAlign":"justify",
            "firstLineIndent":px(0.)},
    });
    for (part, values) in config.as_object().unwrap() {
        match values.as_object() {
            Some(values) => {
                for (key, value) in values {
                    settings[part][key] = value.clone();
                }
            }
            None => settings[part] = values.clone(),
        }
    }
    let chapter = Chapter::new("source.md", "", markdown);
    engine.compose(&Document::book("Book", locale, vec![chapter], settings).unwrap()).unwrap()
}

fn lines(view: &Snapshot) -> Vec<Arc<Line>> {
    view.page(0).unwrap().lines().map(|(_, l)| l.line.clone()).collect()
}

#[test]
fn a_folded_note_takes_the_width_of_half_its_letters() {
    let plain = lines(&view("天地。", "zh", 600., json!({})));
    let noted = lines(&view("天:warichu[玄黃宇宙洪荒]地。", "zh", 600., json!({})));
    assert_eq!((plain.len(), noted.len()), (1, 1));
    // Three letters stand on the line. Six of half the size, in two rows of
    // three, add half that width.
    assert!((noted[0].advance - plain[0].advance * 1.5).abs() < 0.01, "{} {}", noted[0].advance, plain[0].advance);
    assert!(noted[0].runs.iter().any(|r| r.size == 10.));
    assert!(noted[0].text.contains("玄黃宇宙洪荒"));
}

#[test]
fn a_long_note_continues_on_the_next_line() {
    let note = "玄黃宇宙洪荒日月盈昃辰宿列張寒來暑往秋收冬藏閏餘成歲律呂調陽";
    let set = lines(&view(&format!("天地:warichu[{note}]終。"), "zh", 50., json!({})));
    assert!(set.len() > 2);
    let small = |l: &Line| l.runs.iter().any(|r| r.size == 10.);
    assert!(small(&set[0]) && small(&set[1]));
    assert!(set.iter().all(|l| l.advance <= 50.6));
    let whole: String = set.iter().map(|l| l.text.as_ref()).collect();
    assert_eq!(whole.matches('玄').count() + whole.matches('陽').count(), 2);
}

#[test]
fn a_marker_beside_the_line_takes_no_room() {
    let text = "A cited word[^a] in a line.\n\n[^a]: The note.\n";
    let bare = lines(&view("A cited word in a line.", "en", 600., json!({})));
    let side = lines(&view(text, "en", 600., json!({"footnotes":{"markerPosition":"side"}})));
    let inline = lines(&view(text, "en", 600., json!({})));
    assert!((side[0].advance - bare[0].advance).abs() < 0.01);
    assert!(inline[0].advance > bare[0].advance + 1.);
}

#[test]
fn a_short_heading_spreads_to_its_number_of_characters() {
    let heading = |text: &str, count: u32| {
        let level = json!([{"level":1,"jidori":count,"fontSize":px(30.)}]);
        lines(&view(&format!("# {text}"), "en", 600., json!({"headings":{"levels":level}})))[0].clone()
    };
    let line = heading("Verse", 8);
    // The gap after the last letter is outside the eight characters.
    assert!((line.advance - 240. - line.letter_spacing.max(line.tracking)).abs() < 1., "{}", line.advance);
    let long = "A title wider than two characters";
    assert_eq!(heading(long, 2).advance, heading(long, 0).advance);
}

#[test]
fn the_hyphen_replaces_the_dot_of_a_divided_geminate() {
    let words = "intel·ligència col·lectiva il·lustra novel·la aquarel·les paral·leles síl·labes pel·lícula ";
    let mut divided = 0;
    for width in [130., 150., 170., 190., 210.] {
        let config = json!({"bodyText":{"hyphenation":{"enabled":true,"locale":"ca"}}});
        for line in lines(&view(&words.repeat(3), "ca", width, config)) {
            assert!(!line.text.ends_with("·-") && !line.text.ends_with('·'), "{}", line.text);
            divided += usize::from(line.text.ends_with("l-"));
        }
    }
    assert!(divided > 0);
}

#[test]
fn a_box_at_the_edge_of_a_line_has_no_gap_outside() {
    let styles = |gap: f64| json!({"chipStyles":[{"id":"k","backgroundEnabled":false,"gap":px(gap)}]});
    let text = ":chip[one]{style=k} word :chip[two]{style=k}";
    let width = |gap: f64| lines(&view(text, "en", 600., styles(gap)))[0].advance;
    let space = 20. * 0.25;
    let (tight, wide) = (width(0.), width(30.));
    // Only the two spaces between boxes and word are widened.
    assert!(wide - tight <= 2. * 30. + 0.01 && wide - tight >= 2. * (30. - 2. * space), "{tight} {wide}");
}

#[test]
fn a_narrow_space_the_face_lacks_keeps_the_face() {
    let set = lines(&view("12\u{202f}500\u{202f}km", "fr", 600., json!({})));
    assert_eq!(set[0].missing_glyphs(), 0);
    let font = set[0].runs[0].font;
    assert!(set[0].runs.iter().all(|r| r.font == font));
}

#[test]
fn a_quotation_mark_after_a_tab_keeps_its_kerning() {
    let stops = json!({"bodyText":{"tabStops":[{"position":px(60.)}],"textAlign":"left"}});
    let set = lines(&view("a:tab “To”—", "en", 600., stops));
    let alone = lines(&view("“To”—", "en", 600., json!({"bodyText":{"textAlign":"left"}})));
    assert!((set[0].advance - 60. - alone[0].advance).abs() < 0.01, "{} {}", set[0].advance, alone[0].advance);
}

#[test]
fn a_greedy_line_fits_whole_words_and_keeps_no_space_at_its_end() {
    let words = "la intel·ligència dels col·legis il·lustra la novel·la excel·lent ";
    for width in [150., 180., 210., 240.] {
        let body = json!({"optimalLineBreaking":false,"hyphenation":{"enabled":true,"locale":"ca"}});
        let set = lines(&view(&words.repeat(4), "ca", width, json!({"bodyText":body})));
        assert!(set.iter().all(|l| !l.text.ends_with(' ')));
    }
}

#[test]
fn a_note_folds_in_a_line_of_any_script() {
    let plain = lines(&view("She said here", "en", 600., json!({})));
    let noted = lines(&view("She said :warichu[a small note] here", "en", 600., json!({})));
    assert_eq!((plain.len(), noted.len()), (1, 1));
    assert!(noted[0].runs.iter().any(|r| r.size == 10.));
    assert!(noted[0].advance < plain[0].advance * 1.6, "{} {}", noted[0].advance, plain[0].advance);
    // The author's own attributes with the same names mean nothing.
    let own = lines(&view("She :underline[said]{warichu=1 book=2 kunten=3} here", "en", 600., json!({})));
    assert!(own[0].runs.iter().all(|r| r.size == 20.));
    assert_eq!(own[0].text.as_ref(), "She said here");
}

#[test]
fn formulas_and_calls_stay_inside_their_title() {
    let brackets = json!({"cjk":{"bookTitleMark":"brackets","warichu":{"open":"［","close":"］"}}});
    let view = view("天:book[地$x$黃:warichu[甲$y$乙]]。", "zh", 600., brackets);
    let text = lines(&view)[0].text.to_string();
    assert_eq!(text.matches('《').count(), 1, "{text}");
    assert_eq!(text.matches('［').count(), 1, "{text}");
    assert!(text.ends_with("］》。"), "{text}");
}

#[test]
fn a_contents_row_keeps_the_brackets_of_a_title() {
    let view = view(":::toc\n:::\n\n# 天:book[地:book[玄]]黃", "zh", 600., json!({"cjk":{"bookTitleMark":"brackets"}}));
    let rows: Vec<_> = lines(&view).iter().map(|l| l.text.to_string()).collect();
    assert!(rows.iter().any(|r| r.starts_with("天《地〈玄〉》黃 ")), "{rows:?}");
}

#[test]
fn a_reading_keeps_its_width_over_a_spread_heading() {
    let set = |title: &str| {
        let config = json!({"headings":{"levels":[{"level":2,"jidori":8}]}, "layout":{"writingMode":"vertical-rl"}});
        lines(&view(title, "zh", 600., config))[0].advance
    };
    let (plain, read) = (set("## 天地玄"), set("## 天:ruby[地]{rt=ab}玄"));
    assert!((plain - read).abs() < 0.01, "{plain} {read}");
}

#[test]
fn settings_that_mean_nothing_do_not_stop_a_document() {
    let bad = json!({"cjk":{"kunten":{"fontSize":px(0.)},"bookTitleBrackets":[],"bookTitleMark":"stars","ruby":null}});
    let view = view(":book[天]:kunten[地]{kaeri=レ}:ruby[玄]{rt=ab}", "ja", 600., bad);
    assert!(lines(&view)[0].text.starts_with("『天』地"), "{}", lines(&view)[0].text);
}

#[test]
fn a_circled_number_set_as_western_text_keeps_the_rules_of_the_paragraph() {
    let set = |numbers: &str| lines(&view("天①②地", "zh", 600., json!({"cjk":{"circledNumbers":numbers}}))).remove(0);
    let gaps = |l: &Line| l.runs.iter().filter(|r| r.text.is_empty() && r.advance > 0.).count();
    let (own, western) = (set("cjk"), set("western"));
    assert_eq!((gaps(&own), gaps(&western)), (0, 2), "{} {}", own.advance, western.advance);
}

#[test]
fn the_space_beside_western_words_has_its_unit() {
    let set = |space: Value| lines(&view("天ab地", "zh", 600., json!({"cjk":{"latinSpacing":space}})))[0].advance;
    let none = set(json!({"value":0,"unit":"em"}));
    assert!((set(json!({"value":0.5,"unit":"em"})) - none - 20.).abs() < 0.01);
    // A point is 1/72 of an inch of 150 pixels.
    assert!((set(json!({"value":3.6,"unit":"pt"})) - none - 15.).abs() < 0.01);
}

#[test]
fn the_parts_of_a_call_beside_a_vertical_line_follow_each_other() {
    let config = json!({"layout":{"writingMode":"vertical-rl","layoutType":"single"},
        "footnotes":{"markerPosition":"side","markerTemplate":"（{n}）"}});
    let book = view("天地。[^a]\n\n[^a]: 玄黃。", "ja", 600., config);
    let line = lines(&book).into_iter().find(|l| l.text.contains('（')).unwrap();
    let call: Vec<_> = line.runs.iter().filter(|r| r.size < 15. && !r.text.is_empty()).collect();
    assert!(call.len() > 1, "{:?}", line.text);
    for pair in call.windows(2) {
        assert!((pair[0].start + pair[0].advance - pair[1].start).abs() < 0.01, "{pair:?}");
    }
    // They end where the text before them does.
    let last = call[call.len() - 1];
    assert!((last.start + last.advance - 60.).abs() < 0.01 || (last.start + last.advance - 50.).abs() < 0.01);
}

#[test]
fn the_title_of_a_label_is_inside_its_box_in_a_book_read_from_the_right() {
    let config = json!({"calloutStyles":[{"id":"tag","width":"auto","title":"كلمة"}]});
    let book = view(":::callout{style=tag}\nنص\n:::", "ar", 600., config);
    let page = book.page(0).unwrap();
    for (_, l) in page.lines() {
        assert!(l.bounds.x >= 49. && l.bounds.right() <= 651., "{:?} {:?}", l.line.text, l.bounds);
    }
}
