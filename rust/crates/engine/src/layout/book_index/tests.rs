use super::{
    entries::Index,
    pages::{Use, locators},
    words::labels,
    *,
};
use serde_json::json;

fn mark(attrs: &str) -> Mark {
    let source = format!("Word:index{{{attrs}}} here.");
    let text = crate::Source::new(source.as_str());
    let chapter = Parser::new().read(0, &text, &Value::Null).unwrap();
    let block = chapter.block(0).unwrap();
    Mark::read((BlockId { chapter: 0, index: 0 }, 0), 0, &block.annotations[0], &Value::Null)
}

fn index(marks: &[&str], cfg: Value, tag: &str) -> Index {
    let marks: Vec<_> = marks.iter().map(|m| mark(m)).collect();
    Index::build(&marks, "", &cfg, tag)
}

/// Each entry with its level, after the head it stands under.
fn rows(i: &Index) -> Vec<String> {
    let mut out = vec![];
    for e in &i.entries {
        out.extend(e.head.as_ref().map(|h| format!("[{h}]")));
        out.push(format!("{}{}", "-".repeat(e.level), e.term));
    }
    out
}

fn folio(page: usize, label: &str) -> Option<Folio> {
    Some(Folio { page, label: label.into(), format: "decimal".into() })
}

fn labels_of(uses: &[(usize, usize, bool)], folios: &Folios, merge: bool, chicago: bool) -> Vec<String> {
    let uses: Vec<_> = uses.iter().map(|&(from, to, main)| Use { from, to, main }).collect();
    locators(&uses, folios, merge).iter().map(|l| l.label("–", chicago)).collect()
}

#[test]
fn a_mark_names_the_levels_of_its_entry() {
    let m = mark("term=\"Heart! valves \" sub=mitral sort=heart main range=start");
    assert_eq!(m.path, ["Heart", "valves", "mitral"]);
    assert_eq!((m.sort.as_deref(), m.main, m.anchor), (Some("heart"), true, 3));
    assert!(m.follows && m.end == Some(End::Start));
}

#[test]
fn entries_file_under_their_letters_with_their_subentries() {
    let i = index(
        &["term=pears", "term=apples sub=red", "term=\"Écrou\"", "term=apples sub=green", "term=7up", "term=\"&c\""],
        json!({}),
        "en",
    );
    assert_eq!(
        rows(&i),
        ["[Symbols]", "&c", "[0–9]", "7up", "[A]", "apples", "-green", "-red", "[E]", "Écrou", "[P]", "pears"]
    );
    let i = index(&["term=b", "term=a", "term=1"], json!({"groups":{"enabled":false}}), "en");
    assert_eq!(rows(&i), ["1", "a", "b"]);
}

#[test]
fn a_reading_files_a_japanese_entry_in_its_row() {
    let i = index(&["term=脚注 yomi=きゃくちゅう", "term=インク", "term=行 yomi=ぎょう"], json!({}), "ja");
    assert_eq!(rows(&i), ["[あ行]", "インク", "[か行]", "脚注", "行"]);
    let i = index(&["term=脚注"], json!({}), "ja");
    assert_eq!(i.warnings[0].code, "indexReadingMissing");
}

#[test]
fn ranges_pair_a_start_with_the_end_that_closes_it() {
    let i = index(&["term=a range=start", "term=b", "term=a range=end", "term=a range=end"], json!({}), "en");
    assert_eq!(i.entries[0].uses, [Use { from: 0, to: 2, main: false }, Use { from: 3, to: 3, main: false }]);
    assert_eq!(i.warnings.iter().map(|w| w.code).collect::<Vec<_>>(), ["indexRangeUnclosed"]);
}

#[test]
fn a_cross_reference_holds_no_page_and_must_name_an_entry() {
    let i = index(&["term=car see=automobile", "term=automobile seealso=\"wheel\""], json!({}), "en");
    let car = i.entries.iter().find(|e| e.term == "car").unwrap();
    assert!(car.uses.is_empty() && car.see == ["automobile"]);
    assert_eq!(i.warnings.len(), 1);
    assert!(i.warnings[0].message.contains("wheel"));
}

#[test]
fn neighbouring_pages_join_unless_one_is_the_main_one() {
    let folios = [folio(0, "1"), folio(1, "2"), folio(2, "3"), folio(4, "5"), None];
    let each = [(0, 0, false), (1, 1, false), (1, 1, false), (2, 2, false), (3, 3, false), (4, 4, false)];
    assert_eq!(labels_of(&each, &folios, true, false), ["1–3", "5"]);
    assert_eq!(labels_of(&each, &folios, false, false), ["1", "2", "3", "5"]);
    assert_eq!(labels_of(&[(0, 0, false), (1, 1, true), (2, 2, false)], &folios, true, false), ["1", "2", "3"]);
    // A passage takes in the pages inside it.
    assert_eq!(labels_of(&[(0, 2, false), (1, 1, false)], &folios, false, false), ["1–3"]);
}

#[test]
fn a_shortened_range_keeps_the_digits_that_change() {
    let range = |a: &str, b: &str| labels_of(&[(0, 1, false)], &[folio(0, a), folio(1, b)], true, true).concat();
    for (a, b, short) in [
        ("3", "10", "3–10"),
        ("71", "72", "71–72"),
        ("100", "104", "100–104"),
        ("101", "108", "101–8"),
        ("321", "328", "321–28"),
        ("1087", "1089", "1087–89"),
        ("498", "532", "498–532"),
        ("iv", "vi", "iv–vi"),
    ] {
        assert_eq!(range(a, b), short);
    }
}

#[test]
fn labels_follow_the_language() {
    let see = |tag: &str| Words::new(&json!({}), tag);
    assert_eq!((see("en").before.as_str(), see("en").see.as_str()), (". ", "See"));
    assert_eq!((see("fr").before.as_str(), see("fr").see.as_str()), (", ", "voir"));
    assert_eq!(see("ar").separator, "، ");
    assert_eq!(labels("es")[0], "Véase");
}
