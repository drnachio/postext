//! What a frame does with the kinds of content that have rules of their own:
//! listings and boxes that go on in a frame of another width, breaks of the
//! author, asked room, and frames that run the other way.
use postext_engine::{Chapter, Document, Edit, Engine, Snapshot};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");

fn engine() -> Engine {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond-400.ttf"), ("Open Sans", "OpenSans-400.ttf")] {
        engine.register_font(family, std::fs::read(format!("{FONTS}{file}")).unwrap()).unwrap();
    }
    engine
}
fn px(n: usize) -> Value {
    json!({"value":n,"unit":"px"})
}
fn page(body: &str) -> String {
    format!("::::page{{template=p}}\n:::frame{{slot=a}}\n{body}\n:::\n::::\n")
}
fn book(body: &str, frames: Value) -> Document {
    Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("one.md", "", page(body))],
        json!({
            "pageTemplates":[{"id":"p","frames":frames}],"layout":{"layoutType":"single"},
            "calloutStyles":[{"id":"plain","keepTogether":false}],"codeStyle":{"fontFamily":"Open Sans"},
            "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32),"lineHeight":px(40),
            "hyphenation":{"enabled":false},"firstLineIndent":px(0),"textAlign":"left"}
        }),
    )
    .unwrap()
}
/// A narrow frame whose story goes on in a wider one below it.
fn pair(depth: usize) -> Value {
    json!([
        {"name":"a","width":px(500),"height":px(depth),"next":"b"},
        {"name":"b","width":px(800),"height":px(1000),
         "placement":{"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50),"y":px(700)}}}
    ])
}
fn lines(view: &Snapshot, page: usize, frame: &str) -> Vec<String> {
    let Some(p) = view.page(page) else { return vec![] };
    let Some(f) = p.composed.as_ref().and_then(|c| c.frame(frame)) else { return vec![] };
    p.fragments[f.fragments.clone()].iter().flat_map(|f| f.lines.iter()).map(|l| l.text().trim().to_string()).collect()
}
/// An edit has to give the pages of a fresh composition.
fn edited(body: &str, frames: Value, from: &str, to: &str) {
    let engine = engine();
    let mut session = engine.session(book(body, frames)).unwrap();
    let first = session.compose().unwrap();
    let at = page(body).find(from).unwrap();
    let next = session.edit(Edit::new(&first, 0, at..at + from.len(), to)).unwrap().snapshot;
    let fresh = engine.compose(next.document()).unwrap();
    assert!(fresh.pages().eq(next.pages()));
    assert_eq!(fresh.diagnostics(), next.diagnostics());
}

#[test]
fn a_listing_goes_on_in_a_wider_frame() {
    let code = (0..14).map(|n| format!("row {n}")).collect::<Vec<_>>();
    let body = format!("```\n{}\n```", code.join("\n"));
    let view = engine().compose(&book(&body, pair(360))).unwrap();
    let (first, second) = (lines(&view, 0, "a"), lines(&view, 0, "b"));
    assert!(first.len() > 2 && second.len() > 2, "{} and {} lines", first.len(), second.len());
    assert_eq!([first, second].concat(), code);
    edited(&body, pair(360), "row 9", "row 9 and more");
}

#[test]
fn a_box_is_broken_again_at_the_width_it_goes_on_in() {
    let words = (0..160).map(|n| format!("w{n}")).collect::<Vec<_>>();
    let body = format!(
        ":::callout{{type=plain}}\n{}\n:::",
        words.chunks(20).map(|w| w.join(" ")).collect::<Vec<_>>().join("\n\n")
    );
    let view = engine().compose(&book(&body, pair(300))).unwrap();
    let (first, second) = (lines(&view, 0, "a"), lines(&view, 0, "b"));
    assert!(first.len() > 1 && second.len() > 1);
    assert!(second[0].len() > first[0].len());
    let all = [first, second].concat().join(" ");
    assert_eq!(all.split_whitespace().collect::<Vec<_>>(), words);
    edited(&body, pair(300), "w50", "changed");
}

#[test]
fn a_column_break_ends_a_frame_and_a_page_break_does_not() {
    let frame =
        json!([{"name":"a","width":px(500),"height":px(600),"overflow":{"continueIn":"next-page","mark":false}}]);
    let engine = engine();
    let of = |fence: &str| engine.compose(&book(&format!("One.\n\n:::{fence}\n\nTwo."), frame.clone())).unwrap();
    let view = of("columnbreak");
    assert_eq!((lines(&view, 0, "a"), lines(&view, 1, "a")), (vec!["One.".to_string()], vec!["Two.".to_string()]));
    let view = of("pagebreak");
    assert_eq!(lines(&view, 0, "a"), ["One.", "Two."]);
    assert!(lines(&view, 1, "a").is_empty());
}

#[test]
fn room_asked_for_at_the_foot_of_a_column_is_dropped() {
    let frame = json!([{"name":"a","width":px(900),"columns":2,"columnGap":px(20)}]);
    let view = engine().compose(&book("One.\n\n:::space{lines=2}\n\nTwo.", frame)).unwrap();
    let page = view.page(0).unwrap();
    let frame = page.composed.as_ref().unwrap().frame("a").unwrap();
    assert_eq!(frame.overflow, 0.);
    assert!((frame.rect.height - 40.).abs() < 1e-6, "{}", frame.rect.height);
}

#[test]
fn a_box_in_a_vertical_frame_is_measured_in_columns() {
    let frame = json!([{"name":"a","width":px(600),"height":px(500),"writingMode":"vertical-rl"}]);
    let body = "Outside.\n\n:::callout{type=plain}\nA note with some words in it.\n:::";
    let view = engine().compose(&book(body, frame.clone())).unwrap();
    let page = view.page(0).unwrap();
    let area = page.composed.as_ref().unwrap().frame("a").unwrap().rect;
    let mut seen = 0;
    for (fragment, line) in page.lines() {
        assert!(line.line.writing.vertical());
        let ink = fragment.transform.bounds(line.bounds);
        assert!(ink.x >= area.x - 1. && ink.right() <= area.right() + 1., "{ink:?} out of {area:?}");
        seen += 1;
    }
    assert!(seen > 1);
    edited(body, frame, "some words", "a few more words than before");
}

#[test]
fn verse_is_set_again_at_the_width_it_goes_on_in() {
    let frames = json!([
        {"name":"a","width":px(800),"height":px(130),"next":"b"},
        {"name":"b","width":px(400),"height":px(1000),
         "placement":{"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50),"y":px(700)}}}
    ]);
    let stanza = "Whose woods these are I think I know so well.\nHis house is in the village though by far.";
    for around in ["{}", ":::callout{type=plain}\n{}\n:::"] {
        let body = around.replace("{}", &format!(":::verse\n{}\n:::", [stanza; 3].join("\n\n")));
        let view = engine().compose(&book(&body, frames.clone())).unwrap();
        let (first, second) = (lines(&view, 0, "a"), lines(&view, 0, "b"));
        assert_eq!(first[0], "Whose woods these are I think I know so well.");
        assert!(second.len() > 6 - first.len(), "{second:?}");
        let page = view.page(0).unwrap();
        let area = page.composed.as_ref().unwrap().frame("b").unwrap().rect;
        for (fragment, line) in page.lines() {
            let ink = fragment.transform.bounds(line.bounds);
            assert!(ink.y < area.y || ink.right() <= area.right() + 1., "{ink:?} out of {area:?}");
        }
        edited(&body, frames.clone(), "though by far", "though so far from here");
    }
}

#[test]
fn a_box_gives_the_line_that_the_text_after_it_needs() {
    // The last paragraph is one line here, too few for the next frame.
    let quotes = "> w1 w2 w3 w4 w5 w6 w7 w8 w9 w10 w11 w12 w13 w14 w15 w16 w17 w18\n\n".repeat(2);
    let body = format!(":::callout{{type=plain}}\n{quotes}:::\n\nThe last words.");
    let view = engine().compose(&book(&body, pair(200))).unwrap();
    let (first, second) = (lines(&view, 0, "a"), lines(&view, 0, "b"));
    assert!(!first.is_empty(), "{second:?}");
    assert_eq!(second.last().unwrap(), "The last words.");
    edited(&body, pair(200), "The last", "The very last");
}

#[test]
fn a_frame_as_tall_as_its_text_ends_at_the_break_of_the_author() {
    let mut frames = pair(0);
    frames[0]["height"] = "auto".into();
    let view = engine().compose(&book("One.\n\n:::columnbreak\n\nTwo.\n\nThree.", frames)).unwrap();
    let height = |k| view.page(0).unwrap().composed.as_ref().unwrap().frame(k).unwrap().rect.height;
    assert_eq!((lines(&view, 0, "a"), lines(&view, 0, "b").len()), (vec!["One.".to_string()], 2));
    assert!((height("a") - 40.).abs() < 1e-6, "{}", height("a"));
}

#[test]
fn room_asked_for_at_the_head_of_a_frame_is_dropped() {
    let view = engine().compose(&book(":::space{lines=2}\n\nOne.\n\nTwo.", json!([{"name":"a","width":px(500)}])));
    let view = view.unwrap();
    let height = view.page(0).unwrap().composed.as_ref().unwrap().frame("a").unwrap().rect.height;
    assert!((height - 80.).abs() < 1e-6, "{height}");
}
