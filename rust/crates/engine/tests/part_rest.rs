//! What stands in a part when its page and the columns have other widths. The
//! rest of its text, boxes and notes goes on at the width of the column that
//! takes it. The widths and the lines are those of 1.x.
#[path = "common/pages.rs"]
mod pages;

use pages::{STORY, px};
use postext_engine::Edit;
use serde_json::{Value, json};

const LAYOUTS: [&str; 2] = ["double", "oneAndHalf"];

fn own(layout: &str, breaks: bool) -> Value {
    json!({"page":{"width":px(600.),"height":px(300.),
            "margins":{"top":px(30.),"bottom":px(30.),"left":px(30.),"right":px(30.)}},
        "layout":{"layoutType":layout},"parts":{"breakAfter":{"enabled":breaks}}})
}

fn part(body: &str) -> String {
    format!(":::part{{number=I title=\"P\"}}\n{body}\n:::\n\n{STORY}\n")
}

fn text(times: usize) -> String {
    vec![STORY; times].join(" ")
}

/// Every line keeps to its column, or to the box around it.
fn check(markdown: &str, settings: Value) -> Value {
    let engine = pages::engine();
    let view = engine.compose(&pages::document(markdown, settings, &[])).unwrap();
    let tree = view.document_tree();
    let number = |v: &Value, key: &str| v[key].as_f64().unwrap();
    let mut words = 0;
    for page in tree["pages"].as_array().unwrap() {
        let columns = page["columns"].as_array().unwrap();
        let blocks = columns.iter().flat_map(|c| c["blocks"].as_array().unwrap());
        for block in blocks.chain(page["floats"].as_array().into_iter().flatten()) {
            let x = number(&block["bbox"], "x");
            let column = columns.iter().map(|c| &c["bbox"]).rfind(|c| number(c, "x") <= x + 0.1).unwrap();
            for line in block["lines"].as_array().into_iter().flatten() {
                let (room, width) = (number(column, "width"), number(&line["bbox"], "width"));
                assert!(width <= room * 1.05, "{width} in {room}, page {}: {}", page["index"], line["text"]);
                words += line["text"].as_str().unwrap().split_whitespace().count();
            }
        }
        for area in page["footnoteAreas"].as_array().into_iter().flatten() {
            let column = &columns[area["columnIndex"].as_u64().unwrap() as usize];
            for block in column["blocks"].as_array().unwrap() {
                let foot = number(&block["bbox"], "y") + number(&block["bbox"], "height");
                assert!(foot <= number(&area["bbox"], "y") + 0.1, "text over a note, page {}", page["index"]);
            }
        }
    }
    assert!(words > 10);
    tree
}

#[test]
fn a_long_text_goes_on_in_the_columns() {
    for layout in LAYOUTS {
        for breaks in [true, false] {
            let tree = check(&part(&text(12)), own(layout, breaks));
            let pages = tree["pages"].as_array().unwrap();
            let next = pages[1]["columns"].as_array().unwrap();
            let count = |c: &Value| c["blocks"].as_array().unwrap().len();
            assert!(count(&next[0]) > 0 && count(&next[1]) > 0, "{layout} {breaks}");
        }
    }
}

#[test]
fn the_text_after_a_part_without_a_break_goes_under_its_rest() {
    let under = |n: &usize| {
        let tree = check(&format!("{}{}", part(&text(*n)), text(6)), own("double", false));
        let pages = tree["pages"].as_array().unwrap();
        pages.iter().skip(1).any(|page| {
            let blocks = |c: usize| page["columns"][c]["blocks"].as_array().unwrap().len();
            blocks(0) == 2 && blocks(1) > 0
        })
    };
    // Some of these rests end in the middle of a first column.
    assert!((9..21).filter(under).count() > 1);
}

#[test]
fn a_box_and_a_list_go_on_in_the_columns() {
    let list = format!("- {}\n- {}", text(3), text(2));
    for (attrs, times) in [("", 9), ("", 3), (" placement=top", 2), (" placement=bottom", 2)] {
        let made = format!("{STORY}\n\n:::callout{{type=note title=\"B\"{attrs}}}\n{}\n:::\n\n{list}", text(times));
        for layout in LAYOUTS {
            for breaks in [true, false] {
                check(&part(&made), own(layout, breaks));
            }
        }
    }
}

#[test]
fn objects_after_a_part_take_the_width_of_its_page() {
    let code = "```\nlet a = the bees leave the hive early and fly over the wide garden\n```";
    let made = format!(":::callout{{type=note title=\"B\"}}\n{STORY}\n:::\n\n{code}\n");
    let markdown = format!(":::part{{number=I title=\"P\"}}\n:::\n\n{made}");
    let lines = |layout| {
        let tree = check(&markdown, own(layout, false));
        let blocks = tree["pages"][0]["columns"][0]["blocks"].as_array().unwrap().clone();
        blocks.iter().map(|b| b["lines"].as_array().map_or(0, Vec::len)).collect::<Vec<_>>()
    };
    assert_eq!(lines("oneAndHalf"), lines("single"));
}

#[test]
fn the_notes_of_a_part_take_its_page_and_leave_the_text_free() {
    let noted = |n: usize| format!("{}[^a]. {STORY}\n\n[^a]: {}\n\n{}", text(n), text(3), text(2));
    for layout in LAYOUTS {
        for breaks in [true, false] {
            for n in 1..7 {
                check(&part(&noted(n)), own(layout, breaks));
            }
            check(&part(&format!("{STORY}[^a]\n\n[^a]: {}", text(14))), own(layout, breaks));
        }
    }
}

#[test]
fn a_long_note_leaves_out_the_columns_narrower_than_its_lines() {
    for n in [8, 14, 25] {
        let markdown = format!("{STORY}[^a]\n\n[^a]: {}\n\n{}\n", text(n), text(6));
        check(&markdown, own("oneAndHalf", true));
    }
}

#[test]
fn an_edit_in_a_part_gives_the_pages_of_a_new_composition() {
    let engine = pages::engine();
    let made = format!(
        "{}[^a]\n\n[^a]: {STORY}\n\n:::callout{{type=note title=\"B\"}}\n{}\n:::\n\n{}",
        text(4),
        text(5),
        text(3)
    );
    for layout in LAYOUTS {
        for breaks in [true, false] {
            let mut session = engine.session(pages::document(&part(&made), own(layout, breaks), &[])).unwrap();
            let mut view = session.compose().unwrap();
            for (word, last, put) in [("hive", false, "small hive"), ("noon", true, ""), ("garden", false, "x")] {
                let text = view.document().chapter(0).unwrap().source.text().to_string();
                let at = if last { text.rfind(word) } else { text.find(word) }.unwrap();
                view = session.edit(Edit::new(&view, 0, at..at + word.len(), put)).unwrap().snapshot;
                let clean = engine.compose(view.document()).unwrap();
                assert_eq!(view.page_count(), clean.page_count());
                assert!(view.pages().zip(clean.pages()).all(|(a, b)| a == b), "{layout} {breaks} {word}");
            }
        }
    }
}
