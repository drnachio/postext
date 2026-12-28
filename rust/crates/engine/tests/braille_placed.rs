//! The figures and the tables that a braille edition writes because the print
//! places them from a `:ref`. The pages are those of 1.x
//! (`rust/migration/braille-placed.ts`).
#![cfg(feature = "publication")]

use postext_engine::{
    CONFIG_VERSION, Chapter, ExportOptions, Inline, OpenOptions,
    publication::braille::{Code, Edition, Grade, ascii, translate},
};
use serde_json::{Value, json};

const CASES: &str = include_str!("../../../migration/braille-placed.json");

fn read(chapters: &[&str], lang: &str, config: Value, resources: &Value) -> Edition {
    let files: Vec<_> = (0..chapters.len()).map(|i| format!("{i}.md")).collect();
    let listed: Vec<_> = files.iter().map(|f| json!({"title":f,"file":f})).collect();
    let manifest = json!({"version":2,"id":"book","name":"Book","locale":lang,"configVersion":CONFIG_VERSION,
        "chapters":listed,"config":config,"resources":resources});
    let chapters = files.iter().zip(chapters).map(|(f, text)| Chapter::new(f.clone(), f.clone(), *text)).collect();
    let book = OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap();
    book.manuscript().unwrap().braille(&ExportOptions::default()).unwrap()
}
fn lines(edition: &Edition) -> Vec<Vec<String>> {
    edition.pages.iter().map(|p| p.iter().map(|l| ascii(l).trim_end().to_owned()).collect()).collect()
}
/// The words of a chapter in English, without the title page and the numbers
/// of the pages.
fn text(markdown: &str, resources: Value) -> String {
    let pages = lines(&read(&[markdown], "en", json!({}), &resources)).split_off(1);
    pages.iter().flat_map(|p| &p[..p.len() - 1]).flat_map(|l| l.split_whitespace()).collect::<Vec<_>>().join(" ")
}
fn cells(text: &str) -> String {
    ascii(&translate(text, Code::Ueb, Grade::Uncontracted).cells)
}

#[test]
fn cited_resources_have_the_pages_of_1x() {
    let data: Value = serde_json::from_str(CASES).unwrap();
    let cases = data["cases"].as_array().unwrap();
    assert_eq!(cases.len(), 36);
    for case in cases {
        let chapters: Vec<_> = case["chapters"].as_array().unwrap().iter().map(|c| c.as_str().unwrap()).collect();
        let edition = read(&chapters, case["lang"].as_str().unwrap(), case["config"].clone(), &data["resources"]);
        let (name, pages) = (&case["name"], lines(&edition));
        for (i, (page, theirs)) in pages.iter().zip(case["pages"].as_array().unwrap()).enumerate() {
            assert_eq!(json!(page), *theirs, "{name}, page {i}");
        }
        assert_eq!(pages.len(), case["pages"].as_array().unwrap().len(), "{name}");
        let notes: Vec<_> = edition.diagnostics.iter().map(|d| format!("{}: {}", d.code, d.message)).collect();
        assert_eq!(json!(notes), case["warnings"], "{name}");
        assert!(edition.to_brf().is_ok(), "{name}");
        assert!(edition.to_pef(&Default::default()).is_ok(), "{name}");
    }
}

fn map(more: Value) -> Value {
    let mut map = json!({"id":"map","typeId":"figure","kind":"bitmap","caption":"A map","note":"A source."});
    map.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    json!([map])
}
fn order(out: &str, words: &[&str]) {
    let at = |word: &&str| {
        assert_eq!(out.matches(&cells(word)).count(), 1, "{word}: {out}");
        out.find(&cells(word))
    };
    assert!(words.iter().map(at).is_sorted(), "{out}");
}

#[test]
fn a_cited_figure_is_written_once_where_the_text_has_a_place_for_it() {
    order(&text("One :ref{id=\"map\"}.\n\nTwo :ref{id=\"map\"}.", map(json!({}))), &["One", "A map", "source", "Two"]);
    let list = "- One :ref{id=\"map\"}\n- Two\n\nLast.";
    order(&text(list, map(json!({}))), &["One", "Two", "A map", "Last"]);
    let own = "One :ref{id=\"map\"}.\n\nTwo.\n\n::resource{id=\"map\"}\n\nLast.";
    order(&text(own, map(json!({}))), &["One", "Two", "A map", "source", "Last"]);
    // The print places it only where a block stands.
    let out = text("One :ref{id=\"map\"}.", map(json!({"placement":{"position":"here"}})));
    assert!(!out.contains(&cells("A map")), "{out}");
}

#[test]
fn an_image_is_described_where_it_stands() {
    let own = map(json!({"file":"p.png","altText":"Roads"}));
    let out = text("One.\n\n![Hills](p.png \"A title\")\n\nLast.", own);
    order(&out, &["One", "A title", "Hills", "Last"]);
    assert!(!out.contains(&cells("Roads")), "{out}");
}

#[test]
fn a_page_design_and_a_picture_without_words_are_told() {
    let codes = |markdown: &str, resources: &Value, config: Value| -> Vec<String> {
        read(&[markdown], "en", config, resources).diagnostics.iter().map(|d| d.message.clone()).collect()
    };
    let bare = json!([{"id":"map","typeId":"plain","kind":"bitmap"}]);
    let told = codes("One.\n\n::resource{id=\"map\"}", &bare, json!({}));
    assert!(told.len() == 1 && told[0].contains("\"map\" has no caption"), "{told:?}");
    let design = json!({"pageTemplates":[{"id":"t","frames":[{"name":"main","flow":true}],
        "decoration":{"elements":[{"id":"art","kind":"image","resourceId":"map"}]}}]});
    let page = "::::page{template=\"t\"}\nFlow.\n::::";
    let told = codes(page, &map(json!({"altText":"Roads"})), design.clone());
    assert!(told.len() == 1 && told[0].starts_with("The pictures of the design"), "{told:?}");
    assert!(codes(page, &map(json!({})), design).is_empty());
}

/// The runs of the first block, each with its reading or its object.
fn runs(markdown: &str) -> Vec<(String, String)> {
    let manifest = json!({"version":2,"id":"book","name":"Book","locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"title":"A","file":"a.md"}],"config":{},"resources":[]});
    let chapters = vec![Chapter::new("a.md", "A", markdown)];
    let book = OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap();
    let book = book.manuscript().unwrap();
    let text = &book.chapter(0).unwrap().block(0).unwrap().text;
    let role = |role: &Inline| match role {
        Inline::Text => String::new(),
        Inline::Ruby(reading, group) => format!("{}{reading}", if *group { "=" } else { "" }),
        Inline::Object(kind, label) => format!("{kind} {label}"),
        Inline::Footnote(id) => format!("^{id}"),
        Inline::Reference(id) => format!("@{id}"),
        other => format!("{other:?}"),
    };
    let shown = |value: &str| value.chars().filter(|c| !matches!(c, '\u{e000}'..='\u{f8ff}' | '\u{2063}')).collect();
    text.runs().map(|(span, value)| (shown(value), role(&span.role))).collect()
}

#[test]
fn the_base_of_a_reading_keeps_its_chips_and_notes() {
    let is = |markdown: &str, expected: &[(&str, &str)]| {
        let found = runs(markdown);
        let found: Vec<_> = found.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        assert_eq!(found, expected, "{markdown}");
    };
    // A group has its reading over the first words. The others are text.
    let group = [("A ", ""), ("x", "=yo"), ("", "chip key"), ("y", ""), ("", "^n"), ("z b", "")];
    is("A :ruby[x:chip[key]y[^n]z]{rt=\"yo\"} b", &group);
    is(":ruby[:chip[k] word]{rt=\"yo\"}", &[("", "chip k"), (" word", "=yo")]);
    is(":ruby[:chip[k]]{rt=\"x\"}", &[("", "chip k")]);
    // An object counts as one sign when each sign has its reading.
    is(":ruby[漢[^n]字]{rt=\"a x b\"}", &[("漢", "a"), ("", "^n"), ("字", "b")]);
    is("{漢[^n]字|a|x|b}", &[("漢", "a"), ("", "^n"), ("字", "b")]);
    is(":ruby[漢[^n]字]{rt=\"a b\"}", &[("漢", "=a b"), ("", "^n"), ("字", "")]);
    is(":ruby[see :ref{id=\"a\"}]{rt=\"yo\"}", &[("see ", "=yo"), ("", "@a")]);
    // Without an object nothing changes.
    is(":ruby[漢字]{rt=\"a b\"}", &[("漢", "a"), ("字", "b")]);
}

#[test]
fn the_words_of_a_sign_without_a_picture_are_read() {
    let found = runs("A :icon[x :chip[key] *y* [^n]]{id=\"none\"} b");
    let words: String = found.iter().map(|(value, _)| value.as_str()).collect();
    assert_eq!(words, "A :icon[x  y ]{id=\"none\"} b");
    let objects: Vec<_> = found.iter().filter(|(value, _)| value.is_empty()).map(|(_, role)| role.as_str()).collect();
    assert_eq!(objects, ["chip key", "^n"]);
}
