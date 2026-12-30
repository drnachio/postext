//! Space added to fill a column does not change the cut above a full-width box.
#[path = "common/pages.rs"]
mod pages;
use pages::{px, view};
use serde_json::{Value, json};

fn rows(lines: usize) -> String {
    (1..=lines).map(|i| format!("Row {i}")).collect::<Vec<_>>().join("  \n")
}

fn band() -> Value {
    let zero = json!({"left":px(0.),"right":px(0.),"top":px(0.),"bottom":px(0.)});
    let mut config = pages::config(json!({
        "page":{"sizePreset":"custom","width":px(600.),"height":px(820.),"margins":zero},
        "layout":{"layoutType":"double","gutterWidth":px(24.)},
        "calloutStyles":(["column","page"].map(|span|json!({
            "id":span,"name":span,"span":span,"placement":"here","label":{"enabled":false},
            "marginTop":px(10.),"marginBottom":px(15.),
            "padding":{"left":px(0.),"right":px(0.),"top":px(if span=="column"{29.}else{17.}),
                "bottom":px(if span=="column"{0.}else{12.})}
        })))
    }));
    config["headings"]["balancing"] = json!({
        "enabled":true,"fillShortColumns":true,"maxLinesBeforeLoose":4,
        "stretchAfterWideFloats":"always","trailingStep":"grid"
    });
    config["bodyText"]["textAlign"] = "left".into();
    config["bodyText"]["paragraphSpacing"] = true.into();
    config
}

fn note(span: &str) -> String {
    format!(":::callout{{type=\"{span}\"}}\n{}\n:::", rows(3))
}

#[test]
fn stretching_the_gap_above_a_column_box_keeps_the_cut_below_it() {
    let md = [rows(3), rows(10), note("column"), note("page")].join("\n\n");
    let tree = view(&md, band(), &[]).document_tree();
    let cols = &tree["pages"][0]["columns"];
    // The tight setting used ten grid lines. Measuring the stretched gap
    // again used eleven and took a line from the second column.
    assert_eq!(cols[0]["bbox"]["height"].as_f64(), Some(240.));
    assert_eq!(cols[0]["blocks"][1]["lines"].as_array().unwrap().len(), 6);
    assert_eq!(cols[1]["blocks"][0]["lines"].as_array().unwrap().len(), 4);
    assert_eq!(cols[1]["blocks"][1]["bbox"]["y"].as_f64(), Some(139.));
    assert_eq!(cols[2]["blocks"][0]["bbox"]["y"].as_f64(), Some(250.));
}

#[test]
fn the_next_band_can_raise_its_own_cut_for_a_two_line_widow() {
    let md = [rows(3), rows(10), note("column"), note("page"), rows(2), note("page")].join("\n\n");
    let tree = view(&md, band(), &[]).document_tree();
    assert_eq!(tree["pages"].as_array().unwrap().len(), 1);
    let cols = &tree["pages"][0]["columns"];
    assert_eq!(cols[3]["bbox"]["height"].as_f64(), Some(48.));
    assert_eq!(cols[3]["blocks"][0]["lines"].as_array().unwrap().len(), 2);
    assert!(cols[4]["blocks"].as_array().unwrap().is_empty());
    assert_eq!(cols[5]["blocks"][1]["lines"].as_array().unwrap().len(), 3);
}
