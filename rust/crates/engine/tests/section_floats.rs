//! Objects looking for a side column after the text of a section.
use postext_engine::{Document, Engine};
use serde_json::{Value, json};

fn beside(section: bool, count: usize) -> Value {
    let mm = |v: f64| json!({"unit":"mm","value":v});
    let pt = |v: f64| json!({"unit":"pt","value":v});
    let config = json!({
        "page":{"width":mm(100.),"height":mm(60.),"dpi":150,
           "margins":{"top":mm(10.),"bottom":mm(10.48),"left":mm(10.),"right":mm(10.)}},
        "layout":{"layoutType":"oneAndHalf","sideColumnPercent":20,"sideColumnRole":"floats","gutterWidth":mm(3.)},
        "bodyText":{"fontSize":pt(10.),"lineHeight":pt(14.),"textAlign":"left","firstLineIndent":pt(0.)},
        "calloutStyles":[{"id":"n","backgroundEnabled":false,"padding":{"top":pt(0.),"right":pt(0.),"bottom":pt(0.),"left":pt(0.)}}],
        "headings":{"levels":[{"level":2,"breakBefore":{"enabled":false}}]},
        "headingStyles":[{"id":"plain","layout":{"layoutType":"single"}}],
        "header":{"elements":[]},"footer":{"elements":[]}
    });
    let mut text = "Text.".to_owned();
    if section {
        text.push_str("\n\n## Section {style=\"plain\"}\n\nMore.");
    }
    for ch in ['A', 'B', 'C'].into_iter().take(count) {
        let lines = (1..=6).map(|i| format!("{ch}{i}")).collect::<Vec<_>>().join("\n\n");
        text.push_str(&format!("\n\n:::callout{{type=\"n\" span=\"side\"}}\n{lines}\n:::"));
    }
    let mut engine = Engine::new();
    for weight in [400, 700] {
        let path =
            format!("{}/../../../packages/postext-cli/fonts/EBGaramond-{weight}.ttf", env!("CARGO_MANIFEST_DIR"));
        engine.register_font("EB Garamond", std::fs::read(path).unwrap()).unwrap();
    }
    engine.compose(&Document::markdown(text).with_config(config).unwrap()).unwrap().document_tree()
}

fn kinds(d: &Value) -> Vec<&str> {
    d["contentWarnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|w| w["kind"].as_str())
        .filter(|&k| matches!(k, "unplaced" | "afterText"))
        .collect()
}

#[test]
fn the_box_keeps_its_side_column_when_the_text_ends_after_a_change_of_section() {
    // Decision 373. The reference leaves B out after the single-column
    // heading. Give it a page, keeping the location of the warning.
    let d = beside(true, 2);
    assert_eq!(kinds(&d), ["afterText"]);
    assert_eq!(d["pages"].as_array().unwrap().len(), 2);
    let b = &d["pages"][1]["floats"][0];
    assert_eq!(b["columnIndex"], 1);
    let ids = b["callout"]["childIds"].as_array().unwrap();
    let blocks = d["pages"][1]["floats"].as_array().unwrap();
    let text = ids
        .iter()
        .map(|id| {
            let block = blocks.iter().find(|b| b["id"] == *id).unwrap();
            assert_eq!(block["pageIndex"], 1);
            block["lines"][0]["text"].as_str().unwrap()
        })
        .collect::<Vec<_>>();
    assert_eq!(text, ["B1", "B2", "B3", "B4", "B5", "B6"]);
    let warning = d["contentWarnings"].as_array().unwrap().iter().find(|w| w["kind"] == "afterText").unwrap();
    assert_eq!(warning["pageIndex"], 1);
    assert_eq!(warning["sourceStart"], 103);
    assert_eq!(warning["sourceEnd"], 162);
    let several = beside(true, 3);
    assert_eq!(kinds(&several), ["afterText", "afterText"]);
    assert_eq!(several["pages"].as_array().unwrap().len(), 3);
}

#[test]
fn an_available_side_column_can_take_a_box_on_each_later_page() {
    let d = beside(false, 3);
    assert_eq!(kinds(&d), ["afterText", "afterText"]);
    assert_eq!(d["pages"].as_array().unwrap().len(), 3);
    let one = beside(true, 1);
    assert_eq!(one["pages"].as_array().unwrap().len(), 1);
    assert!(kinds(&one).is_empty());
}
