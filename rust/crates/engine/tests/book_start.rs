//! A book that goes on from a longer one: what it takes from its start, and
//! when it does not.
#[path = "common/pages.rs"]
mod pages;

use postext_engine::{BookStart, CONFIG_VERSION, Chapter, Document, OpenOptions};
use serde_json::{Value, json};

fn book(start: Value) -> Document {
    let mut manifest = json!({"id":"s","name":"Start","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":[{"file":"a.md","title":"A"},{"file":"b.md","title":"B"}],"config":pages::config(json!({
            "headings":{"fontFamily":"Open Sans","fontWeight":600,"levels":[{"level":1,"numberingTemplate":"{1}. "}]},
        })),"resources":[]});
    manifest["config"]["page"]["margins"]["mirror"] = true.into();
    if !start.is_null() {
        manifest["start"] = start;
    }
    let chapters = vec![
        Chapter::new("a.md", "A", "# One\n\nText of the first chapter.\n"),
        Chapter::new("b.md", "B", "# Two\n\nText of the second chapter.\n"),
    ];
    OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap()
}

#[test]
fn a_start_keeps_the_fields_it_can_read() {
    let read = |v: Value| BookStart::read(&v);
    assert_eq!(read(json!({})), None);
    assert_eq!(
        read(json!({"pageIndexOffset":-1,"footnoteNumber":"3","afterPartPage":"yes","part":{"number":2}})),
        None
    );
    let start = read(json!({
        "pageIndexOffset": 3.8, "headings": {"h2": 4.2}, "pageNumbering": {"format": " ", "startAt": 9.5},
        "resourceNumbers": {"a": {"number": "2.1", "typeId": "figure"}, "b": {"number": 3, "typeId": "figure"}},
        "part": {"number": "I", "title": "First", "palette": {"main": "#123456", "x": 3}, "style": " wide "},
    }))
    .unwrap();
    let levels = |h2: u32| json!({"h1": 0, "h2": h2, "h3": 0, "h4": 0, "h5": 0, "h6": 0});
    let whole = json!({
        "pageIndexOffset": 3, "headings": levels(4), "pageNumbering": {"startAt": 9},
        "resourceNumbers": {"a": {"number": "2.1", "typeId": "figure", "heading": levels(0)}},
        "part": {"number": "I", "title": "First", "palette": {"main": "#123456"}, "style": "wide"},
    });
    assert_eq!(start.to_value(), whole);
    assert_eq!(read(whole), Some(start));
}

#[test]
fn the_first_page_falls_on_the_side_that_the_pages_before_leave() {
    let engine = pages::engine();
    let start = json!({"pageIndexOffset":1,"pageNumbering":{"startAt":58},"headings":{"h1":3}});
    let view = engine.compose(&book(start.clone())).unwrap();
    let plain = engine.compose(&book(Value::Null)).unwrap();
    // The chapters open on a recto, so the first page stays blank.
    assert_eq!(view.page_count(), plain.page_count() + 1);
    assert!(view.page(0).unwrap().blank_reason.is_some());
    assert_eq!(&*view.page(1).unwrap().label, "59");
    let heading = view.page(1).unwrap().fragments[0].lines[0].text().to_owned();
    assert!(heading.starts_with("4."), "{heading}");
    // A verso stands beside the page after it.
    let pair = view.spread(0).unwrap();
    assert_eq!((pair.left.unwrap().index, pair.right.unwrap().index), (0, 1));
    let shown: usize = (0..view.spread_count())
        .filter_map(|n| view.spread(n))
        .map(|s| usize::from(s.left.is_some()) + usize::from(s.right.is_some()))
        .sum();
    assert_eq!(shown, view.page_count());

    // The start belongs to the first chapter of the book.
    let second = book(start.clone()).select_chapters(&[1]).unwrap();
    assert_eq!(second.start(), None);
    assert_eq!(&*engine.compose(&second).unwrap().page(0).unwrap().label, "1");
    let first = book(start.clone()).select_chapters(&[0]).unwrap();
    assert!(first.start().is_some());

    // One given by hand is that of the manifest.
    let given = book(Value::Null).with_start(BookStart::read(&start).as_ref());
    let same = engine.compose(&given).unwrap();
    assert!(same.pages().eq(view.pages()));
    assert_eq!(given.with_start(None).start(), None);
}

#[test]
fn the_document_tree_tells_what_the_book_goes_on_from() {
    let engine = pages::engine();
    let part = json!({"number":"II","title":"Second","palette":{"main":"#aa2200"}});
    let start = json!({"pageIndexOffset":1,"headings":{"h1":3},"part":part,"afterPartPage":true});
    let tree = engine.compose(&book(start)).unwrap().document_tree();
    let names = ["pageIndexOffset", "chapterOrdinalOffset", "partStart", "afterPartPage"];
    assert_eq!(names.map(|k| tree[k].clone()), [json!(1), json!(3), part, json!(true)]);
    let tree = engine.compose(&book(json!({"pageIndexOffset":0,"footnoteNumber":2}))).unwrap().document_tree();
    assert!(names.iter().all(|k| tree.get(k).is_none()));
}

#[cfg(feature = "publication")]
#[test]
fn readers_and_exchange_files_keep_the_side_of_each_page() {
    use postext_engine::Format;
    let engine = pages::engine();
    let export = |start: Value, format, name: &str| {
        let file = engine.compose(&book(start)).unwrap().export(format).unwrap();
        let all = postext_compress::unzip(&file.bytes, 0).unwrap();
        let of = |m: &postext_compress::ZipEntryOutput| String::from_utf8_lossy(&m.name).contains(name);
        all.iter().filter(|m| of(m)).map(|m| String::from_utf8_lossy(&m.data).into_owned()).collect::<Vec<_>>()
    };
    let side = |start| {
        let package = export(start, Format::EpubFixed, ".opf").remove(0);
        let at = package.find("page-spread-").unwrap();
        package[at..].split('"').next().unwrap().to_owned()
    };
    assert_eq!(side(Value::Null), "page-spread-right");
    assert_eq!(side(json!({"pageIndexOffset":1})), "page-spread-left");
    assert_eq!(side(json!({"pageIndexOffset":2})), "page-spread-right");
    // Pages of the first spread.
    let first = |start| export(start, Format::Idml, "/Spread_")[0].matches("<Page ").count();
    assert_eq!(first(Value::Null), 1);
    assert_eq!(first(json!({"pageIndexOffset":1})), 2);
}
