//! Style sheet of reflowable publications: text, lists, tables, captions, code.
#![cfg(feature = "publication")]
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions};
use serde_json::{Value, json};

fn page(markdown: &str, config: Value, resources: Value) -> String {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let manifest = json!({"version":1,"id":"text","name":"Text","locale":"en","configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":config,"resources":resources});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], Default::default())
        .unwrap();
    String::from_utf8(engine.compose(&doc).unwrap().export(Format::HtmlReflowable).unwrap().bytes).unwrap()
}
fn text(markdown: &str, config: Value) -> String {
    page(markdown, config, json!([]))
}
fn rule<'a>(out: &'a str, selector: &str) -> &'a str {
    let rest = out.split_once(&format!("\n{selector}{{")).unwrap_or_else(|| panic!("no {selector}")).1;
    &rest[..rest.find('}').unwrap()]
}
fn pt(value: f64) -> Value {
    json!({"value":value,"unit":"pt"})
}
fn ink(hex: &str) -> Value {
    json!({"hex":hex,"model":"hex"})
}

#[test]
fn a_paragraph_indents_unless_print_starts_it_at_the_edge() {
    let out = text("# Bees\n\nOne.\n\nTwo.\n", json!({"bodyText":{"indentAfterHeading":false}}));
    assert_eq!(rule(&out, "p"), "margin:0;text-indent:1.5em;");
    assert!(out.contains("class=\"pt-flush\">One."));
    assert!(out.contains("\">Two.") && !out.contains("class=\"pt-flush\">Two."));
    let spaced = text("One.\n\nTwo.\n", json!({"bodyText":{"paragraphSpacing":true,"firstLineIndent":pt(0.)}}));
    assert_eq!(rule(&spaced, "p"), "margin:0;margin-block-end:1.5em;");
    assert!(!spaced.contains("pt-flush"));
}

#[test]
fn emphasis_and_references_take_their_own_ink_and_inherit_in_headings() {
    let config = json!({"bodyText":{"boldColor":ink("#aa0000"),"italicColor":ink("#00aa00"),"boldFontWeight":600,
        "referenceColor":ink("#0000aa")}});
    let out = text("# **Bees** {#top}\n\n**A** *b* see [top](#top).\n", config);
    assert!(rule(&out, "strong,b").contains("color:#aa0000;font-weight:600;"));
    assert!(rule(&out, "em,i").contains("color:#00aa00;"));
    assert!(rule(&out, "strong em,b i").contains("color:inherit"));
    assert!(out.contains(".chapter h1 strong,") && out.contains(".chapter td i,"));
    // A light text is darkened, but not to the color of the headings.
    let light = text("Bees.\n", json!({"bodyText":{"color":ink("#ffffff")}}));
    assert!(light.contains("line-height:1.5;color:#111111;"));
}

#[test]
fn lists_show_the_markers_of_print_in_the_style_of_their_level() {
    let config = json!({"unorderedLists":{"color":ink("#aa3300"),"itemSpacing":pt(4.),
        "levels":[{"level":2,"bulletChar":"–","color":ink("#118833")}]}});
    let out = text("Before.\n\n- One\n  - Inner\n- Two\n\n1. First\n", config);
    assert!(out.contains("<span class=\"pt-lbl\">•</span> One"));
    assert!(out.contains("<span class=\"pt-lbl\">–</span> Inner"));
    assert!(out.contains("<span class=\"pt-lbl\">1.</span> First"));
    assert!(rule(&out, "ul>li>.pt-lbl:first-child").contains("color:#aa3300;"));
    assert!(rule(&out, "li ul>li>.pt-lbl:first-child").contains("color:#118833;"));
    assert_eq!(rule(&out, "ul>li"), "margin-block-start:0.5em");
    assert!(!out.contains("li ol>li>.pt-lbl"));
}

#[test]
fn paragraph_styles_close_up_inside_a_group_and_start_afresh_in_a_box() {
    let style = json!({"id":"x.y","fontSize":pt(10.),"marginTop":pt(10.),"marginBottom":pt(5.),"spaceBetween":pt(1.),
        "textAlign":"center"});
    let group = "Before.\n\n:::paragraphs{style=x.y}\nOne.\n\nTwo.\n:::\n";
    let out = text(group, json!({"paragraphStyles":[style.clone(),{"id":"idle"}]}));
    assert!(out.contains("class=\"ps-x_2ey pt-ps-mid\">One."));
    assert!(!out.contains("ps-idle"));
    let own = rule(&out, ".ps-x_2ey");
    assert!(own.contains("font-size:1.25em;") && own.contains("text-align:center;"));
    assert!(own.ends_with("margin-block-start:1em;margin-block-end:0.5em"));
    assert_eq!(rule(&out, ".ps-x_2ey.pt-ps-mid"), "margin-block-end:0.1em");
    assert_eq!(rule(&out, ".ps-x_2ey.pt-ps-mid+.ps-x_2ey"), "margin-block-start:0.1em");
    let boxed = text(
        &format!(":::callout{{type=b}}\n{group}:::\n"),
        json!({"paragraphStyles":[style],"calloutStyles":[{"id":"b","body":{"fontSize":pt(5.)}}]}),
    );
    // The ems of the box are half as long.
    assert!(rule(&boxed, "aside.pt-callout-b .ps-x_2ey").contains("font-size:2em;"));
}

fn table(style: Option<&str>) -> Value {
    let head = json!({"content":"Head","isHeader":true});
    json!([{"id":"t","typeId":"table","kind":"table","caption":"Yield","note":"Own data.","table":{"styleId":style,
        "model":{"headerRowCount":1,"columnWidths":[1,3],"rows":[[head,head],[{"content":"a"},{"content":"b"}],
            [{"content":"c","backgroundColor":ink("#ffee99")},{"content":"d","verticalAlign":"middle"}]]}}}])
}

#[test]
fn a_named_table_style_is_complete_under_its_own_class() {
    let config = json!({"tableStyle":{"rules":"grid"},"tableStyles":[{"id":"n","rules":"booktabs","bodyFontSize":pt(4.),
        "headerFontSize":pt(8.),"cellPadding":pt(2.),"headerBackgroundEnabled":false,
        "bodyAlternateBackgroundEnabled":true}]});
    let out = page("See :ref{id=\"t\"}.\n", config, table(Some("n")));
    assert!(out.contains("class=\"pt-table-n\"") && !out.contains("table.pt-table{"));
    assert!(rule(&out, "table.pt-table-n").contains("border-top:"));
    // Paddings are ems of each cell and have the same length.
    let cells = [rule(&out, "table.pt-table-n td"), rule(&out, "table.pt-table-n th")];
    assert!(cells[0].contains("padding:0.5em;") && cells[0].contains("font-size:0.5em;"));
    assert!(cells[1].contains("padding:0.25em;") && !cells[1].contains("background"));
    assert!(out.contains("<col style=\"width:25%\"/><col style=\"width:75%\"/>"));
    assert!(out.contains("<td class=\"pt-alt\" style=\"background-color:#ffee99\">c</td>"));
    assert!(out.contains("<td class=\"pt-alt\" style=\"vertical-align:middle\">d</td>"));
}

#[test]
fn a_resource_type_sets_its_captions_apart() {
    let kind = json!({"id":"table","name":"Table","captionPrefix":"Table","numberingTemplate":"{n}",
        "captionStyle":{"position":"above","labelColor":ink("#aa0000"),"labelLine":"own"}});
    let out = page("See :ref{id=\"t\"}.\n", json!({"resourceTypes":[kind]}), table(None));
    assert!(out.contains("class=\"pt-table pt-type-table\""));
    assert!(out.contains("class=\"resource-note pt-type-table\""));
    assert!(rule(&out, "figcaption,caption").starts_with("caption-side:bottom;"));
    assert!(rule(&out, ".pt-type-table figcaption,.pt-type-table caption").starts_with("caption-side:top;"));
    assert!(rule(&out, ".pt-type-table .pt-label").starts_with("color:#aa0000;display:block;"));
    // The line of its own needs no break as well.
    assert!(!out.split_once("<caption>").unwrap().1.split_once("</caption>").unwrap().0.contains("<br"));
}

#[test]
fn a_listing_keeps_its_box_its_marked_lines_and_its_language() {
    let config = json!({"codeStyle":{"fontSize":pt(4.),"padding":{"top":pt(2.)},"highlightBackground":ink("#ddffdd")}});
    let out = text("Before.\n\n```js {title=\"Hive\" highlight=\"2\"}\nlet a;\nplain\n```\n", config);
    assert!(out.contains("<div class=\"pt-code-box\" role=\"figure\" aria-label=\"Hive\">"));
    assert!(out.contains("<code class=\"language-js\"><span style=\"color:#8b2c8f\">let</span> a;"));
    assert!(out.contains("<mark class=\"pt-code-hl\">plain</mark>"));
    assert!(rule(&out, ".chapter .pt-code-box").contains("padding:0.5em 0.6em 0.6em;"));
    assert!(rule(&out, ".pt-code-hl").contains("#ddffdd"));
    assert!(!text("Words.\n", json!({})).contains("pt-code"));
}

#[test]
fn a_fence_sets_its_own_side_over_the_style_around_it() {
    let styles = json!({"paragraphStyles":[{"id":"x"},{"id":"y"}]});
    let out = text(
        "Before.\n\n:::paragraphs{style=x}\nOne.\n\n:::paragraphs{align=center}\nTwo.\n:::\n\n:::paragraphs{style=y indent=8pt}\nThree.\n:::\n:::\n",
        styles,
    );
    assert!(out.contains("class=\"ps-x\">One."));
    assert!(out.contains("class=\"ps-x\" style=\"text-align:center;text-indent:0\">Two."));
    assert!(out.contains("class=\"ps-y\" style=\"margin-inline-start:1em\">Three."));
}

#[test]
fn references_and_table_rules_follow_the_ink_of_the_text() {
    let config = json!({"bodyText":{"color":ink("#112233"),"boldColor":ink("#aa0000")}});
    let out = page("See :ref{id=\"t\"}.\n", config, table(None));
    assert!(out.contains(".chapter a.pt-ref{color:#aa0000;"));
    assert!(rule(&out, "table.pt-table td").contains("#112233"));
}

#[test]
fn citations_and_web_links_do_not_look_like_references() {
    let out = text("# Hive {#hive}\n\nSee [the hive](#hive) and [a page](https://example.org).\n", json!({}));
    assert!(out.contains("class=\"pt-ref\">the hive</a>"));
    assert!(out.contains("<a href=\"https://example.org\">a page</a>"));
}
