//! The Markdown of the text panels of a comic: edits, positions and outputs.
#![cfg(feature = "raster")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::{Edit, Format, Snapshot};
use serde_json::{Value, json};

const TEXT: &str = "The storm came in from the west before noon and nobody on the quay had seen the glass fall so far.";

fn config() -> Value {
    json!({"calloutStyles": [{"id": "card", "backgroundEnabled": true, "background": {"hex": "#ddeeff", "model": "hex"},
        "borderRadius": {"value": 2, "unit": "pt"}}]})
}
fn page(attrs: &str) -> String {
    format!(
        "Before.\n\n:::page{{split=\"45~55 | *\"}}\n::panel{{text}}\n{TEXT}\n\nIt was *late*.\n\
         ::panel{{text{attrs}}}\n- A list.\n- Two.\n:::\n\nAfter the comic.\n"
    )
}
fn strip() -> String {
    format!(
        "Before.\n\n:::strip{{split=\"* | *\" height=60mm}}\n::panel{{text box=card}}\n{TEXT}\n::panel\nAna: Hi.\n:::\n\nAfter the strip.\n"
    )
}
fn view(text: &str) -> Snapshot {
    pages::view(text, config(), &[])
}
fn words(view: &Snapshot, index: usize) -> String {
    let page = view.page(index).unwrap();
    let lines = page.fragments.iter().flat_map(|f| f.lines.iter());
    lines.map(|l| l.text().to_string()).collect::<Vec<_>>().join(" ")
}
fn member(bytes: &[u8], name: &str) -> String {
    let list = unzip(bytes, 0).unwrap();
    let found = list.into_iter().find(|m| m.name == name.as_bytes()).unwrap_or_else(|| panic!("no {name}"));
    String::from_utf8(found.data).unwrap()
}

#[test]
fn edits_in_and_around_the_panels_match_a_fresh_book() {
    for text in [page(" valign=bottom"), page(" box=card"), strip()] {
        for (old, new) in [
            ("noon", "night"),
            ("Before", "Long before this"),
            ("After", "And after"),
            ("far.", "far, and then nobody spoke about it again until the lamps were lit along the whole of the quay."),
        ] {
            let mut session = pages::engine().session(pages::document(&text, config(), &[])).unwrap();
            let before = session.compose().unwrap();
            let at = text.find(old).unwrap();
            let after = session.edit(Edit::new(&before, 0, at..at + old.len(), new)).unwrap().snapshot;
            let fresh = pages::engine().compose(after.document()).unwrap();
            assert_eq!(fresh.page_count(), after.page_count(), "{old}");
            for (a, b) in fresh.pages().zip(after.pages()) {
                assert!(a == b, "{old} on page {} of {text}", a.index);
            }
        }
    }
}

#[test]
fn a_point_in_a_panel_has_the_position_of_its_words() {
    let text = page("");
    let view = view(&text);
    let sheet = view.page(1).unwrap();
    let f = sheet.fragments.iter().find(|f| f.lines.iter().any(|l| l.text().starts_with("The storm"))).unwrap();
    let point = f.transform.apply(f.lines[0].bounds.center());
    let hit = view.hit_test(1, point).unwrap();
    assert_eq!(hit.block, f.block);
    let at = view.caret_at(1, point).unwrap().position().byte;
    let from = text.find("The storm").unwrap();
    assert!((from..from + TEXT.len()).contains(&at));
}

#[test]
fn every_output_has_the_text_of_the_panels_once() {
    for (text, index) in [(page(""), 1), (strip(), 0)] {
        let view = view(&text);
        assert!((0..view.page_count()).any(|n| words(&view, n).contains("The storm")), "{index}");
        let once = |name: &str, out: &str| assert_eq!(out.matches("storm").count(), 1, "{name} of {text}");
        let html = view.export(Format::Html).unwrap();
        // The names of the drawn lines are hidden from readers.
        once("html", &String::from_utf8(html.bytes).unwrap().replace("aria-label=\"The storm", ""));
        let epub = view.export(Format::Epub).unwrap();
        once("epub", &member(&epub.bytes, "OEBPS/text/chapter-001.xhtml"));
        let braille = String::from_utf8(view.export(Format::Brf).unwrap().bytes).unwrap();
        assert_eq!(braille.to_lowercase().matches("storm").count(), 1, "{braille}");
        for format in [Format::Docx, Format::DocxSemantic, Format::DocxFacsimile] {
            once(&format!("{format:?}"), &member(&view.export(format).unwrap().bytes, "word/document.xml"));
        }
        let boxed = usize::from(text.contains("box="));
        let drawn = member(&view.export(Format::DocxFacsimile).unwrap().bytes, "word/document.xml");
        assert_eq!(drawn.matches(r#"<a:srgbClr val="DDEEFF""#).count(), boxed);
        let list = unzip(&view.export(Format::Idml).unwrap().bytes, 0).unwrap();
        let stories = list.iter().filter(|m| m.name.starts_with(b"Stories/"));
        let all: String = stories.map(|m| String::from_utf8_lossy(&m.data).into_owned()).collect();
        once("idml", &all);
    }
}

/// A split that leaves cells without room is a slip of the author, and the
/// rest of the book is still laid out.
#[test]
fn a_panel_without_room_is_reported_and_the_others_are_lettered() {
    let text = "Before.\n\n:::page{split=\"0 / *\"}\n::panel\nana: Nobody can read this.\n::panel\nana: Hello.\n:::\n";
    let v = view(text);
    let kinds: Vec<_> = v.findings().iter().map(|f| f.kind().to_string()).collect();
    assert_eq!(kinds.iter().filter(|k| *k == "comicBalloonOverflow").count(), 1, "{kinds:?}");
    let page = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    assert!(page.contains("Hello."));
    // Values out of range do not stop the book, as in 1.x.
    for comics in [
        json!({"lettering": {"inset": {"value": -2, "unit": "mm"}}}),
        json!({"balloonStyles": [{"id": "speech", "aspect": 0}]}),
        json!({"balloonStyles": [{"id": "speech", "roundness": 0}]}),
        json!({"balloonStyles": [{"id": "speech", "padding": {"value": -1, "unit": "mm"}}]}),
        json!({"balloonStyles": [{"id": "speech", "tailWidth": {"value": -1, "unit": "mm"}}]}),
        json!({"balloonStyles": [{"id": "speech", "strokeWidth": {"value": -1, "unit": "mm"}}]}),
        json!({"lettering": {"fontSize": {"value": 0, "unit": "pt"}}}),
    ] {
        let v = pages::view(text, json!({"comics": comics}), &[]);
        assert_eq!(v.page_count(), 2, "{comics}");
    }
}

/// A strip across the page goes to the foot of the last one, and the text
/// above it is shared out between the columns.
#[test]
fn the_text_over_a_wide_strip_is_level() {
    let text = format!(
        "{0} {0}\n\n:::strip{{split=\"* | *\" span=page placement=top height=30mm}}\n::panel\nana: Hi.\n::panel\nana: Bye.\n:::\n\n{TEXT}\n",
        [TEXT; 6].join(" ")
    );
    let size = |cm: u32| json!({"value": cm, "unit": "cm"});
    let config = json!({"page": {"width": size(14), "height": size(20)}, "layout": {"layoutType": "double"}});
    let v = pages::view(&text, config, &[]);
    assert_eq!(v.page_count(), 1);
    let page = v.page(0).unwrap();
    let lines =
        |column: usize| page.fragments.iter().filter(|f| f.column == column).map(|f| f.lines.len()).sum::<usize>();
    assert!(lines(1) > 0 && lines(0).abs_diff(lines(1)) <= 1, "{} {}", lines(0), lines(1));
}

#[test]
fn invalid_units_stop_lettering_and_name_the_bad_unit() {
    let source = ":::page{split=\"* / *\"}\n::panel\nana: Hello.\n::panel\nana: Bye.\n:::\n";
    for style in [
        json!({"lettering":{"fontSize":{"value":12,"unit":"wrongUnit"}}}),
        json!({"balloonStyles":[{"id":"speech","padding":{"value":12,"unit":"wrongUnit"}}]}),
    ] {
        let doc = pages::document(source, json!({"comics":style}), &[]);
        let error = pages::engine().compose(&doc).expect_err("Invalid comic length");
        assert!(error.to_string().contains("wrongUnit"), "{error}");
    }
}

/// Even a positive share can be smaller than its gutters.
#[test]
fn a_gutter_that_consumes_a_panel_does_not_send_its_text_to_the_corner() {
    let source = ":::page{split=\"1 / 2 / 3\" gutter=30mm}\n::panel\nana: Lost.\n::panel\nana: Middle.\n::panel\nana: Last.\n:::\n";
    let v = view(source);
    let kinds: Vec<_> = v.findings().iter().map(|f| f.kind().to_string()).collect();
    let html = String::from_utf8(v.export(Format::Html).unwrap().bytes).unwrap();
    assert!(kinds.iter().any(|k| k == "comicBalloonOverflow"), "{kinds:?}");
    assert!(!html.contains("Lost.") && html.contains("Last."));
}
