//! What JATS and BITS write for one construct at a time, as 1.x does.
//! Each expected text is the one of the 1.x command for the same book.
#![cfg(feature = "publication")]
use postext_engine::{CONFIG_VERSION, ExportOptions, Format, OpenOptions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

/// The export of a book, without the space between elements.
fn export(format: Format, locale: &str, chapters: &[&str], mut config: Value, resources: Value) -> String {
    config["locale"] = json!(locale);
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    let mut list = vec![];
    for (n, text) in chapters.iter().enumerate() {
        let name = format!("{n}.md");
        list.push(json!({"file":name,"title":name}));
        files.insert(name, text.as_bytes().into());
    }
    let preset = json!({"name":"b","id":"b","locale":locale,"version":2,"configVersion":CONFIG_VERSION,
        "chapters":list,"config":config,"resources":resources});
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let xml = doc.manuscript().unwrap().scholarly(format, &ExportOptions::default()).unwrap().xml;
    xml.lines().map(str::trim_start).collect()
}
fn jats(text: &str) -> String {
    export(Format::Jats, "en", &[text], json!({}), json!([]))
}
fn has(xml: &str, part: &str) {
    assert!(xml.contains(part), "{part}\nis not in\n{xml}");
}

#[test]
fn a_title_with_a_break_is_the_title_of_the_article() {
    let xml = jats("---\ntitle: The long road home\n---\n\n# The long road \\\\ home\n\nText.\n");
    assert_eq!(xml.matches("long road").count(), 1, "{xml}");
    has(&xml, "<body><p>Text.</p></body>");
}
#[test]
fn a_number_that_stands_for_the_title_is_the_label() {
    let config =
        json!({"headings":{"levels":[{"level":1,"numberingTemplate":"Unit {1}.","numberPosition":"replace"}]}});
    let xml = export(Format::Bits, "en", &["# Water\n\nText.\n"], config, json!([]));
    has(&xml, "<label>Unit 1</label><title>Water</title>");
}
#[test]
fn chips_and_blanks_write_their_words() {
    let resources = json!([{"id":"t","kind":"table","typeId":"table",
        "table":{"model":{"rows":[[{"content":":chip[one]{style=\"x\"}"}]]}}}]);
    let text = "Bold **:chip[ a  b ]{style=\"x\"}** and H:chip[~2~]{style=\"x\"}.\n\n:::exercise{type=\"gaps\"}\n1. Sky: [[blue|azure]]\n:::\n\n::resource{id=\"t\"}\n";
    let xml = export(Format::Jats, "en", &[text], json!({}), resources.clone());
    has(&xml, "Bold <bold>a b</bold> and H<sub>2</sub>.");
    has(&xml, "<p>Sky: ________</p>");
    assert!(!xml.contains("blue") && !xml.contains("azure"));
    has(&xml, "<td>one</td>");
    // Archival readers still get the first accepted spelling when
    // publishing the answer edition (decision 579).
    let xml = export(Format::Jats, "en", &[text], json!({"exercises":{"edition":"teacher"}}), resources);
    has(&xml, "<p>Sky: blue</p>");
    assert!(!xml.contains("azure"));
}
#[test]
fn an_anchor_is_a_target_in_the_text() {
    let xml = jats(
        "Text. See [it](#box).\n\n:::callout{type=\"note\" id=\"box\"}\nInside.\n:::\n\n- One :anchor{id=\"free\"}\n",
    );
    has(&xml, "<xref rid=\"box\">it</xref>");
    has(&xml, "<boxed-text id=\"box-2\" content-type=\"note\"><p><target id=\"box\"/>Inside.</p></boxed-text>");
    assert!(!xml.contains("free"), "{xml}");
}
#[test]
fn a_section_goes_on_after_a_container() {
    let xml = jats("First.\n\n:::columns\n## Inside\n\nOne.\n:::\n\nTwo.\n");
    has(&xml, "<title>Inside</title><p>One.</p><p>Two.</p></sec>");
}
#[test]
fn the_space_after_a_dialogue_dash_is_the_written_one() {
    has(&export(Format::Jats, "es", &["— Hola.\n\n—Adiós.\n"], json!({}), json!([])), "<p>— Hola.</p><p>—Adiós.</p>");
}
#[test]
fn a_figure_is_after_the_text_that_cites_it() {
    let table = |id: &str, extra: Value| {
        let mut t = json!({"id":id,"kind":"table","typeId":"table","caption":"$c$",
            "table":{"model":{"rows":[[{"content":"$a$"}]]}}});
        t.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        t
    };
    let resources =
        json!([table("one", json!({"caption":"$c$ and :ref{id=\"two\"}","note":"$b$"})), table("two", json!({}))]);
    let xml = export(Format::Jats, "en", &["See :ref{id=\"one\"}.\n\nNext.\n"], json!({}), resources);
    let at = |part: &str| xml.find(part).unwrap_or_else(|| panic!("{part}\n{xml}"));
    assert!(at(" id=\"one\"") < at("<p>Next.</p>") && at("<p>Next.</p>") < at(" id=\"two\""), "{xml}");
    // Formulas are counted in the cells, the note and then the caption.
    has(&xml, "id=\"mml1\" alttext=\"a\"");
    has(&xml, "id=\"mml2\" alttext=\"b\"");
    has(&xml, "id=\"mml3\" alttext=\"c\"");
}
#[test]
fn the_label_of_a_figure_has_one_space() {
    let resources = json!([{"id":"t","kind":"table","typeId":"table","caption":"气温","table":{"model":{"rows":[[{"content":"一"}]]}}}]);
    let xml = export(Format::Jats, "zh", &["# 天气\n\n见 :ref{id=\"t\"}。\n"], json!({}), resources);
    has(&xml, "<label>表 1-1</label>");
}
#[test]
fn an_item_without_words_is_a_paragraph() {
    has(&jats("- One\n- :chip[ ]{style=\"x\"}\n- Two\n"), "<list-item><p/></list-item>");
}
#[test]
fn the_marks_of_a_listing_are_kept_as_1x_reads_them() {
    let text = "```java\na(); // <1>\n```\n\n```java {callouts}\nb(); // <1>\n```\n";
    let config = json!({"codeStyle":{"callouts":{"enabled":true,"glyph":"circled"}}});
    let xml = export(Format::Jats, "en", &[text], config.clone(), json!([]));
    has(&xml, "a(); // &lt;1&gt;</code>");
    has(&xml, "b();</code>");
    has(&export(Format::Bits, "en", &[text], config, json!([])), "a();</code>");
}
#[test]
fn the_index_is_in_the_order_of_its_language() {
    let index = |locale: &str, words: &[&str]| {
        let text = words.iter().map(|w| format!("Word :index[{w}]{{term=\"{w}\"}}.\n\n")).collect::<String>();
        let chapter = format!("# A\n\n{text}\n# B\n\n:::index\n");
        let xml = export(Format::Bits, locale, &[&chapter], json!({}), json!([]));
        let terms = xml.split("<term>").skip(1).map(|t| t.split('<').next().unwrap().to_owned());
        terms.collect::<Vec<_>>()
    };
    assert_eq!(
        index("en", &["Frank, Otto", "Frank–Starling law", "Éclair", "zebra"]),
        ["Éclair", "Frank–Starling law", "Frank, Otto", "zebra"]
    );
    assert_eq!(index("zh", &["张三", "李四", "安"]), ["安", "李四", "张三"]);
    assert_eq!(index("zh-Hant", &["劉姥姥", "史湘雲", "尤氏"]), ["尤氏", "史湘雲", "劉姥姥"]);
}
#[test]
fn an_index_entry_names_the_others_to_see() {
    let text = "# A\n\nOne :index[load]{main seealso=\"pressure\"}, two :index[strain]{see=\"load\"}, :index[deep]{term=\"sea ! floor\"}.\n\n# B\n\n:::index\n";
    let xml = export(Format::Bits, "en", &[text], json!({}), json!([]));
    has(&xml, "<term>load</term><nav-pointer rid=\"idx1\"/><see-also-entry>pressure</see-also-entry>");
    has(&xml, "<term>strain</term><see-entry>load</see-entry>");
    has(&xml, "<term>sea</term><index-entry><term>floor</term>");
}
#[test]
fn an_abstract_and_the_acknowledgments_have_sections() {
    let xml = jats(
        ":::abstract\n## Aim\n\nWhy.\n:::\n\n:::acknowledgments\n## Funds\n\nWho.\n:::\n\n:::conflict\n## None\n\nSo.\n:::\n\nText.\n",
    );
    has(&xml, "<abstract><sec id=\"sec1\"><title>Aim</title><p>Why.</p></sec></abstract>");
    has(&xml, "</title><sec id=\"sec2\"><title>Funds</title><p>Who.</p></sec></ack>");
    // A note has no room for a section.
    has(&xml, "<p><bold>None</bold></p><p>So.</p></fn>");
}
#[test]
fn a_heading_in_a_box_is_a_target_when_it_is_named() {
    let xml = jats(
        "See [it](#box) and :ref{id=\"h\"}.\n\n:::callout{id=\"box\"}\n## One\n\nText.\n\n## Two {#h}\n\n## Three\n:::\n",
    );
    has(&xml, "<xref rid=\"sec1\">it</xref>");
    has(&xml, "<p><target id=\"sec1\"/><bold>One</bold></p>");
    has(&xml, "<p><target id=\"h\"/><bold>Two</bold></p><p><bold>Three</bold></p>");
}
#[test]
fn a_chip_keeps_its_formula_and_the_marks_around_it() {
    let xml = jats("~~:chip[old]{style=\"x\"}~~ :chip[is $x$]{style=\"x\"}\n");
    has(&xml, "<strike>old</strike> is <inline-formula>");
}
#[test]
fn a_mark_alone_on_its_line_is_kept() {
    let config = json!({"codeStyle":{"callouts":{"enabled":true,"glyph":"circled"}}});
    let text = "```js\na\n// <1>\n\n// <2>\nb // <3>\n```\n";
    let xml = export(Format::Jats, "en", &[text], config, json!([]));
    has(&xml, ">a// &lt;1&gt;// &lt;2&gt;b // &lt;3&gt;</code>");
}
#[test]
fn header_cells_make_the_head_of_a_table() {
    let resources = json!([{"id":"t","kind":"table","typeId":"table",
        "table":{"model":{"rows":[[{"content":"a","isHeader":true}],[{"content":"b"}]]}}}]);
    let xml = export(Format::Jats, "en", &["::resource{id=\"t\"}\n"], json!({}), resources);
    has(&xml, "<thead><tr><th>a</th></tr></thead><tbody><tr><td>b</td></tr></tbody>");
}
#[test]
fn the_indexes_of_a_book_are_in_alphabetical_order() {
    let text = "# A\n\n:index[x]{index=\"names\"} :index[y]{index=\"Äa\"} :index[z] a.\n\n:::index\n";
    let xml = export(Format::Bits, "en", &[text], json!({}), json!([]));
    let at = |part: &str| xml.find(part).unwrap_or_else(|| panic!("{part}\n{xml}"));
    assert!(at("<term>z") < at("<term>y") && at("<term>y") < at("<term>x"), "{xml}");
}

#[test]
fn a_note_of_several_lines_and_calligraphic_letters_are_valid() {
    let resources = json!([{"id":"t","kind":"table","typeId":"table","note":"One.\\\\Two.",
        "table":{"model":{"rows":[[{"content":"a\nb"}]]}}}]);
    let xml = export(Format::Jats, "en", &["$\\mathcal{A}$\n\n::resource{id=\"t\"}\n"], json!({}), resources);
    // 1.x writes a break here, which no paragraph can have.
    has(&xml, "<table-wrap-foot><p>One.</p><p>Two.</p></table-wrap-foot>");
    has(&xml, "<td>a<break/>b</td>");
    has(&xml, " mathvariant=\"script\">A</mml:mi>");
    assert!(!xml.contains("=\"-tex-"), "{xml}");
}

#[test]
fn a_proof_and_a_script_without_a_base_are_valid() {
    let text = "${}^{14}C$ $^2$ $\\begin{prooftree}\\AxiomC{A}\\UnaryInfC{B}\\end{prooftree}$\n";
    let xml = export(Format::Jats, "en", &[text], json!({}), json!([]));
    has(&xml, "<mml:msup><mml:mrow></mml:mrow><mml:mn>2</mml:mn></mml:msup>");
    assert!(!xml.contains(" semantics="), "{xml}");
}

#[test]
fn fenced_figures_resolve_before_and_after_the_block() {
    let source = r#"See :ref{id="fig:lend"}.

```mermaid {caption="Lending a book" #fig:lend placement=here}
flowchart TD
  A --> B
```

See :ref{id="fig:lend" text="the diagram"} again.
"#;
    for format in [Format::Jats, Format::Bits] {
        let xml = export(format, "en", &[source], json!({}), json!([]));
        assert_eq!(xml.matches("<fig id=\"fig-lend\">").count(), 1, "{xml}");
        assert_eq!(xml.matches("ref-type=\"fig\" rid=\"fig-lend\"").count(), 2, "{xml}");
        has(&xml, ">the diagram</xref>");
        has(&xml, "<preformat preformat-type=\"mermaid\">");
    }
}

#[test]
fn tables_defined_in_the_text_are_targets_but_missing_pictures_are_not() {
    let source = r#"See :ref{id="tbl:data"} then [@tbl:data] and :ref{id="fig:lost"}.

Table: Weights {#data}

| Item | Grams |
| ---- | ----- |
| Pear | 125 |

![Missing](nowhere.jpg) {#lost}
"#;
    for format in [Format::Jats, Format::Bits] {
        let xml = export(format, "en", &[source], json!({}), json!([]));
        assert_eq!(xml.matches("<table-wrap id=\"data\">").count(), 1, "{xml}");
        assert_eq!(xml.matches("ref-type=\"table\" rid=\"data\"").count(), 2, "{xml}");
        assert!(!xml.contains("rid=\"lost\""), "{xml}");
    }
}
