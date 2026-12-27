//! What 1.x reports about the pages of some small books. See
//! `migration/findings/books.py`.
use postext_engine::{Engine, OpenOptions, quality::Finding};
use serde_json::Value;
use std::{collections::BTreeMap, sync::Arc};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const BOOKS: &str = include_str!("../../../migration/findings/books.json");

/// Books that are composed in another way, on purpose. In `unplaced` the
/// second box has no column left once a section of one column begins: 1.x
/// leaves it out, and here it gets a page, which is told to have no text.
const APART: &[&str] = &["unplaced"];

type Row = (String, String, usize, Option<String>);

/// The words of a finding without its page, which is compared apart.
fn unpaged(message: &str) -> String {
    let Some((words, place)) = message.rsplit_once(" (page ") else { return message.into() };
    format!("{words} ({}", place.split_once(", ").map_or("", |(_, rest)| rest))
}

fn stored(book: &Value) -> Vec<Row> {
    let row = |f: &Value| {
        let line = f["at"].as_str().unwrap().rsplit(':').next().unwrap().parse().unwrap();
        let page = f["page"].as_str().map(str::to_owned);
        (f["kind"].as_str().unwrap().into(), unpaged(f["message"].as_str().unwrap()), line, page)
    };
    book["findings"].as_array().unwrap().iter().map(row).collect()
}

fn composed(engine: &mut Engine, book: &Value, kinds: &[&str]) -> Vec<Row> {
    let files = book["files"].as_object().unwrap();
    let text = files["1.md"].as_str().unwrap();
    let files: BTreeMap<String, Arc<[u8]>> =
        files.iter().map(|(name, s)| (name.clone(), s.as_str().unwrap().as_bytes().into())).collect();
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let view = engine.compose(&doc).unwrap();
    let row = |f: Finding| {
        // The source is told in UTF-16 units.
        let start = f.details["sourceStart"].as_u64().unwrap() as usize;
        let line = 1 + text.encode_utf16().take(start).filter(|&c| c == 10).count();
        (f.kind().to_owned(), unpaged(&f.message()), line, f.page().map(|n| view.page(n).unwrap().label.to_string()))
    };
    view.findings().into_iter().filter(|f| kinds.contains(&f.kind())).map(row).collect()
}

#[test]
fn small_books_report_the_same_as_in_1_x() {
    let all: Value = serde_json::from_str(BOOKS).unwrap();
    let kinds: Vec<&str> = all["kinds"].as_array().unwrap().iter().map(|k| k.as_str().unwrap()).collect();
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let mut wrong = vec![];
    for book in all["books"].as_array().unwrap() {
        let name = book["name"].as_str().unwrap();
        let (mut own, mut expected) = (composed(&mut engine, book, &kinds), stored(book));
        own.sort();
        expected.sort();
        if APART.contains(&name) {
            let of = |rows: &[Row]| rows.iter().map(|r| (r.0.clone(), r.2)).collect::<Vec<_>>();
            assert_eq!(of(&expected), [("unplaced".to_owned(), 38)], "{name}");
            assert_eq!(of(&own), [("afterText".to_owned(), 38)], "{name}");
            assert_eq!(own[0].3.as_deref(), Some("2"), "{name}");
            continue;
        }
        // Here an exercise laid over a page has the page that 1.x misses.
        for (own, known) in own.iter_mut().zip(&expected) {
            if known.0 == "exerciseNoAnswer" && known.3.is_none() {
                own.3 = None;
            }
        }
        if own != expected {
            wrong.push(format!("{name}\n  native: {own:#?}\n  1.x: {expected:#?}"));
        }
    }
    assert!(wrong.is_empty(), "{} books:\n{}", wrong.len(), wrong.join("\n\n"));
}
