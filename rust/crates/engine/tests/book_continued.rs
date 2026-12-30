//! What a chapter laid out by itself takes from the book before it, and what
//! its document tree says for the chapters after it.
#[path = "common/pages.rs"]
mod pages;

use pages::{STORY, document, engine, px};
use postext_engine::{BookStart, FontDescriptor, FontLibrary, Page, Snapshot};
use serde_json::{Value, json};

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const JAPANESE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");

fn after(start: Value, markdown: &str, own: Value, more: &[Value]) -> Snapshot {
    let doc = document(markdown, own, more).with_start(BookStart::read(&start).as_ref());
    engine().compose(&doc).unwrap()
}
fn words(page: &Page) -> Vec<String> {
    page.fragments.iter().flat_map(|f| f.lines.iter()).map(|l| l.text().to_owned()).collect()
}

#[test]
fn a_title_may_close_a_page_only_where_the_next_one_faces_it() {
    let own = json!({"headings":{"fontFamily":"Open Sans","fontWeight":600,"keepWithNextSpread":true,
        "levels":[{"level":2,"pageBreakBefore":"none"}]}});
    let mut moved = 0;
    for lines in 0..16 {
        let above = "Bees.\\\n".repeat(lines);
        let text = format!("{above}Bees.\n\n## Garden\n\n{}", format!("{STORY}\n\n").repeat(9));
        let alone = after(json!({}), &text, own.clone(), &[]);
        let second = after(json!({"pageIndexOffset":1}), &text, own.clone(), &[]);
        let third = after(json!({"pageIndexOffset":2}), &text, own.clone(), &[]);
        let whole = after(json!({}), &format!("Before.\n\n:::pagebreak\n:::\n\n{text}"), own.clone(), &[]);
        let all = |v: &Snapshot| v.pages().map(words).collect::<Vec<_>>();
        assert_eq!(all(&second), all(&whole)[1..], "{lines} lines above");
        assert_eq!(all(&third), all(&alone), "{lines} lines above");
        moved += usize::from(all(&second) != all(&alone));
    }
    assert!(moved > 0, "no title stood at the foot of a page");
}

#[test]
fn the_part_left_open_colours_the_text() {
    let ink = json!({"hex":"#101010","model":"hex","paletteId":"ink"});
    let mut own = json!({"colorPalette":[{"id":"ink","name":"Ink","value":{"hex":"#101010","model":"hex"}}]});
    own["bodyText"] = pages::config(json!({}))["bodyText"].clone();
    own["bodyText"]["color"] = ink;
    let part = json!({"number":"I","title":"First","palette":{"ink":"#aa2200"}});
    let colour = |v: &Snapshot| v.page(0).unwrap().fragments[0].lines[0].line.runs[0].color.hex();
    assert_eq!(colour(&after(json!({}), STORY, own.clone(), &[])), "#101010");
    assert_eq!(colour(&after(json!({"part":part}), STORY, own, &[])), "#aa2200");
}

#[cfg(feature = "csl")]
#[test]
fn notes_go_on_from_the_book_before_with_or_without_a_citation() {
    let book = "\n\n:::references{format=bibtex}\n@book{a, author={Cole, Les}, title={Bees}, year=2020}\n:::\n";
    let own = json!({"citations":{"bibliography":{"auto":false}},"footnotes":{"numbering":"document"}});
    let note = |text: &str| {
        let v = after(json!({"footnoteNumber":4}), &format!("{text}\n\n[^n]: A note.{book}"), own.clone(), &[]);
        v.page(0).unwrap().fragments[0].lines[0].text().to_owned()
    };
    assert_eq!(note("The hive.[^n]"), "The hive.5");
    assert_eq!(note("The hive.[^n] And [@a]."), "The hive.5 And (Cole, 2020).");
}

#[test]
fn the_pages_of_the_longer_book_are_printed_and_told() {
    let foot = |value: &str| json!({"footer":{"elements":[{"kind":"text","id":"n","content":value}]}});
    let printed = |start: Value| {
        let v = after(start, STORY, foot("{pageNumber} of {bookTotalPages}"), &[]);
        let tree = v.document_tree();
        (format!("{:?}", v.page(0).unwrap().decorations), tree.get("bookPageCount").cloned())
    };
    let (page, told) = printed(json!({"pageIndexOffset":2,"bookPageCount":40}));
    assert!(page.contains("1 of 40"), "{page}");
    assert_eq!(told, Some(json!(40)));
    let (page, told) = printed(json!({"pageIndexOffset":2}));
    assert!(page.contains("1 of 3"), "{page}");
    assert_eq!(told, None);
}

#[test]
fn an_article_counts_its_figures_through_the_chapters() {
    let text = "# Hives\n\nSee :ref{id=\"bee\"}.\n\n:::figure{resource=\"bee\"}\n::caption[A bee.]\n:::\n";
    let start = |scope: Value| {
        let mut start = json!({"headings":{"h1":2},"resourceCounters":{"figure":{"counter":6,"heading":{"h1":2}}}});
        if !scope.is_null() {
            start["numberingScope"] = scope;
        }
        BookStart::read(&start).unwrap()
    };
    assert!(start("document".into()).through);
    assert!(!start("chapter".into()).through && !start(Value::Null).through);
    assert_eq!(start("document".into()).to_value()["numberingScope"], "document");
    let shown = |scope: Value| {
        let doc = document(text, json!({}), &[]).with_start(Some(&start(scope)));
        let v = engine().compose(&doc).unwrap();
        words(v.page(0).unwrap()).join(" / ")
    };
    assert_eq!(shown("document".into()), "Hives / See Fig.\u{a0}7.");
    assert_eq!(shown(Value::Null), "Hives / See Fig.\u{a0}3.1.");
}

#[test]
fn the_tree_tells_the_last_line_number() {
    let own = |restart: &str| {
        json!({"lineNumbers":{"enabled":true,"fontFamily":"Open Sans","fontWeight":600,"interval":5,"count":"all",
            "restart":restart}})
    };
    let told = |start: Value, text: &str, own: Value| {
        let tree = after(start, text, own, &[]).document_tree();
        ["lastLineNumber", "lineNumberRestarted"].map(|k| tree.get(k).cloned())
    };
    let yes = Some(json!(true));
    assert_eq!(told(json!({}), STORY, json!({})), [None, None]);
    assert_eq!(told(json!({}), STORY, own("document")), [Some(json!(2)), None]);
    assert_eq!(told(json!({"lineNumber":30}), STORY, own("document")), [Some(json!(32)), None]);
    assert_eq!(told(json!({"lineNumber":30}), STORY, own("page")), [Some(json!(2)), yes.clone()]);
    let titled = format!("# Bees\n\n{STORY}");
    assert_eq!(told(json!({"lineNumber":30}), &titled, own("chapter")), [Some(json!(2)), yes]);
}

#[test]
fn a_box_deeper_than_its_page_is_a_warning_of_the_layout() {
    let own = json!({"page":{"width":px(400.),"height":px(260.),"margins":{"top":px(30.),"bottom":px(30.),
        "left":px(30.),"right":px(30.)}}});
    let tree = after(json!({}), ":::exercise{type=open lines=30}\nWhich one?\n:::", own, &[]).document_tree();
    let found = &tree["warnings"][0];
    assert_eq!(
        (&found["kind"], &found["pageIndex"], &found["columnIndex"]),
        (&json!("calloutOverflow"), &json!(0), &json!(0))
    );
    assert!(found["overflowPx"].as_f64().unwrap() > 0. && found.get("chapterIndex").is_none());
    let others = tree["contentWarnings"].as_array().into_iter().flatten();
    assert!(others.into_iter().all(|w| w["kind"] != "calloutOverflow"));
}

#[test]
fn the_tree_tells_how_a_character_grid_is_balanced() {
    let told = |balancing: Value, writing: &str| {
        let mut own = json!({"cjk":{"region":"japan","grid":{"enabled":true}},
            "layout":{"layoutType":"single","writingMode":writing}});
        own["headings"] = json!({"fontFamily":"Open Sans","fontWeight":600});
        if !balancing.is_null() {
            own["headings"]["balancing"] = balancing;
        }
        after(json!({}), STORY, own, &[]).document_tree().get("gridBalancing").cloned()
    };
    assert_eq!(told(Value::Null, "horizontal-tb"), Some(json!({"off":true})));
    assert_eq!(told(Value::Null, "vertical-rl"), None);
    assert_eq!(told(json!({"enabled":false}), "horizontal-tb"), None);
    assert_eq!(told(json!({"enabled":true}), "horizontal-tb"), None);
    assert_eq!(told(json!({"enabled":true,"gridLines":"off"}), "horizontal-tb"), Some(json!({"gridLines":"off"})));
    assert_eq!(after(json!({}), STORY, json!({}), &[]).document_tree().get("gridBalancing"), None);
}

#[test]
fn the_tree_lists_the_print_values_that_the_settings_do_not_have() {
    let palette = |over: bool| {
        json!([{"id":"ink","name":"Ink","value":{"hex":"#204060","model":"hex","overprint":over}},
            {"id":"red","name":"Red","value":{"hex":"#ff0000","model":"cmyk","cmyk":{"c":0,"m":100,"y":100,"k":0}}}])
    };
    let link = |id: &str, tint: f64| json!({"hex":"#000000","model":"hex","paletteId":id,"tint":tint});
    let table = json!({"id":"t","typeId":"table","kind":"table","createdAt":0,"updatedAt":0,
        "table":{"rows":[[{"content":"a","background":link("red", 50.)}]]}});
    let own = |over: bool| json!({"colorPalette":palette(over),"footer":{"elements":[{"kind":"box","id":"b","fill":link("ink", 50.)}]}});
    let part = json!({"part":{"number":"I","title":"First","palette":{"ink":"#804020"}}});
    let told = |start: &Value, over: bool, more: &[Value]| {
        after(start.clone(), STORY, own(over), more).document_tree().get("printColors").cloned()
    };
    let tinted = json!({"hex":"#ff8080","model":"cmyk","cmyk":{"c":0,"m":50,"y":50,"k":0},"paletteId":"red","tint":50});
    let over = |hex: &str| json!({"hex":hex,"model":"hex","overprint":true});
    assert_eq!(told(&json!({}), true, &[]), None);
    assert_eq!(told(&part, false, &[]), None);
    assert_eq!(told(&json!({}), false, std::slice::from_ref(&table)), Some(json!([tinted])));
    assert_eq!(told(&part, true, &[table]), Some(json!([tinted, over("#804020"), over("#c0a090")])));
}

/// A family in two files that share a letter, as the fonts of the web are.
fn slices(first: &[u8], second: &[u8], ranges: [&str; 2]) -> FontLibrary {
    let mut fonts = FontLibrary::new();
    for (data, range) in [first, second].into_iter().zip(ranges) {
        fonts.register(FontDescriptor::new("Sliced").unicode_range(range), data).unwrap();
    }
    fonts
}

#[test]
fn a_character_takes_the_last_file_that_has_it() {
    let own = json!({"bodyText":{"fontFamily":"Sliced","fontSize":px(18.),"lineHeight":px(24.),"fontWeight":400,
        "firstLineIndent":px(0.),"hyphenation":{"enabled":false}},"headings":{"fontFamily":"Sliced"}});
    let runs = |fonts: &FontLibrary, text: &str| {
        let v = postext_engine::Engine::with_fonts(fonts.clone()).compose(&document(text, own.clone(), &[])).unwrap();
        let line = &v.page(0).unwrap().fragments[0].lines[0].line;
        line.runs
            .iter()
            .filter(|r| !r.text.is_empty())
            .map(|r| (r.font.index(), line.text[r.text.clone()].to_owned()))
            .collect::<Vec<_>>()
    };
    let both = ["U+0000-00FF", "U+3000-9FFF"];
    let split = slices(LATIN, JAPANESE, both);
    assert_eq!(runs(&split, "bee本bee"), [(0, "bee".into()), (1, "本".into()), (0, "bee".into())]);
    // A file does not answer for a glyph that is out of its range.
    let first = split.get(split.select("Sliced", 400, false).unwrap()).unwrap();
    assert!(first.covers('本') && !first.covers('b'));
    let faces: Vec<_> = split.iter().collect();
    assert!(faces[0].1.covers('b') && !faces[0].1.covers('\u{2014}'));
    // The last one given wins, whatever the order of the ranges.
    let twice = slices(LATIN, LATIN, ["U+0000-00FF", "U+0062, U+65??"]);
    assert_eq!(runs(&twice, "bees"), [(1, "b".into()), (0, "ees".into())]);
}
