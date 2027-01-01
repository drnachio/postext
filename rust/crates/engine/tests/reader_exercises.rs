//! Exercises that readers answer in HTML pages and EPUB books.
#![cfg(feature = "publication")]
use postext_compress::unzip;
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, ExportOptions, Format, Snapshot, publication::HtmlVersion,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const ALL: [Format; 4] = [Format::Html, Format::HtmlReflowable, Format::Epub, Format::EpubFixed];
const NATURE: &str = "# Nature\n\n:::exercise\nPick a plant.\n\n- [x] Moss\n- [ ] Wolf\n:::\n\n\
    :::exercise {type=gaps #bird}\nComplete.\n\n1. A [[parrot]] sings.\n2. A [[cat]] eats.\n:::\n";
const SEAS: &str =
    "# Seas\n\n:::exercise {type=truefalse}\nTrue or false?\n\n- [x] Fish swim.\n- [ ] Whales sing.\n:::\n";
const PLAIN: &str = "# Rivers\n\nNothing to answer.\n";

const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");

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

#[test]
fn the_answer_key_is_complete_when_the_book_keeps_its_answers() {
    let config = json!({"exercises":{"digital":{"keys":"omit","passingScore":50}}});
    let key = compose(&[NATURE, SEAS], config).answer_key();
    assert_eq!((&key["version"], &key["passingScore"]), (&json!(1), &json!(50)));
    let of = |i: usize| &key["exercises"][i];
    assert_eq!(key["exercises"].as_array().unwrap().len(), 3);
    assert_eq!((&of(0)["chapter"], &of(0)["key"]), (&json!(0), &json!("a) Moss")));
    assert_eq!(of(0)["slots"][0]["correct"], json!([1]));
    assert_eq!((&of(1)["anchor"], &of(1)["slots"][1]["accept"]), (&json!("bird"), &json!(["cat"])));
    assert_eq!((&of(2)["chapter"], &of(2)["trueFalse"]), (&json!(1), &json!(["T", "F"])));
    assert_eq!(compose(&[PLAIN], json!({})).answer_key(), json!({"version":1,"exercises":[]}));
}

/// The two versions of a book with a picture that both have, one that the
/// first lacks and an exercise of the second.
fn versions() -> (Document, Vec<(String, Snapshot)>) {
    let text = "# Notes\n\nShared text.\n\n::resource{id=\"dot\"}\n\n:::when{teacher}\nOnly for teachers.\n\n\
        :::exercise\nPick a plant.\n\n- [x] Moss\n- [ ] Wolf\n:::\n:::\n\nThe end.\n";
    let config = json!({"conditions":{
        "axes":{"audience":{"values":["student","teacher"],"labels":{"student":"Class book","teacher":"Answer book"}}},
        "variants":{"student":{"audience":"student"},"teacher":{"audience":"teacher"}}}});
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let manifest = json!({"version":2,"id":"t","name":"T","locale":"en","configVersion":postext_engine::CONFIG_VERSION,
        "config":config,"chapters":[{"title":"Notes","file":"1.md"}],"resources":[{"id":"dot","kind":"bitmap",
        "typeId":"figure","altText":"A dot","file":"dot.png","width":64,"height":84,"placement":{}}]})
    .to_string();
    let files = [("1.md", text.as_bytes()), ("dot.png", PNG), ("preset.json", manifest.as_bytes())];
    let files: BTreeMap<_, _> = files.into_iter().map(|(name, s)| (name.to_owned(), Arc::<[u8]>::from(s))).collect();
    let doc = postext_engine::OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let views = ["student", "teacher"]
        .map(|name| (doc.variant_label(name), engine.compose(&doc.with_variant(name).unwrap()).unwrap()));
    (doc, views.into())
}

#[test]
fn a_page_can_have_every_version_of_a_book() {
    let (doc, views) = versions();
    assert_eq!(doc.variant_label("student"), "Class book");
    assert_eq!(doc.variant_label("other"), "other");
    let all: Vec<_> = ["student", "teacher"]
        .iter()
        .zip(&views)
        .map(|(name, (label, view))| HtmlVersion { name, label, view })
        .collect();
    let (options, cancel) = (ExportOptions::default(), CancellationToken::new());
    let write =
        |all: &[HtmlVersion], initial, format| HtmlVersion::publish(all, initial, format, &options, &cancel, |_| {});
    for format in [Format::Html, Format::HtmlReflowable] {
        let mut page = write(&all, None, format).unwrap();
        let html = String::from_utf8(page.bytes.clone()).unwrap();
        let (first, other) = html.split_once("<template data-pt-version=\"teacher\">").unwrap();
        assert!(!first.contains("Only for teachers") && other.contains("Only for teachers"), "{format:?}");
        assert!(first.contains("<option value=\"student\" selected>Class book</option>"));
        assert!(first.contains("<option value=\"teacher\">Answer book</option>"));
        // The picture is there once.
        assert_eq!(html.matches("data:image/png").count(), 1, "{format:?}");
        assert!(first.contains("#pt-asset-0\"") && other.contains("=\"pt-asset:0\""));
        assert!(html.contains("postext:versionleave', function () { if (off) off();"));
        let data = html.split_once("id=\"pt-versions-data\">").unwrap().1;
        let data: Value = serde_json::from_str(&data[..data.find("</script>").unwrap()]).unwrap();
        // The places are those of the text of the author in both.
        let start = |i: usize| data["versions"][i]["pages"].as_array().unwrap().last().unwrap()[1].as_u64().unwrap();
        assert_eq!(start(0), start(1), "{format:?}");

        page.detach("assets").unwrap();
        let html = String::from_utf8(page.bytes).unwrap();
        assert!(!html.contains("data:image"));
        let pages = html.split_once("<script").unwrap().0;
        assert!(!pages.contains("#pt-asset-") && !pages.contains("pt-asset:"));
        assert_eq!(html.matches(".png\"").count(), 2);

        let html = String::from_utf8(write(&all, Some("teacher"), format).unwrap().bytes).unwrap();
        assert!(html.contains("<template data-pt-version=\"student\">"));
        assert!(html.find("value=\"student\"").unwrap() < html.find("value=\"teacher\" selected").unwrap());
    }
    assert!(write(&all, Some("parent"), Format::Html).is_err() && write(&[], None, Format::Html).is_err());
    assert!(write(&[all[0], all[0]], None, Format::Html).is_err() && write(&all, None, Format::Epub).is_err());
    let alone = write(&all[..1], None, Format::Html).unwrap();
    assert_eq!(alone.bytes, views[0].1.export(Format::Html).unwrap().bytes);
}

#[test]
fn the_cells_and_the_following_paragraph_each_have_one_control() {
    let source = ":::exercise\nFill the column.\n\n| Country | Capital |\n| --- | --- |\n| France | [[Paris]] |\n| Italy | [[Rome]] |\n\nSpain has [[Madrid]].\n:::";
    let view = compose(&[source], json!({"exercises":{"digital":{"keys":"omit"}}}));
    for format in ALL {
        let pages = files(&view, format);
        let all = pages.iter().map(|(_, s)| s.as_str()).collect::<String>();
        for key in ["g1", "g2", "g3"] {
            let count = all.matches(&format!("data-pt-slot=\"{key}\"")).count();
            assert_eq!(count, 1, "{format:?} {key}");
        }
        let items: Vec<_> = records(&all);
        assert_eq!(items.len(), 1, "{format:?}");
        let e = &items[0]["exercises"][0];
        assert_eq!(e["slots"].as_array().unwrap().len(), 3);
        assert_eq!(e["key"], "");
        assert!(e["slots"].as_array().unwrap().iter().all(|s| s.get("accept").is_none()));
        for answer in ["Paris", "Rome", "Madrid"] {
            assert!(!all.contains(answer), "{format:?} {answer}");
        }
    }
    let bank = source.replace(":::exercise", ":::exercise{bank=true}");
    let view = compose(&[&bank], json!({"exercises":{"digital":{"keys":"omit"}}}));
    for format in ALL {
        let pages = files(&view, format);
        let all = pages.iter().map(|(_, s)| s.as_str()).collect::<String>();
        for word in ["Paris", "Rome", "Madrid"] {
            // The fixed page also names the entire bank in aria-label.
            assert_eq!(
                all.matches(&format!(">{word}</span>")).count(),
                1,
                "{format:?} {word} appears only in the bank"
            );
            let fixed = matches!(format, Format::Html | Format::EpubFixed);
            assert_eq!(all.matches(word).count(), 1 + usize::from(fixed), "{format:?} {word}");
        }
    }
}
