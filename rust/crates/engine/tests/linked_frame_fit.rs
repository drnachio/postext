//! A story that goes on to another page, and whose last frame there takes
//! none of it. Its text gets smaller, and what would make it fit is offered.
//! The scales, lengths and counts are those of 1.x.
#[path = "common/pages.rs"]
mod pages;

use pages::px;
use postext_engine::Edit;
use serde_json::{Value, json};

const TEXT: &str = "::::page{template=p}\n:::frame{slot=a}\nEvening tide the river rises in the.\n\n:::space{lines=3}\n\n\
River rises in the hills and runs for many miles through a dry valley before it meets the sea at a wide mouth where \
boats wait for the evening tide the river rises in the hills and runs for many miles through a dry valley before it.\n\n\
The river.\n:::\n::::\n";

fn own(least: Option<f64>) -> Value {
    let fit = least.map_or(json!({"shrinkText":false}), |s| json!({"shrinkText":true,"minScale":s}));
    let place = json!({"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":px(50.),"y":px(600.)}});
    json!({"page":{"width":px(1200.),"height":px(1200.)},
        "bodyText":{"fontFamily":"EB Garamond","fontSize":px(24.),"lineHeight":px(40.),"fontWeight":400,
            "firstLineIndent":px(0.),"textAlign":"left","hyphenation":{"enabled":false}},
        "pageTemplates":[{"id":"p","frames":[
            {"name":"a","width":px(360.),"height":px(173.),"next":"b","fit":fit},
            {"name":"b","width":px(640.),"height":px(120.),"placement":place,"fit":fit,
                "overflow":{"continueIn":"next-page","mark":true}}]}]})
}

/// The scale and the rest of the last frame, and the changes offered.
fn last(tree: &Value) -> (f64, f64, Vec<(String, f64)>) {
    let pages = tree["pages"].as_array().unwrap();
    assert_eq!(pages.len(), 2);
    let frame = &pages[1]["composed"]["frames"][1];
    let warnings = tree["contentWarnings"].as_array().into_iter().flatten().filter(|w| w["kind"] == "frameOverflow");
    let changes = warnings.flat_map(|w| w["proposals"].as_array().unwrap()).map(|p| {
        let value = p["value"]["value"].as_f64().or(p["value"].as_f64()).unwrap();
        (p["kind"].as_str().unwrap().to_string(), value)
    });
    (frame["scale"].as_f64().unwrap(), frame["overflowPx"].as_f64().unwrap(), changes.collect())
}

#[test]
fn a_story_gets_smaller_on_the_page_it_went_on_to() {
    let engine = pages::engine();
    let at = |least| last(&engine.compose(&pages::document(TEXT, own(least), &[])).unwrap().document_tree());
    let kinds = |found: &(f64, f64, Vec<(String, f64)>)| found.2.iter().map(|c| c.0.clone()).collect::<Vec<_>>();
    let full = at(None);
    assert_eq!((full.0, full.1), (1., 240.));
    assert_eq!(kinds(&full), ["allowShrink", "raiseMax", "shortenText"]);
    assert!((full.2[0].1 - 0.7).abs() < 1e-9 && (full.2[2].1 - 412.).abs() < 1e-9, "{full:?}");
    let short = at(Some(0.9));
    assert_eq!((short.0, short.1), (0.9, 168.));
    assert_eq!(kinds(&short), ["allowShrink", "raiseMax", "shortenText"]);
    // With leave to go that far, all of it fits.
    let small = at(Some(0.6));
    assert!((small.0 - 0.7).abs() < 1e-9 && small.1 == 0. && small.2.is_empty(), "{small:?}");
}

#[test]
fn an_edit_gives_the_scale_of_a_new_composition() {
    let engine = pages::engine();
    let mut session = engine.session(pages::document(TEXT, own(Some(0.6)), &[])).unwrap();
    let mut view = session.compose().unwrap();
    for (word, put) in [("hills", "hills and the woods"), ("dry", "long and dry"), ("The river.", "")] {
        let text = view.document().chapter(0).unwrap().source.text().to_string();
        let at = text.find(word).unwrap();
        view = session.edit(Edit::new(&view, 0, at..at + word.len(), put)).unwrap().snapshot;
        let clean = engine.compose(view.document()).unwrap();
        assert!(view.page_count() == clean.page_count() && view.pages().zip(clean.pages()).all(|(a, b)| a == b));
    }
}
