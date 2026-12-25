use super::*;
use serde_json::json;

#[test]
fn every_part_has_a_name_and_owns_its_settings_once() {
    let mut paths = BTreeSet::new();
    for slot in slots() {
        assert!(!OWN.split_whitespace().any(|own| slot.read(&json!({own: 1})).is_some()));
    }
    for part in DesignPart::ALL {
        assert_eq!(DesignPart::parse(part.name()), Some(*part));
    }
    for path in ["page.binding", "page.baselineGrid", "page", "bodyText.hyphenation.ladders", "header"] {
        paths.insert(DesignPart::of(path).unwrap());
    }
    assert_eq!(paths.len(), 5);
    assert_eq!(DesignPart::of("page.margins"), Some(DesignPart::Page));
    assert_eq!(DesignPart::of("locale"), None);
}

#[test]
fn fields_of_a_setting_stay_with_their_part() {
    let model = json!({"page": {"width": 1, "binding": "right", "baselineGrid": {"enabled": true}}});
    let page = Design::extract(&model, &[DesignPart::Page]);
    assert_eq!(page.config, json!({"page": {"width": 1}}));
    let book = json!({"page": {"width": 2, "height": 3, "binding": "left"}});
    assert_eq!(page.apply(&book, None), json!({"page": {"width": 1, "binding": "left"}}));
    assert_eq!(page.apply(&book, Some(&[DesignPart::Text])), book);
}

#[test]
fn named_lists_merge_and_colours_come_along() {
    let model = json!({
        "colorPalette": [{"id": "sea", "value": "#036"}, {"id": "sand", "value": "#cb8"}],
        "chipStyles": [{"id": "key", "color": {"hex": "#036", "paletteId": "sea"}}],
        "customFonts": [{"name": "Isla", "variants": []}, {"name": "Otra", "variants": []}],
        "chapterStyles": [{"id": "x", "config": {"page": {"width": 9}, "bodyText": {"fontFamily": "'Isla', serif"}}}],
    });
    let design = Design::extract(&model, DesignPart::ALL);
    let book =
        json!({"chipStyles": [{"id": "key"}, {"id": "own"}], "chapterStyles": [{"id": "x", "config": {"toc": 1}}]});
    let set = design.apply(&book, Some(&[DesignPart::Text]));
    assert_eq!(set["chipStyles"], json!([model["chipStyles"][0], {"id": "own"}]));
    assert_eq!(set["colorPalette"], json!([model["colorPalette"][0]]));
    assert_eq!(set["customFonts"], json!([{"name": "Isla", "variants": []}]));
    assert_eq!(set["chapterStyles"][0]["config"], json!({"toc": 1, "bodyText": {"fontFamily": "'Isla', serif"}}));
    assert_eq!(Design::revert(&set, &book, &set), book);
}

#[test]
fn an_element_of_blank_pages_brings_its_breaks() {
    let model = json!({"header": {"elements": [{"kind": "box", "pages": "blank"}]},
        "headings": {"levels": [{"level": 1, "breakBefore": "right"}]}, "parts": {"breakAfter": "page"}});
    let design = Design::extract(&model, DesignPart::ALL);
    let book = json!({"headings": {"levels": [{"level": 1, "breakBefore": "page"}, {"level": 2, "color": 1}]}});
    let running = design.apply(&book, Some(&[DesignPart::Running]));
    let levels = json!([{"level": 1, "breakBefore": "right"}, {"level": 2, "color": 1}]);
    assert_eq!(running["headings"]["levels"], levels);
    assert_eq!(running["parts"], json!({"breakAfter": "page"}));
    // A book that keeps such an element keeps its own breaks.
    let headings = Design::extract(&json!({"headings": {"levels": []}}), &[DesignPart::Headings]);
    assert_eq!(headings.apply(&model, None)["headings"]["levels"], model["headings"]["levels"]);
}

#[test]
fn a_convention_and_a_preset_set_what_1x_sets() {
    let es = Convention::for_language("ES").unwrap().design();
    assert_eq!(
        es.config,
        json!({"bodyText": {"hyphenation": {"ladders": "avoid", "maxConsecutive": 1, "lastWord": "avoid"},
            "stacks": "avoid", "hyphenateAcrossColumns": false}})
    );
    assert!(Convention::for_language("de").unwrap().design().config["bodyText"]["hyphenation"]["lastWord"].is_null());
    let set = Starter::named(" RFC ").unwrap().under(&json!({"layout": {"layoutType": "double"}}));
    assert_eq!(set["layout"], json!({"floatsAtCitingPage": true, "layoutType": "double"}));
    let head: Vec<_> = list(&set["header"], "elements").iter().map(|e| (&e["id"], &e["parity"])).collect();
    assert_eq!(json!(head), json!([["title", "all"], ["rule", "all"]]));
}
