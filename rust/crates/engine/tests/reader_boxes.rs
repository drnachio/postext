//! Boxes in publications that reflow: classes, rules, icon and title.
#![cfg(feature = "publication")]
use postext_engine::{Chapter, Document, Engine, Format};
use serde_json::{Value, json};

fn page(markdown: &str, config: Value) -> String {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let doc = Document::book("Boxes", "en", vec![Chapter::new("one.md", "", markdown)], config).unwrap();
    String::from_utf8(engine.compose(&doc).unwrap().export(Format::HtmlReflowable).unwrap().bytes).unwrap()
}
fn rule<'a>(out: &'a str, selector: &str) -> &'a str {
    let rest = out.split_once(&format!("\n{selector}{{")).unwrap_or_else(|| panic!("no {selector}")).1;
    &rest[..rest.find('}').unwrap()]
}
fn pt(value: f64) -> Value {
    json!({"value":value,"unit":"pt"})
}

#[test]
fn only_the_styles_in_use_are_written_and_their_names_stay_inside_the_class() {
    let styles = json!({"calloutStyles":[{"id":"a b.<c"},{"id":"idle"}]});
    let out = page(":::callout{type=\"a b.<c\" title=\"Key\"}\nWords.\n:::\n", styles);
    assert!(out.contains("class=\"pt-callout pt-callout-a_20b_2e_3cc\""));
    assert!(rule(&out, "aside.pt-callout-a_20b_2e_3cc").contains("background-color:#f4f4f4"));
    assert!(!out.contains("idle"));
    assert!(!page("No box.\n", json!({})).contains("pt-callout"));
}

#[test]
fn sides_and_corners_follow_the_direction_of_the_text() {
    let style = json!({"id":"x","borderRadius":{"topLeft":pt(8.)},"padding":{"top":pt(1.),"right":pt(2.),
        "bottom":pt(3.),"left":pt(4.)},"body":{"fontSize":pt(8.)},
        "border":{"enabled":false,"width":pt(1.5),"color":{"hex":"#aa0000"},"sides":{"left":{"enabled":true}}}});
    let look = |more: Value| {
        let mut config = json!({"calloutStyles":[style.clone()]});
        config.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        let out = page(":::callout{type=x}\nWords.\n:::\n", config);
        let rule = rule(&out, "aside.pt-callout-x").to_owned();
        let get = |name: &str| rule.split(';').find_map(|d| d.strip_prefix(name)).unwrap_or_default().to_owned();
        assert!(["border-left:", "border-right:", "border-top:"].iter().filter(|n| !get(n).is_empty()).count() == 1);
        let side = ["left", "right", "top"].into_iter().find(|s| !get(&format!("border-{s}:")).is_empty());
        (get("padding:"), get("border-radius:"), side.unwrap())
    };
    let is = |a: &str, b: &str, side| (a.to_owned(), b.to_owned(), side);
    assert_eq!(look(json!({})), is("0.125em 0.25em 0.375em 0.5em", "1em 0 0", "left"));
    assert_eq!(look(json!({"direction":"rtl"})), is("0.125em 0.5em 0.375em 0.25em", "0 1em 0 0", "right"));
    let vertical = json!({"layout":{"layoutType":"single","writingMode":"vertical-rl"}});
    assert_eq!(look(vertical), is("0.5em 0.125em 0.25em 0.375em", "0 1em 0 0", "top"));
}

#[test]
fn title_and_tab_keep_their_own_styles_and_the_icon_is_a_decoration() {
    let out = page(
        ":::callout{type=x title=\"Honey\" label=\"Tab\"}\nWords.\n:::\n",
        json!({"calloutStyles":[{"id":"x","icon":{"kind":"glyph","glyph":"!","color":{"hex":"#cc2200"}},
            "label":{"background":{"hex":"#2f4f7a"},"color":{"hex":"#ffffff"}},
            "titleStyle":{"color":{"hex":"#118833"}}}]}),
    );
    let head = out.split_once("<aside").unwrap().1;
    let order = ["pt-callout-icon\" aria-hidden=\"true\">!<", "pt-callout-title\">", "Honey", "pt-callout-label\">Tab"];
    assert!(order.iter().map(|s| head.find(s).unwrap_or_else(|| panic!("no {s}"))).is_sorted());
    assert!(rule(&out, "aside.pt-callout-x>.pt-callout-title").contains("color:#118833"));
    let label = rule(&out, "aside.pt-callout-x>.pt-callout-label");
    assert!(label.contains("background-color:#2f4f7a") && label.contains("color:#ffffff"));
}

#[test]
fn light_words_without_a_box_get_an_ink_that_can_be_read() {
    let ink = |filled: bool| {
        let style = json!({"id":"x","backgroundEnabled":filled,"background":{"hex":"#101820"},
            "body":{"color":{"hex":"#ffffff"}}});
        let config = json!({"headings":{"color":{"hex":"#fefefe"}},"calloutStyles":[style]});
        let out = page("# One\n\n:::callout{type=x}\n## Two\n\nWords.\n:::\n", config);
        (rule(&out, "aside.pt-callout-x").contains(";color:#ffffff"), out.contains("aside.pt-callout-x h2"))
    };
    assert_eq!(ink(true), (true, true));
    assert_eq!(ink(false), (false, false));
}

#[test]
fn the_box_of_an_exercise_draws_nothing_by_default() {
    let out = page(":::exercise{type=choice}\nWhich?\n\n- [ ] One\n- [x] Two\n:::\n", json!({}));
    assert!(!rule(&out, "aside.pt-callout-__postext-ex-exercise-frame").contains("background"));
}
