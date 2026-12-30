//! Numbers beside the lines of verse and prose.
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, document, engine, px, view};
use postext_engine::{
    Edit, Page, Snapshot,
    vdt::{Decoration, DecorationSource},
};
use serde_json::{Value, json};

const POEM: &str = "One bee over the wall\nTwo bees in the hall\nThree bees and a very long line of verse that goes on and turns over at the end of the measure\n\nFour bees at the door\nFive bees on the floor";

fn settings(own: Value) -> Value {
    let mut numbers = json!({"enabled":true,"fontFamily":"Open Sans","fontWeight":600,"position":"left"});
    for (key, value) in own.as_object().unwrap() {
        numbers[key] = value.clone();
    }
    json!({"lineNumbers":numbers})
}
fn numbers(page: &Page) -> Vec<(String, f64)> {
    let all = page.decorations.iter().zip(page.decoration_sources.iter());
    all.filter_map(|(d, s)| match (d, s) {
        (Decoration::Text(l), DecorationSource::LineNumber) => Some((l.text().to_owned(), l.bounds.right())),
        _ => None,
    })
    .collect()
}
fn labels(v: &Snapshot) -> String {
    v.pages().flat_map(numbers).map(|n| n.0).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_line_of_verse_counts_once_however_it_turns() {
    let poem = |fence: &str| format!("{STORY}\n\n:::verse{fence}\n{POEM}\n:::");
    let every = settings(json!({"interval":1}));
    assert_eq!(labels(&view(&poem(""), every.clone(), &[])), "1 2 3 4 5");
    assert_eq!(labels(&view(&poem("{numbered=false}"), every.clone(), &[])), "");
    assert_eq!(labels(&view(&poem("{lineStart=10}"), every, &[])), "10 11 12 13 14");
    let pairs = settings(json!({"interval":2,"numberFirst":true}));
    assert_eq!(labels(&view(&poem(""), pairs.clone(), &[])), "1 2 4");
    assert_eq!(labels(&view(&poem("{interval=3}"), pairs, &[])), "1 3");
}

#[test]
fn printed_numbers_point_to_their_own_rows_across_columns_and_pages() {
    let source = (1..=64).map(|i| format!("Row {i}")).collect::<Vec<_>>().join("\n");
    let mut own = settings(json!({"interval":2,"numberFirst":true}));
    own["layout"] = json!({"layoutType":"double"});
    let book = view(&format!(":::verse{{align=start}}\n{source}\n:::"), own, &[]);
    let mut seen = Vec::new();
    let mut columns = std::collections::BTreeSet::new();
    for page in book.pages() {
        let wire = book.page_tree(page.index).unwrap();
        let marks = wire["lineNumberMarks"].as_array().map(Vec::as_slice).unwrap_or_default();
        assert_eq!(marks.len(), page.line_number_marks.len());
        assert_eq!(marks.len(), numbers(page).len());
        for (m, line) in marks.iter().zip(page.line_number_marks.iter()) {
            assert_eq!(m["number"], line.number);
            assert_eq!(m["label"], line.label.as_ref());
            assert_eq!(m["columnIndex"], page.columns[line.column].index);
            let block = wire["columns"][line.column]["blocks"]
                .as_array()
                .unwrap()
                .iter()
                .find(|b| b["id"] == m["blockId"])
                .unwrap();
            let text = &block["lines"][m["lineIndex"].as_u64().unwrap() as usize]["text"];
            assert_eq!(text, &format!("Row {}", line.number));
            assert_eq!(text, page.fragments[line.fragment].lines[line.line].text());
            columns.insert((page.index, line.column));
            seen.push(line.number);
        }
    }
    assert!(columns.iter().any(|&(p, _)| p > 0));
    assert!(columns.iter().any(|&(_, c)| c == 1));
    assert_eq!(seen, std::iter::once(1).chain((2..=64).step_by(2)).collect::<Vec<_>>());
    assert!(view(STORY, json!({}), &[]).page_tree(0).unwrap().get("lineNumberMarks").is_none());
}

#[test]
fn the_count_starts_again_where_it_is_told_to() {
    let text = format!("# One\n\n{STORY}\n\n:::numbering{{lines=20}}\n\n{STORY}\n\n# Two\n\n{STORY}");
    let all = |restart: &str| {
        let own = settings(json!({"interval":1,"count":"all","restart":restart}));
        labels(&view(&text, own, &[]))
    };
    assert_eq!(all("chapter"), "1 2 20 21 1 2");
    assert_eq!(all("document"), "1 2 20 21 22 23");
}

#[test]
fn numbers_hang_in_the_margin_without_moving_the_text() {
    let plain = view(STORY, json!({}), &[]);
    let own = settings(json!({"interval":1,"count":"all","gap":px(12.)}));
    let v = view(STORY, own, &[]);
    assert_eq!(pages::lines(plain.page(0).unwrap()), pages::lines(v.page(0).unwrap()));
    let column = v.page(0).unwrap().columns[0].flow_bounds;
    let marks = numbers(v.page(0).unwrap());
    assert_eq!(marks.len(), 2);
    assert!(marks.iter().all(|m| (m.1 - (column.x - 12.)).abs() < 1e-6), "{marks:?}");
}

#[test]
fn an_edit_counts_the_lines_below_it_again() {
    let own = settings(json!({"interval":1}));
    let source = format!(":::verse\n{POEM}\n:::");
    let mut session = engine().session(document(&source, own, &[])).unwrap();
    let before = session.compose().unwrap();
    let at = source.find("Two").unwrap();
    let update = session.edit(Edit::new(&before, 0, at..at, "Half a bee\n")).unwrap();
    assert_eq!(labels(&update.snapshot), "1 2 3 4 5 6");
}

#[test]
fn a_new_interval_does_not_part_the_text_and_a_huge_count_holds() {
    let own = || settings(json!({"interval":1,"count":"all"}));
    let text = |rule: &str| format!("{STORY}\n\n{rule}{STORY}");
    let two = |rule: &str| {
        let mut own = own();
        own["layout"] = json!({"layoutType":"double"});
        pages::lines(view(&text(rule), own, &[]).page(0).unwrap())
    };
    assert_eq!(two(""), two(":::numbering{interval=5}\n\n"));
    let last = labels(&view(&text(":::numbering{lines=9223372036854775807}\n\n"), own(), &[]));
    assert!(last.starts_with("1 2 "), "{last}");
}
