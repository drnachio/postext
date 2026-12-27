//! Settings whose effect a reader sees only in some scripts. The reference
//! trees of 1.x with the pinned faces are in `migration/tree`.
use postext_engine::{CONFIG_VERSION, Chapter, Engine, FontDescriptor, OpenOptions};
use serde_json::{Value, json};

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../");

fn tree(locale: &str, faces: &[(&str, &str, bool)], markdown: &str, config: Value) -> Value {
    let mut engine = Engine::new();
    for (family, file, italic) in faces {
        let bytes = std::fs::read(format!("{ROOT}{file}")).unwrap();
        engine.register_font(FontDescriptor::new(*family).style(400, *italic), bytes).unwrap();
    }
    let manifest = json!({"id":"t","name":"T","version":2,"locale":locale,"configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":[]});
    let chapter = Chapter::new("a.md", "A", markdown);
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap();
    engine.compose(&doc).unwrap().document_tree()
}

fn blocks(tree: &Value) -> Vec<&Value> {
    let pages = tree["pages"].as_array().unwrap().iter();
    pages.flat_map(|p| p["columns"].as_array().unwrap()).flat_map(|c| c["blocks"].as_array().unwrap()).collect()
}

const AMIRI: &str = "apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf";
const LATIN: &str = "packages/postext-cli/fonts/EBGaramond-400.ttf";
const UPRIGHT: &str = "packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf";

#[test]
fn arabic_words_stand_in_a_slanted_text_and_latin_words_lean() {
    let faces = [("Amiri", AMIRI, false), ("Amiri", AMIRI, true)];
    let config = json!({"bodyText":{"fontFamily":"Amiri","blockquote":{"italic":true}},
        "headings":{"fontFamily":"Amiri"},"header":{"elements":[]},"footer":{"elements":[]}});
    let tree = tree("ar", &faces, "> يوزع النص Postext على *أعمدة* متساوية\n", config);
    let quote = blocks(&tree)[0];
    let base = quote["fontString"].as_str().unwrap();
    assert!(base.starts_with("italic"), "{base}");
    let mut seen = [0, 0];
    for s in quote["lines"][0]["segments"].as_array().unwrap().iter().filter(|s| s["kind"] == "text") {
        let words = s["text"].as_str().unwrap();
        let latin = words.is_ascii();
        let own = s["fontString"].as_str().or(quote["boldFontString"].as_str().filter(|_| s["bold"] == true));
        assert_eq!(own.unwrap_or(base).contains("italic"), latin, "{s}");
        seen[usize::from(latin)] += 1;
    }
    assert!(seen[0] >= 4 && seen[1] == 1, "{seen:?}");
}

#[test]
fn a_blank_in_the_call_of_a_note_neither_stretches_nor_parts_the_line() {
    let words = "one two three four five six seven eight nine ten ".repeat(4);
    let text = format!("{words}call[^a] {words}\n\n[^a]: {words}\n");
    let faces = [("EB Garamond", LATIN, false), ("Open Sans", LATIN, false)];
    let config = json!({"footnotes":{"markerTemplate":"{n}. "},"header":{"elements":[]},"footer":{"elements":[]},
        "layout":{"layoutType":"double"}});
    let tree = tree("en", &faces, &text, config);
    let lines: Vec<_> = blocks(&tree).into_iter().flat_map(|b| b["lines"].as_array().unwrap()).collect();
    let line = lines.iter().find(|l| l["text"].as_str().unwrap().contains("call")).unwrap();
    assert!(line["text"].as_str().unwrap().contains("call1. "), "{}", line["text"]);
    let calls = line["segments"].as_array().unwrap().iter().filter(|s| s["footnoteId"] == "a");
    assert_eq!(calls.map(|s| s["text"].as_str().unwrap()).collect::<Vec<_>>(), ["1. "]);
    // The number of the note keeps the width of its blank on a justified line.
    let floats = tree["pages"][0]["floats"].as_array().unwrap();
    let note = floats.iter().find(|b| b["lines"][0]["text"].as_str().is_some_and(|t| t.starts_with("1. "))).unwrap();
    let parts = note["lines"][0]["segments"].as_array().unwrap();
    let blanks: Vec<_> = parts.iter().filter(|s| s["kind"] == "space").map(|s| s["width"].as_f64().unwrap()).collect();
    assert!(blanks[0] < blanks[2] * 0.8, "{blanks:?}");
}

#[test]
fn the_band_of_a_heading_and_the_blank_of_a_mark_hold_in_vertical_text() {
    let faces = [("Noto Serif JP", UPRIGHT, false)];
    let config = |span: u32, mark: &str| {
        json!({"bodyText":{"fontFamily":"Noto Serif JP"},"unorderedLists":{"bulletChar":mark},
        "headings":{"fontFamily":"Noto Serif JP","levels":[{"level":1,"lineSpan":span}]},
        "layout":{"layoutType":"single","writingMode":"vertical-rl"},
        "header":{"elements":[]},"footer":{"elements":[]}})
    };
    let text = "# 日本\n\n- 日本日本\n";
    let long = tree("ja", &faces, text, config(400, "-"));
    let column = &long["pages"][0]["columns"][0];
    assert_eq!(column["blocks"][0]["bbox"]["height"], column["bbox"]["height"]);
    assert_eq!(column["availableHeight"], 0.);
    let start = |mark: &str| {
        let tree = tree("ja", &faces, text, config(2, mark));
        let item = blocks(&tree)[1].clone();
        assert_eq!(item["bulletText"], mark);
        item["lines"][0]["bbox"]["x"].as_f64().unwrap()
    };
    assert!(start("- ") > start("-") + 1.);
}
