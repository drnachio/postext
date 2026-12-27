//! What a round of balancing takes from the one before is what it would set
//! itself, and most of a long book is taken.
use super::Stretch;
use crate::{CONFIG_VERSION, Engine, FontDescriptor, OpenOptions, Snapshot};
use serde_json::{Value, json};
use std::{cell::Cell, collections::BTreeMap, fmt::Write, sync::Arc};

thread_local! {
    static OFF: Cell<bool> = const { Cell::new(false) };
    /// Stretches set and stretches taken.
    static COUNT: Cell<[usize; 2]> = const { Cell::new([0; 2]) };
}

pub(super) fn allow(last: &mut Vec<Arc<Stretch>>) {
    if OFF.get() {
        last.clear();
    }
}

pub(super) fn count(taken: bool) {
    let mut now = COUNT.get();
    now[usize::from(taken)] += 1;
    COUNT.set(now);
}

fn words(seed: usize, n: usize) -> String {
    const WORDS: [&str; 16] = [
        "river", "carries", "sand", "along", "the", "bank", "where", "older", "houses", "stand", "measure", "of",
        "water", "with", "a", "gardens",
    ];
    let mut at = seed * 2_654_435 + 7;
    let mut out = String::from("Then");
    for _ in 0..n {
        at = at.wrapping_mul(1_103_515_245).wrapping_add(12_345) & 0x7fff_ffff;
        out.push(' ');
        out.push_str(WORDS[(at >> 12) % WORDS.len()]);
    }
    out.push('.');
    out
}

/// A book with text, boxes across the page, notes, lists and tables.
fn book(chapters: usize, notes: bool, config: &Value) -> BTreeMap<String, Arc<[u8]>> {
    let (mut files, mut list, mut resources) = (BTreeMap::new(), vec![], vec![]);
    for c in 0..chapters {
        let mut s = String::new();
        if c % 5 == 3 {
            let _ = write!(s, ":::part{{title=\"Part {c}\"}}\n:::\n\n");
        }
        let _ = write!(s, "# Chapter {c}\n\n");
        for n in 0..5 + c % 3 {
            let k = c * 10 + n;
            let call = if notes { format!("[^n{k}]") } else { String::new() };
            let _ = write!(s, "## Survey {k}\n\n{}{call}\n\n{}\n\n", words(k, 60 + k * 37 % 60), words(k + 1, 90));
            match k % 4 {
                0 => _ = write!(s, "- {}\n- {}\n\n", words(k, 9), words(k + 3, 14)),
                1 => {
                    _ = write!(s, "As :ref{{id=\"t{k}\"}} shows. {}\n\n", words(k, 30));
                    let cell = |t: String| json!({"content": t});
                    let rows =
                        (0..5).map(|r| json!([cell(format!("Mill {r}")), cell(words(k + r, 4))])).collect::<Vec<_>>();
                    resources.push(json!({"kind": "table", "typeId": "table", "id": format!("t{k}"),
                        "caption": words(k, 6), "table": {"model": {"headerRowCount": 1, "rows": rows}}}));
                }
                2 => _ = write!(s, ":::callout{{span=\"page\"}}\n{}\n:::\n\n", words(k, 40)),
                _ => _ = write!(s, "> {}\n\n", words(k, 25)),
            }
            if notes {
                let _ = write!(s, "[^n{k}]: {}\n\n", words(k, 12));
            }
        }
        let file = format!("chapter-{c}.md");
        list.push(json!({"file": file, "title": format!("Chapter {c}")}));
        files.insert(file, s.into_bytes().into());
    }
    let manifest = json!({"id": "kept", "name": "Kept", "version": 2, "locale": "en", "configVersion": CONFIG_VERSION,
        "chapters": list, "resources": resources, "config": config});
    files.insert("preset.json".into(), manifest.to_string().into_bytes().into());
    files
}

/// The pages with or without what the last placement had, and how many
/// stretches were set and taken.
fn compose(files: &BTreeMap<String, Arc<[u8]>>, off: bool) -> (Snapshot, [usize; 2]) {
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    engine.register_font(FontDescriptor::new("EB Garamond"), font.to_vec()).unwrap();
    let document = OpenOptions::default().from_provider(Arc::new(files.clone())).unwrap();
    OFF.set(off);
    COUNT.set([0; 2]);
    let pages = engine.compose(&document).unwrap();
    OFF.set(false);
    (pages, COUNT.get())
}

fn config(columns: &str, more: &Value) -> Value {
    let mut config = json!({"bodyText": {"fontFamily": "EB Garamond"},
        "headings": {"fontFamily": "EB Garamond"}, "layout": {"layoutType": columns}});
    for (group, values) in more.as_object().unwrap() {
        for (key, value) in values.as_object().unwrap() {
            config[group][key] = value.clone();
        }
    }
    config
}

#[test]
fn a_taken_stretch_is_the_one_that_would_be_set() {
    let cases = [
        ("double", true, json!({})),
        ("double", false, json!({"bodyText": {"hyphenateAcrossColumns": true}})),
        ("single", true, json!({})),
        ("oneAndHalf", true, json!({})),
        ("double", true, json!({"footnotes": {"placement": "chapterEnd"}})),
        ("double", true, json!({"layout": {"pullFloatsToCitation": true, "alignFloatsAcrossColumns": true}})),
    ];
    let mut taken = 0;
    for (n, (columns, notes, more)) in cases.into_iter().enumerate() {
        let files = book(20, notes, &config(columns, &more));
        let (with, counts) = compose(&files, false);
        let (without, none) = compose(&files, true);
        assert_eq!(none[1], 0);
        taken += counts[1];
        assert!(with.pages().eq(without.pages()), "case {n}");
        assert_eq!(with.diagnostics(), without.diagnostics(), "case {n}");
    }
    assert!(taken > 50, "{taken} taken");
}

/// The rounds of a long book are more than those of a short one. The pages
/// that they set again are not.
#[test]
fn the_rounds_of_a_long_book_set_few_pages_again() {
    let per_chapter = |chapters: usize| {
        let (pages, [set, taken]) = compose(&book(chapters, true, &config("double", &json!({}))), false);
        assert!(pages.page_count() > chapters && taken > 0);
        set as f64 / chapters as f64
    };
    let (short, long) = (per_chapter(12), per_chapter(48));
    assert!(long < short * 1.35, "{short} and {long}");
}
