//! Notes that a host keeps on a text: the interval and the ink of the
//! marks of the source, the ink of any range, and ranges that edits carry
//! along. `migration/annotations.mjs` writes the answers of 1.x for the
//! cases of its `annotate` tests and for others with two pages, chips,
//! Arabic and vertical text.
use postext_engine::{
    Affinity, BlockId, Chapter, Document, Edit, Engine, Error, Highlight, Offset, Position, Selection, Snapshot,
    SourceRange, Update,
};
use serde_json::{Value, json};
use std::sync::LazyLock;

const FONTS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/");
static CASES: LazyLock<Value> =
    LazyLock::new(|| serde_json::from_str(include_str!("../../../migration/annotations.json")).unwrap());

fn engine() -> Engine {
    let mut e = Engine::new();
    for (family, file) in [
        ("EB Garamond", "postext-cli/fonts/EBGaramond-400.ttf"),
        ("Amiri", "postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf"),
        ("Noto", "postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf"),
    ] {
        e.register_font(family, std::fs::read(format!("{FONTS}{file}")).unwrap()).unwrap();
    }
    let sans = std::fs::read(format!("{FONTS}postext-cli/fonts/OpenSans-600.ttf")).unwrap();
    e.register_font(postext_engine::FontDescriptor::new("Open Sans").style(600, false), sans).unwrap();
    e
}
fn book(text: &str, config: &Value) -> Document {
    let locale = config["locale"].as_str().unwrap_or("en");
    Document::book("Notes", locale, vec![Chapter::new("x.md", "", text)], config.clone()).unwrap()
}
fn list(v: &Value) -> &Vec<Value> {
    v.as_array().unwrap()
}
fn case(key: &str) -> &'static Value {
    list(&CASES["cases"]).iter().find(|c| c["key"] == key).unwrap()
}
fn units(v: &Value) -> std::ops::Range<usize> {
    v[0].as_u64().unwrap() as usize..v[1].as_u64().unwrap() as usize
}
fn select(view: &Snapshot, v: &Value) -> Selection {
    let at = |unit| Position::new(0, view.document().chapter(0).unwrap().source.at_utf16(unit).unwrap().utf8);
    let r = units(v);
    Selection::new(at(r.start), at(r.end))
}
/// The pages and boxes of a range, each run of a line painted once.
fn ink(items: &[Highlight]) -> Vec<[f64; 5]> {
    Highlight::regions(items)
        .map(|r| [r.page as f64, r.bounds.x, r.bounds.y, r.bounds.width, r.bounds.height])
        .collect()
}
fn near(found: &[f64], expected: &Value) -> bool {
    let expected = list(expected);
    found.len() == expected.len() && found.iter().zip(expected).all(|(a, b)| (a - b.as_f64().unwrap()).abs() < 0.011)
}
fn same_ink(found: &[[f64; 5]], expected: &Value) -> bool {
    found.len() == list(expected).len() && found.iter().zip(list(expected)).all(|(a, b)| near(a, b))
}

/// Block and number of every mark of the text, in the order of the source.
fn marks(view: &Snapshot) -> Vec<(BlockId, usize)> {
    let chapter = view.chapter(0).unwrap();
    (0..chapter.len())
        .flat_map(|index| {
            let count = chapter.block(index).unwrap().annotations.len();
            (0..count).map(move |n| (BlockId { chapter: 0, index }, n))
        })
        .collect()
}

#[test]
fn ranges_have_the_pieces_and_the_carets_of_the_reference() {
    let engine = engine();
    let (mut failed, mut wrapped) = (vec![], 0);
    for case in list(&CASES["cases"]) {
        let text = case["markdown"].as_str().unwrap();
        let view = engine.compose(&book(text, &case["config"])).unwrap();
        assert_eq!(view.page_count() as u64, case["pages"], "{}", case["key"]);
        let missing: Vec<_> = view.diagnostics().iter().filter(|d| d.code == "missing-glyphs").collect();
        assert!(missing.is_empty(), "{}: {missing:?}", case["key"]);
        for row in list(&case["ranges"]) {
            let range = select(&view, &row["range"]);
            let items = view.highlights(&[range]).unwrap();
            let found = ink(&items);
            if !same_ink(&found, &row["pieces"]) {
                failed.push(format!("{} {}: {found:?} for {}", case["key"], row["range"], row["pieces"]));
            }
            // The stroke has the same ends. In vertical text 1.x begins at the
            // right one.
            let stroke = |byte| {
                let caret = view.caret(Position::new(0, byte), Affinity::Downstream).unwrap();
                let (a, b) = (caret.start, caret.end);
                [caret.line.location.page as f64, a.x.max(b.x), a.y.min(b.y), a.x.min(b.x), a.y.max(b.y)]
            };
            let mut caret = stroke(range.anchor.byte);
            // Before the markup of a mark that opens a line, the closest letter
            // is the last one of the line above. 1.x goes to the mark.
            if !near(&caret, &row["caret"]) && text[range.anchor.byte..].starts_with(":index[") {
                caret = stroke(range.anchor.byte + ":index[".len());
                wrapped += 1;
            }
            if !near(&caret, &row["caret"]) {
                failed.push(format!("{} {}: caret {caret:?} for {}", case["key"], row["range"], row["caret"]));
            }
            // A window of pages has the pieces of those pages alone.
            for page in 0..view.page_count() {
                let own: Vec<_> = items.iter().filter(|h| h.page == page).cloned().collect();
                assert_eq!(view.visible_highlights(&[range], page..page + 1).unwrap(), own);
            }
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n"));
    assert_eq!(wrapped, 1);
}

#[test]
fn a_mark_of_the_source_is_found_at_its_interval() {
    let engine = engine();
    let mut seen = 0;
    for case in list(&CASES["cases"]) {
        let text = case["markdown"].as_str().unwrap();
        let view = engine.compose(&book(text, &case["config"])).unwrap();
        let found: Vec<_> = marks(&view).into_iter().map(|(id, n)| view.annotation_range(id, n).unwrap()).collect();
        let expected = list(&case["marks"]);
        assert_eq!(found.len(), expected.len(), "{}", case["key"]);
        for (range, expected) in found.into_iter().zip(expected) {
            assert_eq!(range.utf16(), units(expected), "{}", case["key"]);
            assert!(text[range.bytes()].starts_with(":index[") && text[range.bytes()].ends_with('}'));
            // Its ink is that of the text it encloses, on every page.
            let row = list(&case["ranges"]).iter().find(|r| r["range"] == *expected).unwrap();
            let items = view.highlights(&[range.into()]).unwrap();
            assert!(same_ink(&ink(&items), &row["pieces"]), "{}: {items:?}", case["key"]);
            for h in &items {
                let (own, all) = (h.source.bytes(), range.bytes());
                assert!(
                    all.start <= own.start && own.end <= all.end,
                    "{}: {:?} in {all:?}",
                    case["key"],
                    (own, &text[h.source.bytes()])
                );
            }
            seen += 1;
        }
    }
    assert_eq!(seen, 4);
    let view = engine.compose(&book("Plain :index[text]{term=a}.", &json!({}))).unwrap();
    let id = BlockId { chapter: 0, index: 0 };
    assert!(view.annotation_range(id, 0).is_some() && view.annotation_range(id, 1).is_none());
    assert!(view.annotation_range(BlockId { index: 1, ..id }, 0).is_none());
    assert!(view.annotation_range(BlockId { chapter: 1, ..id }, 0).is_none());
}

#[test]
fn a_mark_crosses_pages_chips_and_directions() {
    let engine = engine();
    let read = |key: &str| {
        let case = case(key);
        let view = engine.compose(&book(case["markdown"].as_str().unwrap(), &case["config"])).unwrap();
        let items = marks(&view)
            .into_iter()
            .map(|(id, n)| view.highlights(&[view.annotation_range(id, n).unwrap().into()]).unwrap())
            .collect::<Vec<_>>();
        (view, items)
    };
    // The end of a page and the start of the next one, without a gap in
    // the source between both halves other than the space of the break.
    let (view, items) = read("two pages");
    let halves: Vec<_> = items[0].chunk_by(|a, b| a.page == b.page).collect();
    assert_eq!(halves.iter().map(|h| h[0].page).collect::<Vec<_>>(), [1, 2]);
    let (last, first) = (halves[0].last().unwrap(), &halves[1][0]);
    let gap = last.source.bytes().end..first.source.bytes().start;
    assert!(view.document().chapter(0).unwrap().source.text()[gap].trim().is_empty());
    assert!(last.bounds.y > first.bounds.y && last.block == first.block);
    // A chip is one object, from its colon to its brace, and a mark crosses it.
    let chips = case("chip");
    let text = chips["markdown"].as_str().unwrap();
    let view = engine.compose(&book(text, &chips["config"])).unwrap();
    let crossing = list(&chips["ranges"]).iter().map(|r| select(&view, &r["range"])).find(|r| {
        let part = &text[r.anchor.byte..r.focus.byte];
        part.starts_with("Press") && part.ends_with("and")
    });
    let covered: Vec<_> =
        view.highlights(&[crossing.unwrap()]).unwrap().iter().map(|h| &text[h.source.bytes()]).collect();
    assert_eq!(covered, ["Press :chip[Ctrl]{style=key} and"]);
    // Arabic runs back along the line, and vertical text runs down.
    let (_, items) = read("arabic");
    assert!(items.len() == 2 && items.iter().flatten().all(|h| h.rtl));
    let case = case("vertical");
    let view = engine.compose(&book(case["markdown"].as_str().unwrap(), &case["config"])).unwrap();
    let whole = view.highlights(&[select(&view, &case["ranges"][3]["range"])]).unwrap();
    assert!(whole.len() > 2 && whole.iter().all(|h| h.bounds.height > h.bounds.width || h.source.bytes().len() < 9));
    assert!(whole.windows(2).all(|w| w[1].bounds.x <= w[0].bounds.x), "columns go to the left");
}

/// Where a position goes with an edit: before the new text or after it, when
/// it is at an insertion or inside the text replaced.
fn moved(at: Offset, update: &Update, after: bool) -> Offset {
    let (old, new) = (update.before, update.after);
    if at.utf8 < old.start.utf8 || at == old.start && old.bytes().is_empty() && !after {
        return at;
    }
    if at.utf8 < old.end.utf8 {
        return if after { new.end } else { old.start };
    }
    Offset { utf8: at.utf8 - old.end.utf8 + new.end.utf8, utf16: at.utf16 - old.end.utf16 + new.end.utf16 }
}
/// Where a range goes with an edit. Text put at one of its ends stays out,
/// and a range whose own text changes covers what took its place.
fn carry(range: SourceRange, update: &Update) -> SourceRange {
    let old = update.before.bytes();
    let own = range.bytes();
    let touched = if old.is_empty() {
        own.start < old.start && old.start < own.end
    } else {
        old.start < own.end && own.start < old.end
    };
    let start = moved(range.start, update, !touched && !own.is_empty());
    let end = moved(range.end, update, touched);
    SourceRange { start, end: if end.utf8 < start.utf8 { start } else { end }, ..range }
}

#[test]
fn ranges_carried_by_edits_stay_with_their_words() {
    let engine = engine();
    let mut placed = 0;
    for row in list(&CASES["carried"]) {
        let config = if row["config"].is_object() { row["config"].clone() } else { json!({}) };
        let mut session = engine.session(book(row["text"].as_str().unwrap(), &config)).unwrap();
        let mut view = session.compose().unwrap();
        let source = &view.document().chapter(0).unwrap().source;
        let range = |v: &Value| {
            let r = units(v);
            SourceRange { chapter: 0, start: source.at_utf16(r.start).unwrap(), end: source.at_utf16(r.end).unwrap() }
        };
        let mut ranges: Vec<_> = list(&row["anchors"]).iter().map(range).collect();
        // The edits name places of the first text, so the last one goes first.
        let mut edits: Vec<_> = list(&row["edits"]).iter().map(|e| (units(e), e[2].as_str().unwrap())).collect();
        edits.sort_by_key(|(r, _)| (r.start, r.end));
        for (at, text) in edits.into_iter().rev() {
            let update = session.edit(Edit::utf16(&view, 0, at, text).unwrap()).unwrap();
            ranges.iter_mut().for_each(|r| *r = carry(*r, &update));
            view = update.snapshot;
        }
        assert_eq!(view.document().chapter(0).unwrap().source.text(), row["markdown"].as_str().unwrap());
        for (i, (range, found)) in ranges.iter().zip(list(&row["found"])).enumerate() {
            let key = format!("{} {i}", row["key"]);
            if found["status"] == "exact" {
                assert_eq!(range.utf16(), units(&found["range"]), "{key}");
            }
            assert_eq!(view.selected_source((*range).into(), "").unwrap(), found["text"].as_str().unwrap(), "{key}");
            // 1.x found the same words by their context where it could.
            if found["touched"] == false
                && row["again"][i].is_array()
                && !row["key"].as_str().unwrap().starts_with("round")
            {
                assert_eq!(units(&row["again"][i]), range.utf16(), "{key}");
            }
            if let Some(pieces) = row["pieces"].get(i) {
                let items = ink(&view.highlights(&[(*range).into()]).unwrap());
                assert!(same_ink(&items, pieces), "{key}: {items:?} for {pieces}");
                placed += 1;
            }
        }
    }
    assert_eq!(placed, 7);
}

#[test]
fn a_position_has_a_side_at_each_edit() {
    let engine = engine();
    for row in list(&CASES["offsets"]) {
        let text = row["text"].as_str().unwrap();
        let source = postext_engine::Source::new(text);
        for place in list(&row["places"]) {
            let at = |n: usize| place[n].as_u64().unwrap() as usize;
            let mut sides = [source.at_utf16(at(0)).unwrap(); 2];
            let mut session = engine.session(book(text, &json!({}))).unwrap();
            let mut view = session.compose().unwrap();
            for e in list(&row["edits"]).iter().rev() {
                let update = session.edit(Edit::utf16(&view, 0, units(e), e[2].as_str().unwrap()).unwrap()).unwrap();
                sides = [moved(sides[0], &update, false), moved(sides[1], &update, true)];
                view = update.snapshot;
            }
            assert_eq!(view.document().chapter(0).unwrap().source.text(), row["markdown"].as_str().unwrap());
            assert_eq!([sides[0].utf16, sides[1].utf16], [at(1), at(2)], "{place}");
        }
    }
}

#[test]
fn a_range_outside_the_text_is_refused() {
    let view = engine().compose(&book("One 🐝 line.", &json!({}))).unwrap();
    let at = |n| Position::new(0, n);
    assert_eq!(view.highlights(&[Selection::new(at(0), at(99))]).unwrap_err(), Error::InvalidPosition);
    assert_eq!(view.highlights(&[Selection::new(at(5), at(8))]).unwrap_err(), Error::InvalidPosition);
    assert!(view.highlights(&[Selection::new(at(3), at(3))]).unwrap().is_empty());
    let whole = view.highlights(&[Selection::new(at(12), at(0))]).unwrap();
    assert_eq!(ink(&whole), ink(&view.highlights(&[Selection::new(at(0), at(12))]).unwrap()));
}
