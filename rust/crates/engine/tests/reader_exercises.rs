//! Exercises that readers answer in HTML pages and EPUB books.
#![cfg(feature = "publication")]
use postext_compress::unzip;
use postext_engine::{Chapter, Document, Engine, Format, Snapshot};
use serde_json::{Value, json};

const ALL: [Format; 4] = [Format::Html, Format::HtmlReflowable, Format::Epub, Format::EpubFixed];
const NATURE: &str = "# Nature\n\n:::exercise\nPick a plant.\n\n- [x] Moss\n- [ ] Wolf\n:::\n\n\
    :::exercise {type=gaps #bird}\nComplete.\n\n1. A [[parrot]] sings.\n2. A [[cat]] eats.\n:::\n";
const SEAS: &str =
    "# Seas\n\n:::exercise {type=truefalse}\nTrue or false?\n\n- [x] Fish swim.\n- [ ] Whales sing.\n:::\n";
const PLAIN: &str = "# Rivers\n\nNothing to answer.\n";

fn compose(chapters: &[&str], config: Value) -> Snapshot {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let chapters =
        chapters.iter().enumerate().map(|(i, text)| Chapter::new(format!("{i}.md"), "", *text)).collect::<Vec<_>>();
    engine.compose(&Document::book("Book", "en", chapters, config).unwrap()).unwrap()
}
/// The files of a publication. A page of HTML is one file.
fn files(s: &Snapshot, format: Format) -> Vec<(String, String)> {
    let bytes = s.export(format).unwrap().bytes;
    if matches!(format, Format::Html | Format::HtmlReflowable) {
        return vec![("page.html".into(), String::from_utf8(bytes).unwrap())];
    }
    let files = unzip(&bytes, 16_000_000).unwrap().into_iter();
    files.filter_map(|m| Some((String::from_utf8(m.name).ok()?, String::from_utf8(m.data).ok()?))).collect()
}
fn records(page: &str) -> Vec<Value> {
    let parts = page.split("<script type=\"application/json\"").skip(1);
    parts
        .filter_map(|p| serde_json::from_str::<Value>(&p[p.find('>')? + 1..p.find("</script>")?]).ok())
        .filter(|v| v["exercises"].is_array())
        .collect()
}
fn slots<'a>(page: &'a str, key: &str) -> Vec<&'a str> {
    page.split("<span class=\"pt-ex-slot").skip(1).filter(|s| s.contains(&format!("data-pt-slot=\"{key}\""))).collect()
}

#[test]
fn every_reader_has_the_records_the_controls_and_one_script() {
    let s = compose(&[NATURE, PLAIN, SEAS], json!({}));
    for format in ALL {
        let files = files(&s, format);
        let pages: Vec<_> = files.iter().filter(|(_, text)| !records(text).is_empty()).collect();
        let all: Vec<_> = pages.iter().flat_map(|(_, text)| records(text)).collect();
        let kinds: Vec<_> = all.iter().flat_map(|r| r["exercises"].as_array().unwrap()).map(|e| &e["kind"]).collect();
        assert_eq!(kinds, ["choice", "gaps", "truefalse"], "{format:?}");
        let text = files.iter().map(|(_, text)| text.as_str()).collect::<String>();
        for key in ["q1o1", "q1o2", "g1", "g2", "tf1t", "tf1f", "tf2t", "tf2f"] {
            assert_eq!(slots(&text, key).len(), 1, "{format:?} {key}");
        }
        assert_eq!(text.matches("window.PostextExercises =").count(), 1, "{format:?}");
        if matches!(format, Format::Epub | Format::EpubFixed) {
            let of = |name: &str| &files.iter().find(|(n, _)| n.ends_with(name)).unwrap().1;
            let package = of(".opf");
            assert_eq!(package.matches("application/javascript").count(), 1, "{package}");
            assert_eq!(package.matches("scripted").count(), pages.len(), "{format:?}");
            assert!(pages.iter().all(|(_, text)| text.contains("scripts/exercises.js")));
            // Each chapter keeps its answers under a name of its own.
            let keys: std::collections::BTreeSet<_> =
                text.split("data-storage-key=\"").skip(1).map(|s| &s[..s.find('"').unwrap()]).collect();
            assert_eq!(keys.len(), 2, "{keys:?}");
        }
    }
}

#[test]
fn a_reflowable_page_writes_each_label_once() {
    let page = &files(&compose(&[NATURE, SEAS], json!({})), Format::HtmlReflowable)[0].1;
    let slot = slots(page, "q1o1")[0];
    let words = |html: &str| {
        let mut out = String::new();
        let mut tag = true;
        html.chars().for_each(|c| match c {
            '<' => tag = true,
            '>' => tag = false,
            c if !tag => out.push(c),
            _ => (),
        });
        out.split_whitespace().collect::<Vec<_>>().join(" ")
    };
    assert_eq!(words(&slot[..slot.find("</p>").unwrap()]), "a) Moss");
    let line = page.rfind("Fish swim.").unwrap();
    assert_eq!(words(&format!("<b>{}", &page[line..][..page[line..].find("</p>").unwrap()])), "Fish swim. T F");
}

#[test]
fn a_fixed_page_puts_the_controls_on_the_printed_boxes() {
    let s = compose(&[SEAS], json!({}));
    let ex = &s.exercises().all()[0];
    let fields = s.fields(ex.start).unwrap();
    assert_eq!(fields.iter().map(|f| f.key).collect::<Vec<_>>(), ["tf1t", "tf1f", "tf2t", "tf2f"]);
    // A box is about as wide as tall, and those of an answer do not touch.
    for f in &fields {
        assert!(f.bounds.width < 2. * f.size && f.bounds.height < 2. * f.size, "{:?}", f.bounds);
        assert_eq!(s.field_at(0, f.bounds.center()).unwrap().key, f.key);
    }
    assert!(fields[0].bounds.right() < fields[1].bounds.x);
    assert_eq!(fields[0].bounds.x, fields[2].bounds.x);
}

#[test]
fn a_book_that_keeps_its_answers_does_not_tell_them() {
    let s = compose(&[NATURE], json!({"exercises":{"digital":{"keys":"omit"}}}));
    for format in ALL {
        for (name, text) in files(&s, format) {
            assert!(!text.contains("parrot") && !text.contains("\"correct\":["), "{format:?} {name}");
        }
    }
}

#[test]
fn nothing_is_added_when_nobody_can_answer() {
    let still = json!({"exercises":{"digital":{"interactive":false}}});
    for s in [compose(&[PLAIN], json!({})), compose(&[NATURE], still)] {
        for format in ALL {
            for (name, text) in files(&s, format) {
                let quiet = !text.contains("<script") && !text.contains("exercises.js") && !text.contains("pt-ex-slot");
                assert!(quiet && !text.contains("PostextExercises"), "{format:?} {name}");
            }
        }
    }
}
