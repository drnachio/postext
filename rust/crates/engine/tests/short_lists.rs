//! Keeping a short list whole in the main text, with or without a lead-in.
use postext_engine::{Document, Engine};
use serde_json::{Value, json};

fn sheet(markdown: &str, rule: &str, limit: u32) -> Value {
    let mm = |v: f64| json!({"unit":"mm","value":v});
    let pt = |v: f64| json!({"unit":"pt","value":v});
    // There is room for eight lines on each page.
    let config = json!({
        "page":{"width":mm(100.),"height":mm(60.),"dpi":150,
            "margins":{"top":mm(10.),"bottom":mm(10.48),"left":mm(10.),"right":mm(10.)}},
        "layout":{"layoutType":"single"},
        "bodyText":{"fontSize":pt(10.),"lineHeight":pt(14.),"textAlign":"left","firstLineIndent":pt(0.),
            "shortListSplit":rule,"shortListMaxItems":limit},
        "unorderedLists":{"marginTop":pt(0.),"marginBottom":pt(0.)},
        "headings":{"levels":[{"level":1,"fontSize":pt(10.),"lineHeight":pt(14.),
            "marginTop":pt(0.),"marginBottom":pt(0.),"breakBefore":{"enabled":true,"parity":"any"}}]},
        "header":{"elements":[]},"footer":{"elements":[]}
    });
    let mut engine = Engine::new();
    for weight in [400, 700] {
        let file =
            format!("{}/../../../packages/postext-cli/fonts/EBGaramond-{weight}.ttf", env!("CARGO_MANIFEST_DIR"));
        engine.register_font("EB Garamond", std::fs::read(file).unwrap()).unwrap();
    }
    engine.compose(&Document::markdown(markdown).with_config(config).unwrap()).unwrap().document_tree()
}

fn items(tree: &Value, page: usize) -> Vec<&str> {
    tree["pages"][page]["columns"][0]["blocks"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|b| b["type"] == "listItem")
        .map(|b| b["lines"][0]["text"].as_str().unwrap())
        .collect()
}

fn divided(tree: &Value) -> bool {
    tree["contentWarnings"].as_array().into_iter().flatten().any(|w| w["kind"] == "shortListSplit")
}

#[test]
fn the_first_item_goes_with_its_list_when_the_next_column_can_hold_it() {
    let text = "# Title\n\nA.\n\nB.\n\nC.\n\nD.\n\nE.\n\nF.\n\n- one\n- two\n- three";
    let cut = sheet(text, "warn", 3);
    assert_eq!(items(&cut, 0), ["one"]);
    assert!(divided(&cut));
    let kept = sheet(text, "avoid", 3);
    assert!(items(&kept, 0).is_empty());
    assert_eq!(items(&kept, 1), ["one", "two", "three"]);
    assert!(!divided(&kept));
    // The tail of a longer list must not be collected into a second group.
    let longer = sheet(text, "avoid", 2);
    assert_eq!(items(&longer, 0), ["one"]);
    assert!(!divided(&longer));
}

#[test]
fn a_colon_keeps_the_room_of_the_whole_list_below_it() {
    let text = "# Title\n\nA.\n\nB.\n\nC.\n\nD.\n\nE.\n\nFor example:\n\n- one\n- two\n- three";
    let kept = sheet(text, "avoid", 3);
    assert_eq!(kept["pages"][1]["columns"][0]["blocks"][0]["lines"][0]["text"], "For example:");
    assert_eq!(items(&kept, 1), ["one", "two", "three"]);
}

#[test]
fn an_oversized_list_may_split_even_when_the_limit_is_high() {
    let text = "# Title\n\nA.\n\n- one\n- two\n- three\n- four\n- five\n- six\n- seven\n- eight\n- nine";
    let large = sheet(text, "avoid", 10);
    assert_eq!(large["pages"].as_array().unwrap().len(), 2);
    assert!(!items(&large, 0).is_empty());
    assert!(divided(&large));
}
