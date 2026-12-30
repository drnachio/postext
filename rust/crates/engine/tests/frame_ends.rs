//! Where a frame ends, what it is given when it draws nothing, and what a
//! vertical frame tells of its fonts.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, OpenOptions, Snapshot};
use serde_json::{Value, json};

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-cli/fonts/");

fn px(n: f64) -> Value {
    json!({"value":n,"unit":"px"})
}
fn text(body: &str) -> String {
    format!("::::page{{template=p}}\n:::frame{{slot=a}}\n{body}\n:::\n::::\n")
}
fn compose(body: &str, frames: Value) -> Snapshot {
    let mut engine = Engine::new();
    for (family, file) in [("EB Garamond", "EBGaramond-400.ttf"), ("Open Sans", "OpenSans-400.ttf")] {
        engine.register_font(family, std::fs::read(format!("{FONTS}{file}")).unwrap()).unwrap();
    }
    let config = json!({
        "pageTemplates":[{"id":"p","frames":frames}],"layout":{"layoutType":"single"},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(32.),"lineHeight":px(40.),
        "hyphenation":{"enabled":false},"firstLineIndent":px(0.),"textAlign":"left"}
    });
    let manifest = json!({"id":"ends","name":"Ends","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "config":config,"chapters":[{"file":"one.md","title":"One"}],
        "resources":[{"id":"art","kind":"bitmap","typeId":"figure","altText":"Art",
            "bitmap":{"fileId":"art.png","width":2000,"height":1600,"resolution":96,"format":"png"}}]});
    let chapter = Chapter::new("one.md", "One", text(body));
    engine.compose(&OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap()).unwrap()
}
/// A frame as the tree of 1.x has it.
fn frame(view: &Snapshot, page: usize) -> Value {
    view.document_tree()["pages"][page]["composed"]["frames"][0].clone()
}
fn lines(view: &Snapshot, page: usize, name: &str) -> Vec<String> {
    let page = view.page(page).unwrap();
    let frame = page.composed.as_ref().unwrap().frame(name).unwrap();
    let held = page.fragments[frame.fragments.clone()].iter().flat_map(|f| f.lines.iter());
    held.map(|l| l.text().trim().to_string()).collect()
}

#[test]
fn a_frame_without_ink_has_the_source_of_what_it_holds() {
    let one = || json!([{"name":"a","width":px(500.),"height":px(300.)}]);
    for body in [":::space{lines=2}", ":::columnbreak", "* * *"] {
        let view = compose(body, one());
        let source = &frame(&view, 0);
        let at = text(body).find(body).unwrap();
        assert_eq!((&source["sourceStart"], &source["sourceEnd"]), (&json!(at), &json!(at + body.len())), "{body}");
    }
    // The notice of what draws nothing has the page of its frame.
    let tree = compose("Word.\n\n* * *", one()).document_tree();
    let notice = tree["contentWarnings"].as_array().unwrap().iter().find(|w| w["kind"] == "gfmConverted");
    assert_eq!(notice.unwrap()["pageIndex"], 0);
}

#[test]
fn room_asked_for_at_the_end_of_a_frame_of_two_columns_is_dropped() {
    let two = json!([{"name":"a","width":px(900.),"columns":2,"columnGap":px(20.)}]);
    let height = |body: &str| frame(&compose(body, two.clone()), 0)["rect"]["height"].as_f64().unwrap();
    assert!((height("One.\n\nTwo.") - 40.).abs() < 1e-6);
    assert_eq!(height("One.\n\nTwo.\n\n:::space{lines=2}"), height("One.\n\nTwo."));
}

#[test]
fn a_story_half_a_pixel_too_deep_is_not_divided() {
    let of = |depth: f64| {
        let pair = json!([
            {"name":"a","width":px(500.),"height":px(depth),"next":"b"},
            {"name":"b","width":px(500.),"height":px(900.),
             "placement":{"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50.),"y":px(700.)}}}
        ]);
        let view = compose("One.\n\nTwo.\n\nThree.\n\nFour.", pair);
        [lines(&view, 0, "a").len(), lines(&view, 0, "b").len()]
    };
    assert_eq!([of(160.), of(159.6), of(159.4)], [[4, 0], [4, 0], [2, 2]]);
}

#[test]
fn a_page_without_text_before_it_gets_no_mark_of_continuation() {
    let sent = json!([{"name":"a","width":px(500.),"height":px(300.),
        "overflow":{"continueIn":"next-page","fromMark":"From {page}"}}]);
    for before in ["", ":::columnbreak\n\n", ":::space{lines=1}\n\n", "* * *\n\n"] {
        let view = compose(&format!("{before}::resource{{id=\"art\"}}"), sent.clone());
        let held = |page: usize| view.page(page).unwrap().composed.as_ref().unwrap().frame("a").unwrap();
        assert!(held(0).fragments.is_empty(), "{before}");
        assert!(!held(1).fragments.is_empty() && held(1).marks.is_empty(), "{before}");
    }
    let view = compose(&format!("{}::resource{{id=\"art\"}}", "Word.\n\n".repeat(4)), sent);
    assert_eq!(view.page(1).unwrap().composed.as_ref().unwrap().frame("a").unwrap().marks.len(), 1);
}

#[test]
fn a_formula_adds_no_family_to_a_vertical_frame() {
    let down = json!([{"name":"a","width":px(500.),"height":px(500.),"writingMode":"vertical-rl"}]);
    let families = |body: &str| {
        let axes = frame(&compose(body, down.clone()), 0)["centralBaselines"].clone();
        axes.as_object().unwrap().keys().cloned().collect::<Vec<_>>()
    };
    assert_eq!(families("Some words."), ["EB Garamond"]);
    assert_eq!(families("Some words $a^2 + b^2$ here."), ["EB Garamond"]);
}
