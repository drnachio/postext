//! Findings about tables, letter spacing and lines of ideographs, with the
//! values that 1.x gives.
use postext_engine::{CONFIG_VERSION, Chapter, Document, Engine, OpenOptions};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine
}

fn told(doc: &Document, kinds: &[&str]) -> Vec<Value> {
    let book = engine().compose(doc).unwrap();
    let all = book.findings().into_iter().map(|f| f.details);
    all.filter(|f| kinds.contains(&f["kind"].as_str().unwrap())).collect()
}

fn text(text: &str, config: Value) -> Document {
    Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], config).unwrap()
}

#[test]
fn a_table_without_a_whole_grid_or_a_known_style_is_reported_in_each_chapter() {
    let row = |cells: &[&str]| cells.iter().map(|c| json!({"content":c})).collect::<Vec<_>>();
    let mut rows = vec![row(&["a", "b", "c"]), row(&["d"])];
    rows[0][0]["colSpan"] = 2.into();
    let manifest = json!({
        "version": 2, "id": "b", "name": "b", "configVersion": CONFIG_VERSION, "locale": "en",
        "config": {"locale":"en"},
        "chapters": [{"title":"One","file":"1.md"}, {"title":"Two","file":"2.md"}],
        "resources": [{"id":"tab","kind":"table","typeId":"table","caption":"T",
            "table":{"styleId":"nope","model":{"rows":rows}}}],
    });
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    files.insert("1.md".into(), b"Intro.\n\n::resource{id=\"tab\"}"[..].into());
    files.insert("2.md".into(), b"See :ref{id=tab} and :ref{id=tab}.\n"[..].into());
    files.insert("preset.json".into(), manifest.to_string().into_bytes().into());
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let found = told(&doc, &["raggedTableGrid", "unknownTableStyle"]);
    let place = |mut v: Value, start: u32, end: u32| {
        v["resourceId"] = "tab".into();
        v["pageIndex"] = 0.into();
        v["sourceStart"] = start.into();
        v["sourceEnd"] = end.into();
        v
    };
    let style = json!({"kind":"unknownTableStyle","styleId":"nope"});
    let grid = json!({"kind":"raggedTableGrid","reason":"spanOverlap","row":0,"col":1,"count":2});
    let expected =
        vec![place(style.clone(), 8, 28), place(grid.clone(), 8, 28), place(style, 4, 16), place(grid, 4, 16)];
    assert_eq!(found, expected);
}

#[test]
fn a_grid_of_characters_larger_than_the_page_is_reported_with_the_one_used() {
    let mm = |n: u32| json!({"value":n,"unit":"mm"});
    let pt = |n: u32| json!({"value":n,"unit":"pt"});
    let config = json!({"locale":"zh-Hans",
        "page":{"width":mm(100),"height":mm(150),"margins":{"top":mm(15),"bottom":mm(15),"left":mm(15),"right":mm(15)}},
        "layout":{"layoutType":"single"},"bodyText":{"fontSize":pt(10),"lineHeight":pt(18)},
        "cjk":{"grid":{"enabled":true,"charsPerLine":40.7,"linesPerPage":"60"}}});
    let book = engine().compose(&text("Text.", config.clone())).unwrap();
    let clamped: Vec<_> =
        book.findings().into_iter().map(|f| f.details).filter(|f| f["kind"] == "cjkGridClamped").collect();
    assert_eq!(
        clamped,
        [
            json!({"kind":"cjkGridClamped","path":"cjk.grid.charsPerLine","value":"40","used":"19"}),
            json!({"kind":"cjkGridClamped","path":"cjk.grid.linesPerPage","value":"60","used":"18"}),
        ]
    );
    let mut exact = config;
    exact["cjk"]["grid"] = json!({"enabled":true,"charsPerLine":19,"linesPerPage":0});
    assert!(told(&text("Text.", exact), &["cjkGridClamped"]).is_empty());
}

#[test]
fn a_letter_spacing_that_joined_letters_do_not_take_is_reported_once() {
    let pt = |n: u32| json!({"value":n,"unit":"pt"});
    let config = json!({"locale":"ar",
        "headings":{"levels":[{"level":1,"letterSpacing":pt(2),"breakBefore":{"enabled":false}}]},
        "paragraphStyles":[{"id":"wide","letterSpacing":pt(1)}]});
    let source = "# الفصل الأول\n\nنص.\n\n:::paragraphs{style=\"wide\"}\nنص.\n\n١٢ـ\n:::\n\n# Latin\n";
    let found = told(&text(source, config), &["joiningScriptLetterSpacing"]);
    assert_eq!(
        found,
        [
            json!({"kind":"joiningScriptLetterSpacing","text":"الفصل الأول","sourceStart":0,"sourceEnd":13,"pageIndex":0}),
            json!({"kind":"joiningScriptLetterSpacing","text":"نص.","sourceStart":48,"sourceEnd":51,"pageIndex":0}),
        ]
    );
}

#[test]
fn a_line_of_ideographs_with_too_much_space_is_reported() {
    let mm = |n: u32| json!({"value":n,"unit":"mm"});
    let pt = |n: u32| json!({"value":n,"unit":"pt"});
    let config = json!({"locale":"zh-Hans",
        "page":{"width":mm(100),"height":mm(150),"margins":{"top":mm(15),"bottom":mm(15),"left":mm(15),"right":mm(15)}},
        "layout":{"layoutType":"single"},
        "bodyText":{"fontSize":pt(10),"lineHeight":pt(18),"textAlign":"justify","firstLineIndent":pt(0)}});
    let source = "甲乙丙Pneumonoultramicroscopicsilicovolcanoconiosis丁戊己庚辛壬癸";
    let found = told(&text(source, config), &["cjkLooseLine"]);
    assert_eq!(found, [json!({"kind":"cjkLooseLine","text":"甲乙丙","sourceStart":0,"sourceEnd":3,"pageIndex":0})]);
}

/// How far the text of a title set `y` points below the top of its column
/// goes past the foot: the page is 400 pt high with margins of 20 pt.
fn cut(y: f64) -> Vec<(bool, f64)> {
    let pt = |n: f64| json!({"value":n,"unit":"pt"});
    let lead = json!({
        "kind":"text", "id":"lead", "content":"{titleText}", "fontSize":pt(20.0),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":pt(0.0),"y":pt(y)}},
    });
    let level = json!({
        "level":1, "span":"column", "breakBefore":{"enabled":false},
        "advancedDesign":{"enabled":true,"slot":{"elements":[lead]}},
    });
    let config = json!({
        "page":{"sizePreset":"custom","width":pt(400.0),"height":pt(400.0),"dpi":72,
            "margins":{"top":pt(20.0),"bottom":pt(20.0),"left":pt(20.0),"right":pt(20.0)}},
        "headings":{"levels":[level]},
    });
    let book = engine().compose(&text("# Letter\n\nText.\n", config)).unwrap();
    let cuts = book.heading_cuts();
    assert!(cuts.iter().all(|c| c.level == 1 && c.page == 0 && c.source.is_some()));
    assert!(book.findings().iter().all(|f| f.kind() != "headingDesignCut"));
    cuts.iter().map(|c| (c.opener, c.overflow_px)).collect()
}

#[test]
fn a_title_past_the_foot_of_its_column_is_found_by_a_query_apart() {
    assert!(cut(300.0).is_empty());
    let (near, far) = (cut(360.0), cut(370.0));
    assert!(!near[0].0 && near[0].1 > 0.5 && near[0].1 < 20.0, "{near:?}");
    assert!((far[0].1 - near[0].1 - 10.0).abs() < 1e-6, "{near:?} {far:?}");
}
