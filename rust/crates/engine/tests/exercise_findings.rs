//! What a book reports about its exercises. The expected values are those
//! of the engine of 1.x for the same text.
use postext_engine::{Chapter, Document, Engine};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

/// The kind, the offsets, the page and the other fields of each finding.
fn same(text: &str, config: Value, expected: Value) {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let doc = Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], config).unwrap();
    let book = engine.compose(&doc).unwrap();
    let list =
        book.findings().into_iter().filter(|f| f.kind().starts_with("exercise") || f.kind().ends_with("Outside"));
    let found: Vec<_> = list
        .map(|f| {
            let d = f.details.as_object().unwrap();
            let rest =
                d.iter().filter(|(k, _)| !matches!(k.as_str(), "kind" | "sourceStart" | "sourceEnd" | "pageIndex"));
            let mut row = vec![d["kind"].clone(), d["sourceStart"].clone(), d["sourceEnd"].clone()];
            row.push(d.get("pageIndex").cloned().unwrap_or_default());
            row.extend(rest.map(|(_, v)| v.clone()));
            Value::from(row)
        })
        .collect();
    assert_eq!(Value::from(found), expected, "{text}");
}

#[test]
fn a_type_a_style_or_an_answer_that_does_not_exist_is_reported() {
    same(
        ":::exercise{type=\"quizz\" style=\"nope\"}\nPick one.\n\n- [ ] a\n- [ ] b\n:::\n",
        json!({"exerciseStyles": [{"id": "main"}]}),
        json!([
            ["exerciseUnknownType", 0, 38, 0, "quizz"],
            ["exerciseNoAnswer", 0, 38, 0, "choice"],
            ["exerciseUnknownStyle", 0, 0, 0, "nope"]
        ]),
    );
    let none = |kind: &str, body: &str, count: usize| {
        let text = format!(":::exercise{{type=\"{kind}\"}}\nQ\n\n{body}\n:::\n");
        let row = json!(["exerciseNoAnswer", 0, 20 + kind.len(), 0, kind]);
        same(&text, json!({}), Value::from(vec![row; count]));
    };
    none("choice", "", 1);
    none("order", "1. one", 1);
    none("choice", "- [ ] a\n- [x] b\n\nMore.\n\n- [ ] c", 1);
    none("choice", "- [ ] a\n\n:::callout\nB\n:::\n\n- [x] b", 1);
    none("match", "- → x -> y", 1);
    none("open", "", 0);
}

#[test]
fn items_that_an_exercise_cannot_read_are_reported() {
    same(
        ":::exercise{type=\"match\"}\nJoin.\n\n- one -> uno\n- two dos\n:::\n",
        json!({}),
        json!([["exerciseUnreadItem", 46, 55, 0, "two dos"]]),
    );
    let unread = |kind: &str, good: &str, items: &[&str]| {
        let mut text = format!(":::exercise{{type=\"{kind}\"}}\nQ\n\n- {good}\n");
        let mut rows = vec![];
        for item in items {
            let start = text.encode_utf16().count();
            text += &format!("- {item}\n");
            rows.push(json!(["exerciseUnreadItem", start, text.encode_utf16().count() - 1, 0, item]));
        }
        text += ":::\n";
        same(&text, json!({}), Value::from(rows));
    };
    unread("arithmetic", "2 + 3 =", &["2 + foo", "4 : 0", "4 : 1,5", "1.000.000 + 1", "2 + 3 =="]);
    unread("sort", "a: b", &["no colon here"]);
    unread("crossword", "word: clue", &[": clue"]);
    // The answer of a gap is no part of what is read.
    let gap = "\u{e1a0}";
    same(
        ":::exercise{type=\"arithmetic\"}\nQ\n\n- [[5]] + 3\n:::\n",
        json!({}),
        json!([["exerciseNoAnswer", 0, 30, 0, "arithmetic"], ["exerciseUnreadItem", 34, 45, 0, format!("{gap} + 3")]]),
    );
}

#[test]
fn words_without_a_place_are_told_one_by_one() {
    same(
        ":::exercise{type=\"crossword\"}\n- ab\n- cd\n- efg\n- hijk\n:::\n",
        json!({}),
        json!([
            ["exerciseWordUnplaced", 0, 56, 0, "efg"],
            ["exerciseWordUnplaced", 0, 56, 0, "ab"],
            ["exerciseWordUnplaced", 0, 56, 0, "cd"]
        ]),
    );
}

#[test]
fn parts_out_of_their_place_are_reported() {
    same(
        ":::exercise{type=\"choice\"}\nQ\n\n- [ ] a\n\n:::exercise\n:::\n\n- [x] b\n:::\n",
        json!({}),
        json!([["exerciseNested", 39, 50, 0]]),
    );
    same(
        "a\n\n:::hint\nx\n:::\n\n:::solution\n\n:::hint\ny\n:::\n:::\n\nEnd.\n",
        json!({}),
        json!([["solutionOutside", 3, 10, 0], ["solutionOutside", 18, 29, 0], ["solutionOutside", 31, 38, 0]]),
    );
    same("Start.\n\n:::callout\nBox.\n\n:::hint\nlast\n:::\n:::\n", json!({}), json!([["solutionOutside", 25, 32, 0]]));
    same(":::exercise\n- [x] a\n:::\n\n:::hint\nlast\n:::\n", json!({}), json!([["solutionOutside", 25, 32, null]]));
}

/// A page 8 cm wide with two columns.
fn narrow() -> Value {
    let cm = |v: f64| json!({"value": v, "unit": "cm"});
    json!({"page": {"width": cm(8.), "height": cm(18.)}, "layout": {"layoutType": "double"}})
}

#[test]
fn a_sum_wider_than_its_column_is_reported_with_its_excess() {
    let sum = ":::exercise{type=arithmetic}\nWork.\n\n- 12345678901234567890 + 98765432109876543210\n:::\n";
    same(sum, narrow(), json!([["exerciseOverflow", 0, 28, 0, "grid", 165.5, "arithmetic", 0, "1"]]));
    let short = ":::exercise{type=arithmetic}\nWork.\n\n- 12 + 34\n:::\n";
    same(short, narrow(), json!([]));
}

fn compose(text: &str, config: Value) -> postext_engine::Snapshot {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine.compose(&Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], config).unwrap()).unwrap()
}

#[test]
fn words_divided_in_the_columns_to_join_lead_to_their_side() {
    let text =
        ":::exercise{type=match}\nJoin.\n\n- cat -> gato\n- Incomprehensibilities -> Counterrevolutionaries\n:::\n";
    let book = compose(text, narrow());
    let found: Vec<_> = book.findings().into_iter().filter(|f| f.kind().starts_with("wordDivided")).collect();
    let texts: Vec<_> = found.iter().map(|f| f.details["text"].as_str().unwrap()).collect();
    assert!(["In-", "com-", "pre-", "hen-", "sibil-", "Cou"].iter().all(|t| texts.contains(t)), "{texts:?}");
    // The ranges of 1.x: each word leads to its own side of the pair.
    let ranges: Vec<_> = found.iter().map(|f| (&f.details["sourceStart"], &f.details["sourceEnd"])).collect();
    let (left, right) = ((&json!(47), &json!(68)), (&json!(72), &json!(94)));
    assert_eq!(ranges, [[right; 5], [left; 5]].concat());
}

#[test]
fn an_em_space_between_the_words_to_find_is_a_word_space() {
    let words = "MOUNTAIN RIVER LAKE FOREST VALLEY OCEAN DESERT ISLAND BEACH CANYON GLACIER";
    let list: String = words.split(' ').map(|w| format!("- {w}\n")).collect();
    let book = compose(&format!(":::exercise{{type=wordsearch size=14}}\nFind.\n\n{list}:::\n"), narrow());
    let found = book.findings().into_iter().filter(|f| f.kind() == "raggedLine");
    let texts: Vec<_> = found.map(|f| f.details["text"].as_str().unwrap().replace('\u{2003}', " ")).collect();
    assert_eq!(texts, ["TAIN RIVER", "LAKE FOR-", "EST VAL-", "LEY OCEAN", "DESERT IS-"]);
}

/// The rows that an exercise prints in its two columns, and whether each
/// divides a word.
fn columns(pair: &str, locale: &str) -> Vec<(String, bool)> {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let text = format!(":::exercise{{type=match}}\nJoin.\n\n- {pair}\n:::\n");
    let chapters = vec![Chapter::new("0.md", "Chapter", text)];
    let book = engine.compose(&Document::book("Test", locale, chapters, narrow()).unwrap()).unwrap();
    let page = book.page(0).unwrap();
    let lines = page.fragments.iter().flat_map(|f| f.lines.iter());
    let cells = lines.filter(|l| matches!(l.role, postext_engine::vdt::LineRole::Cell(..)));
    cells.map(|l| (l.text().to_owned(), l.line.word_divided.is_some())).collect()
}

#[test]
fn a_column_to_join_keeps_written_hyphens_at_the_end_of_a_row() {
    // At this narrow measure even "three-" does not fit. The old
    // "three" / "-four" left a separator at the start of the row.
    let rows = columns("two three-four -> well-known-hyphenated-word", "en");
    let texts: Vec<_> = rows.iter().map(|r| &*r.0).collect();
    assert_eq!(texts[..4], ["two", "thre", "e-", "four"], "{rows:?}");
    assert_eq!(texts[4..], ["well-", "kno", "wn-", "hy-", "phe", "nate", "d-", "wor", "d"], "{rows:?}");
    let cuts: Vec<_> = rows.iter().filter(|r| r.1).map(|r| r.0.as_str()).collect();
    assert_eq!(cuts, ["thre", "kno", "hy-", "phe", "nate", "wor"]);
    // Ideographs part anywhere, which divides no word.
    let rows = columns("吾輩は猫である名前はまだ無いどこで生れたか -> 猫", "ja");
    assert!(rows.len() > 2 && rows.iter().all(|r| !r.1), "{rows:?}");
}

#[test]
fn a_pair_without_a_right_side_keeps_both_dots() {
    let dots = |pair: &str| {
        let mut engine = Engine::new();
        engine.register_font("EB Garamond", ROMAN).unwrap();
        let text = format!(":::exercise{{type=match}}\nJoin.\n\n- one -> uno\n- {pair}\n:::\n");
        let chapters = vec![Chapter::new("0.md", "Chapter", text)];
        let book = engine.compose(&Document::book("Test", "en", chapters, json!({})).unwrap()).unwrap();
        let page = book.page(0).unwrap();
        let tables = page.fragments.iter().filter_map(|f| match f.object.as_deref() {
            Some(postext_engine::vdt::Object::Table(t)) => t.answer.clone(),
            _ => None,
        });
        // The curves of the circles.
        tables.map(|a| format!("{a:?}").matches("Cubic").count()).sum::<usize>()
    };
    assert!(dots("owl -> x") > 0);
    assert_eq!(dots("owl ->"), dots("owl -> x"));
}

#[test]
fn exercises_and_solutions_do_not_use_the_first_numbered_box() {
    let source = ":::callout{type=theorem}\nOne.\n:::\n\n:::exercise{type=gaps bank}\nFill in.\n\nSeven days make a [[week]].\n:::\n\n:::exercise{type=open lines=1}\nWhy?\n:::\n\n:::exercise\nMatch.\n\n- a -> b\n- c -> d\n:::\n\n:::callout{type=theorem}\nTwo.\n:::\n";
    for placement in [false, true] {
        let mut cfg = json!({
          "calloutStyles": [
            {
              "id": "theorem",
              "name": "Theorem",
              "title": "",
              "numbering": { "enabled": true, "label": "Theorem" },
              "endMark": "QED"
            }
          ]
        });
        if placement {
            cfg["exercises"] = json!({"solutions":{"placement":"chapterEnd"}});
        }
        let book = compose(source, cfg);
        let rows: Vec<_> = book
            .pages()
            .flat_map(|p| p.fragments.iter())
            .flat_map(|f| f.lines.iter())
            .map(|l| l.text().to_owned())
            .collect();
        let text = rows.join(" ").replace('\u{a0}', " ");
        assert_eq!(text.matches("Theorem").count(), 2, "{text}");
        assert_eq!(text.matches("QED").count(), 2, "{text}");
        assert!(text.contains("Theorem 1.") && text.contains("Theorem 2."), "{text}");
        assert_eq!(text.contains("1.\tweek"), placement, "{text}");
    }
}

#[test]
fn a_new_line_keeps_the_dictionary_breaks_of_the_whole_matching_word() {
    let source = ":::exercise{shuffle=false}\nMatch.\n\n- dictionaries -> revolutionaries\n- internationalization -> dictionaries\n:::\n";
    let book = compose(source, json!({"page":{"width":{"value":54,"unit":"mm"}},"layout":{"layoutType":"single"}}));
    let lines = book
        .page(0)
        .unwrap()
        .fragments
        .iter()
        .flat_map(|f| f.lines.iter())
        .map(|l| l.text().to_owned())
        .collect::<Vec<_>>();
    assert_eq!(lines.windows(3).filter(|v| *v == ["dic-", "tio-", "naries"]).count(), 2, "{lines:?}");
}
