//! Defaults for source listings. Their insets use the listing's em and
//! their default line pitch is the surrounding book's baseline grid.
use super::{Alignment, PageStyle, ParagraphStyle, Result};
use crate::{merge_config, style::dim};
use serde_json::{Value, json};
use std::sync::OnceLock;

pub(crate) const FRAME: &str = "__postext-code";

pub(super) fn face(main: &ParagraphStyle, v: &Value, page: &PageStyle) -> Result<ParagraphStyle> {
    let mut base = main.clone();
    base.emphasis = crate::Emphasis::Italic;
    base.text.set_family("Source Code Pro");
    base.text.weight = 400;
    base.text.bold_weight = 700;
    base.text.italic = false;
    base.text.tracking = 0.;
    base.text.word_spacing = 0.;
    if v["fontSize"].is_null() {
        base.text.size *= 0.85;
    }
    let mut code = base.overlay(v, page)?;
    // A code without weight has the common ones, and not the lightest cut.
    for (key, weight, common) in [
        ("fontWeight", &mut code.text.weight, base.text.weight),
        ("boldFontWeight", &mut code.text.bold_weight, base.text.bold_weight),
    ] {
        if v[key] == 0 {
            *weight = common;
        }
    }
    if v["lineHeight"].is_null() {
        code.text.leading = main.text.leading;
    }
    code.first_indent = 0.;
    code.indent = 0.;
    code.inset = 0.;
    code.end_inset = None;
    code.before = 0.;
    code.after = 0.;
    code.align = Alignment::Left;
    code.hyphenate = false;
    code.optimal = false;
    code.snap = false;
    code.runt.0 = 0.;
    code.rtl = false;
    code.span = false;
    Ok(code)
}

pub(crate) fn frame(styles: &super::Styles) -> Value {
    static BASE: OnceLock<Value> = OnceLock::new();
    let base = BASE.get_or_init(|| {
        let em = |value: f64| json!({"unit":"em","value":value});
        json!({
            "backgroundEnabled":true, "background":{"hex":"#f4f4f4","model":"hex"},
            "border":{"enabled":false,"width":{"value":0.5,"unit":"pt"},"color":{"hex":"#cccccc"}},
            "padding":{"left":em(0.6),"right":em(0.6),"top":em(0.6),"bottom":em(0.6)},
            "marginTop":em(0.75),"marginBottom":em(0.75),"snapToGrid":true,
            "keepTogether":false,"splitMinLines":2,"span":"column","repeatTitle":false
        })
    });
    let config = &styles.settings["codeStyle"];
    let mut result = if config.is_object() { merge_config(base, config) } else { base.clone() };
    result["id"] = json!(FRAME);
    let code = &styles.code.text;
    let px = |value: f64| json!({"unit":"px","value":value});
    let title_size = dim(&config["titleStyle"]["fontSize"], styles.page.dpi, code.size, 0.9 * code.size);
    let mut title = json!({"fontSize":px(title_size),"fontWeight":code.bold_weight,"gap":px(0.4*code.size),
        "lineHeight":px(1.2*title_size)});
    if config["titleStyle"].is_object() {
        title = merge_config(&title, &config["titleStyle"]);
    }
    result["titleStyle"] = title;
    if result["label"].is_object() {
        // The words on the tab are set as the code.
        let own =
            json!({"fontFamily":code.family.as_ref(),"fontSize":px(code.size),"color":{"hex":code.color.css_hex()}});
        result["label"] = merge_config(&own, &result["label"]);
    }
    result
}
