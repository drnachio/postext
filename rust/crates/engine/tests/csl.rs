#![cfg(feature = "csl")]
use postext_engine::{
    CancellationToken, Document, Error, Parser, Source,
    citations::{csl::*, parse_bibtex},
};
use serde_json::{Value, json};

fn b(id: &str, title: &str) -> Value {
    json!({"id":id,"type":"book","author":[{"family":"García","given":"Ana"}],
        "title":title,"issued":{"date-parts":[[2020]]},"publisher":"Trea"})
}
fn group(raw: &str) -> Cluster {
    Cluster::parse(raw).unwrap()
}
#[test]
fn catalog_and_script_fallback() {
    assert_eq!(locales().len(), 21);
    assert_eq!(styles().len(), 22);
    assert_eq!(pick_locale("ar-MA"), "ar");
    assert_eq!(pick_locale("zh-Hant-CN"), "zh-TW");
    assert_eq!(pick_locale("zh-SG"), "zh-CN");
    assert_eq!(pick_locale("sr-Latn"), "sr-Latn-RS");
    assert_eq!(pick_locale("unknown"), "en-US");
    assert!(notices().unwrap().contains("Creative Commons"));
    assert!(CLDR_LICENSE.contains("Unicode-3.0"));
    for style in styles() {
        let proc = Processor::new(style, "en-US").unwrap();
        let data = [b("g", "Reading")];
        let out = proc.process(&data, &[group("[@g]")], None).unwrap();
        assert_eq!(out.numbers["g"], 1, "{style}");
        assert!(!out.citations[0].is_empty(), "{style}");
        assert_eq!(out.bibliography.entries[0].id, "g", "{style}");
    }
}
#[test]
fn raw_affixes_and_locators_are_preserved() {
    let c = group("[see *also* @book:03, §§ 23--25, **sic**; -@東, págs. 3, 5 y 7]");
    let [a, b] = c.items.as_slice() else { panic!() };
    assert_eq!(a.id, "book:03");
    assert_eq!(a.label, "section");
    assert_eq!(a.locator, "23–25");
    assert_eq!(a.prefix_runs().html(), "see <i>also</i>");
    assert_eq!(a.suffix_runs().html(), ", <b>sic</b>");
    assert!(b.suppress_author);
    assert_eq!(b.locator, "3, 5 y 7");
    assert_eq!(group("@k [cap. viii]").items[0].locator, "viii");
    assert_eq!(group("[@x, 1---3]").items[0].locator, "1");
    assert_eq!(group("[@x, inter alia]").items[0].suffix, ", inter alia");
    assert_eq!(group("[@y, рис. 52]").items[0].label, "figure");
    assert!(Cluster::parse("[email@example.org]").is_none());
    assert!(Cluster::parse("[@a; prose]").is_none());
    assert!(Cluster::parse("@zhang认为").is_none());
    assert_eq!(group("[@α_b-2.0]").items[0].id, "α_b-2.0");
}
#[test]
fn classify_and_order_calls_including_delayed_note_definitions() {
    let doc = Document::markdown(
        "周明远@zhou2019认为。[^n] [@later] [mail@host] [-@x]\n\n[^n]: [@early]\n\n:::bibliography\n:::\n",
    );
    let parsed = doc.parse(0).unwrap();
    let ctx = Context::from_chapters([&parsed]).unwrap();
    let ordered = ctx.clusters().iter().map(|c| (c.items[0].id.as_str(), c.note_index)).collect::<Vec<_>>();
    assert_eq!(ordered, [("zhou2019", 1), ("early", 2), ("later", 3), ("x", 4)]);
    assert!(ctx.occurrences()[1].in_note);
    assert!(ctx.placed());
    assert_eq!(ctx.occurrences()[0].raw.as_ref(), "@zhou2019");
    assert!(parsed.block(0).unwrap().text.value.contains("认为"));
}
#[test]
fn edition_disambiguation_and_nonprinting_unknown_works() {
    let p = Processor::new("apa", "en-US").unwrap();
    let out = p
        .process(
            &[b("g", "Tipografía"), b("h", "Impresión")],
            &[group("[@g, p. 33; @absent]"), group("@h"), group("[-@h]"), group("[@absent]")],
            None,
        )
        .unwrap();
    assert_eq!(out.unresolved, ["absent"]);
    assert_eq!(
        out.citations.iter().map(Rich::plain).collect::<Vec<_>>(),
        ["(García, 2020b, p.\u{a0}33)", "García (2020a)", "(2020a)", ""]
    );
    assert_eq!(out.numbers["g"], 2);
    assert_eq!(out.bibliography.entries[0].html(), "García, A. (2020a). <i>Impresión</i>. Trea.");
    assert!(out.bibliography.hanging_indent);
    assert!(out.bibliography.entries[0].body.runs().iter().any(|r| r.format.italic));
}
#[test]
fn numeric_order_selection_and_rollback_after_cancel() {
    let p = Processor::new("ieee", "es")
        .unwrap()
        .with_options(Options { collapse_ranges: Some(true), ..Options::default() });
    let data = [b("a", "One"), b("b", "Two"), b("c", "Three"), b("d", "Four")];
    let input = [group("[@c; @a; @b]")];
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(p.process_with(&data, &input, None, &cancel), Err(Error::Cancelled)));
    let out = p.process(&data, &input, Some(&["d".into(), "a".into()])).unwrap();
    assert_eq!(out.citations[0].plain(), "[1]–[3]");
    assert_eq!(out.bibliography.entries.iter().map(|v| v.label.plain()).collect::<Vec<_>>(), ["[2]", "[4]"]);
    let second = p.process(&data, &[group("[@d]")], None).unwrap();
    assert_eq!(second.citations[0].html(), "[1]");
    assert_eq!(second.numbers.len(), 1);
}
#[test]
fn same_processor_can_be_shared_without_sharing_sequences() {
    let p = Processor::new("nature", "en-GB").unwrap();
    std::thread::scope(|scope| {
        for id in ["one", "two", "three", "four"] {
            let p = &p;
            scope.spawn(move || {
                let out = p.process(&[b(id, id)], &[group(&format!("[@{id}, 85]"))], None).unwrap();
                assert_eq!(out.numbers[id], 1);
                assert_eq!(out.citations[0].html(), "<sup>1</sup><sup>(p.\u{a0}85)</sup>");
            });
        }
    })
}
#[test]
fn book_source_selection_and_inline_style() {
    let mut parser = Parser::new();
    let mut chapters = vec![];
    for (i,md) in [
        "---\nnocite: '@other'\n---\n# First\n\n[@work, *inter alia*]\n",
        "# Second\n\n@work [p. 7]\n\n:::references{format=bibtex}\n@book{work,author={Tan, Wei and others},year=2020,title={Book}}\n@book{other,title={More},author={Cole, Les},year=2021}\n:::\n"
    ].iter().enumerate(){chapters.push(parser.read(i,&Source::new(*md),&Value::Null).unwrap());}
    let ctx = Context::from_chapters(&chapters).unwrap();
    assert_eq!(ctx.occurrences()[1].block.chapter, 1);
    assert_eq!(ctx.occurrences()[1].section, 1);
    assert_eq!(ctx.selection(false), ["work", "other"]);
    let out = ctx.format(&Processor::new("apa", "en-US").unwrap(), false, &CancellationToken::new()).unwrap();
    assert_eq!(out.citations[0].html(), "(Tan et\u{a0}al., 2020, <i>inter alia</i>)");
    assert_eq!(out.citations[1].plain(), "Tan et\u{a0}al. (2020, p.\u{a0}7)");
    assert_eq!(out.bibliography.entries.len(), 2);
}
#[test]
fn read_only_xml_safe_links_and_limits() {
    assert!(Processor::new("not-in-catalog", "zz").is_err());
    let xml = r#"<style><citation><layout><text variable="title" font-style="italic"/></layout></citation><bibliography><layout><text variable="URL"/></layout></bibliography></style>"#;
    let proc = Processor::new(xml, "en").unwrap();
    let data = json!({"id":"k","URL":"javascript:alert(1)","title":"<script> & text"});
    let out = proc.process(&[data], &[group("[@k]")], None).unwrap();
    assert_eq!(out.citations[0].html(), "<i>&#60;script&#62; &#38; text</i>");
    assert!(out.bibliography.entries[0].body.runs()[0].href.is_none());
    assert!(Processor::new(&format!("<!DOCTYPE style [<!ENTITY x 'test'>]>{xml}"), "en").is_err());
    assert!(Processor::new("<style><macro name='a'><text macro='a'/></macro><citation><layout><text macro='a'/></layout></citation></style>","en").is_err());
    assert!(
        Processor::new("<style><citation><layout><text macro='missing'/></layout></citation></style>", "en").is_err()
    );
    let invalid = format!("<style>{}{}</style>", "<group>".repeat(80), "</group>".repeat(80));
    assert!(matches!(Processor::new(&invalid, "en"), Err(Error::Limit(_))));
}
#[test]
fn local_chinese_order_and_japanese_nested_quotes() {
    let a = json!({"id":"zh","type":"book","author":[{"family":"张三"}],"title":"排版学","language":"zh","issued":{"date-parts":[[2018]]}});
    let b = json!({"id":"ja","type":"article-journal","author":[{"family":"夏目","given":"漱石"}],"title":"\"こころ\"の版面","language":"ja","issued":{"date-parts":[[1914]]}});
    let input = [group("[@zh; @ja]")];
    let data = [a, b];
    for (locale, expected) in [("zh-CN", "ja"), ("zh-TW", "zh")] {
        let out = Processor::new("apa", locale).unwrap().process(&data, &input, None).unwrap();
        assert_eq!(out.bibliography.entries[0].id, expected);
    }
    let proc = Processor::new("chicago-author-date", "ja-JP").unwrap();
    let jp = proc.process(&data, &input, None).unwrap();
    assert!(jp.bibliography.entries.iter().any(|e| e.html() == "夏目漱石. 1914年. 「こころ」の版面."));
    let mut article = data[1].clone();
    article["container-title"] = "印刷雑誌".into();
    let jp = proc.process(&[article], &[], Some(&["ja".into()])).unwrap();
    assert!(jp.bibliography.entries.iter().any(|e| e.html().contains("「『こころ』の版面」")));
}
#[test]
fn repeated_legal_notes_keep_bracketed_paragraphs() {
    let a = json!({"id":"rob","type":"legal_case","title":"Robinson v Chief Constable of West Yorkshire Police","title-short":"Robinson","authority":"UKSC","number":"4","container-title":"AC","volume":"[2018]","page":"736","issued":{"date-parts":[[2018]]}});
    let mut input = [group("[@rob, para. 21]"), group("[@rob, para. 27]"), group("[@b]"), group("[@rob, para. 55]")];
    for (i, c) in input.iter_mut().enumerate() {
        c.note_index = i + 1;
    }
    let out = Processor::new("oscola", "en-GB").unwrap().process(&[a, b("b", "Another work")], &input, None).unwrap();
    assert!(out.citations[0].plain().contains("[21]"));
    assert_eq!(out.citations[1].plain(), "ibid [27].");
    assert!(out.citations[3].plain().contains("(n 1) [55]"));
}
#[test]
fn explicit_and_others_and_doi() {
    let data=parse_bibtex("@article{tan, author={Tan, Wei and others}, title={Two}, journal={Nature}, volume={5}, pages={1--2}, year=2020}\n@article{jumper, author={Jumper, John}, title={Proteins}, journal={Nature}, year=2021, doi={10.1038/s41586-021-03819-2}}").unwrap();
    let out = Processor::new("nature", "en").unwrap().process(&data.items, &[group("[@tan; @jumper]")], None).unwrap();
    assert_eq!(
        out.bibliography.entries[0].html(),
        "Tan, W. <i>et\u{a0}al.</i> Two. <i>Nature</i> <b>5</b>, 1–2 (2020)."
    );
    let html = out.bibliography.entries[1].html();
    assert_eq!(html.matches("10.1038/s41586-021-03819-2").count(), 2);
    assert!(!html.contains("doi:"));
}

#[test]
fn language_specific_name_delimiters_preserve_the_style_rule() {
    let mut item = b("a", "Reading");
    item["author"] = json!([{"family":"López","given":"María"},{"family":"Ruiz","given":"Eva"}]);
    let cite = group("[@a]");
    let entries = |style: &str, work: &Value| {
        Processor::new(style, "zh-CN")
            .unwrap()
            .process(std::slice::from_ref(work), std::slice::from_ref(&cite), None)
            .unwrap()
            .bibliography
            .entries[0]
            .body
            .plain()
    };
    assert!(entries("chicago-author-date", &item).contains(", 和"));
    item["author"].as_array_mut().unwrap().push(json!({"family":"Tan","given":"Wei"}));
    assert!(entries("ieee", &item).contains("Ruiz和W. Tan"));
}
/// A group that prints a word counts as a variable for the group around it
/// (CSL 1.0.2), so a page of the web without a date of access keeps its medium.
#[test]
fn a_group_with_text_keeps_the_group_around_it() {
    let item = json!({"id":"a","type":"document","author":[{"family":"Tate","given":"Avery"}],"title":"Beyond",
        "URL":"https://example.org/a"});
    let p = Processor::new("ieee", "en-US").unwrap();
    let out = p.process(&[item], &[group("[@a]")], None).unwrap();
    let text = out.bibliography.entries[0].body.plain();
    assert_eq!(text, "A. Tate, “Beyond.” [Online]. Available: https://example.org/a");
}

#[test]
fn edition_resolves_numbering_across_authored_sections() {
    let source = Document::markdown(
        "# First\n\n[@x; @y; @z]\n\n# Second\n\n[@y, p. 12] [@x].\n\n:::references{format=bibtex}\n@book{x, author={Chen, Chao},title={First},year=2018}\n@book{y, author={Cole, Les},title={Second},year=2019}\n@book{z, author={Garcia, María},title={Third},year=2020}\n:::\n",
    );
    let chapter = source.parse(0).unwrap();
    let partial = || Context::from_chapters([&chapter]).unwrap();
    let mut config = json!({"style":"ieee","marker":"parentheses","numbering":"chapter"});
    let e = Edition::prepare(partial(), &config, "es-MX", &CancellationToken::new()).unwrap();
    assert!(e.numeric());
    assert_eq!(e.title(), "Referencias");
    assert_eq!(e.section(0).unwrap().len(), 3);
    assert_eq!(e.section(1).unwrap()[0].id, "y");
    assert_eq!(e.output().citations[0].plain(), "(1–3)");
    assert_eq!(e.output().citations[1].plain(), "(1, p.\u{a0}12)");
    assert_eq!(e.output().citations[2].plain(), "(2)");
    config["marker"] = json!("superscript");
    config["collapseRanges"] = json!(false);
    let e = Edition::prepare(partial(), &config, "en", &CancellationToken::new()).unwrap();
    assert_eq!(e.output().citations[0].html(), "<sup>1,2,3</sup>");
    assert_eq!(bibliography_title("sr-Latn-RS"), "Literatura");
    assert_eq!(bibliography_title("zh-Hant-HK"), "參考文獻");
    assert_eq!(bibliography_title("ml-IN"), "ഗ്രന്ഥസൂചി");
    assert!(matches!(
        Edition::prepare(partial(), &json!({"style":"custom"}), "en", &CancellationToken::new()),
        Err(Error::Configuration(_))
    ));
}
