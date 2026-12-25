//! Sentences written in one chapter of a book. The other chapters keep their
//! pages, and each revision equals the book composed from nothing.
use super::{Chapter, Document, Edit, Reflow, Snapshot, compare, engine};
use postext_engine::OpenOptions;
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

const WORDS: &str = "the river carries fine sand along the bank where the older houses stand and the road turns north ";

pub(super) fn chapter(n: usize) -> String {
    let mut s = format!("# The survey of year {n}\n\n");
    for i in 0..4 {
        let _ = write!(s, "## Part {i} of {n} {{#part-{n}-{i}}}\n\n");
        for p in 0..3 {
            let _ = write!(s, "Place {i} {p} marks {}.", WORDS.repeat(2 + (i * 5 + p * 3 + n) % 5).trim_end());
            if p == 1 {
                let _ = write!(s, " It was measured twice[^{i}] as :ref{{id=\"map\"}} shows.");
            }
            s.push_str("\n\n");
        }
        let _ = write!(s, "- first point about {}\n- second point\n\n", WORDS.trim_end());
        let _ = write!(s, "[^{i}]: By two parties, in {n}.\n\n");
    }
    s
}

fn book(config: Value) -> Document {
    let chapters: Vec<_> = (0..4).map(|n| (format!("{n}.md"), chapter(n))).collect();
    let list: Vec<_> = chapters.iter().map(|(f, _)| json!({"file":f,"title":f})).collect();
    let manifest = json!({"name":"Survey","version":2,"id":"survey","configVersion":29,"locale":"en","chapters":list,
        "config":config,
        "resources":[{"id":"map","kind":"svg","typeId":"figure","svg":{"fileId":"map.svg","width":100,"height":60}}]});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='60'/>";
    let files = BTreeMap::from([("map.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    let chapters = chapters.into_iter().map(|(f, s)| Chapter::new(f.clone(), f, s)).collect();
    OpenOptions::default().from_parts(manifest, chapters, files).unwrap()
}

/// How many of the edits left the other chapters on their pages.
fn walk(config: Value, edits: usize) -> usize {
    let e = engine();
    let mut session = e.session(book(config)).unwrap();
    let mut view: Snapshot = session.compose().unwrap();
    let mut kept = 0;
    for i in 0..edits {
        let at = i % 4;
        let text = view.document().chapter(at).unwrap().source.text().into_owned();
        let places: Vec<_> = text.match_indices("stand and").map(|(p, _)| p + 5).collect();
        let place = places[(i * 7 + 3) % places.len()];
        let new =
            [", some of them empty since the winter,", " still", " in rows along the water, as they always have,"]
                [i % 3];
        let old = view.clone();
        let update = session.edit(Edit::new(&view, at, place..place, new)).unwrap();
        view = update.snapshot;
        compare(&e, &view);
        kept += usize::from(update.reflow != Reflow::Publication);
        if update.reflow == Reflow::Region {
            let touched: Vec<_> = update.damage.iter().map(|d| d.page).collect();
            for page in view.pages().filter(|p| !touched.contains(&p.index)) {
                assert!(std::ptr::eq(page, old.page(page.index).unwrap()), "page {} was made again", page.index);
            }
        }
    }
    kept
}

#[test]
fn a_sentence_moves_only_its_chapter() {
    for kind in ["single", "double"] {
        let kept = walk(json!({"layout":{"layoutType":kind}}), 16);
        assert!(kept >= 14, "{kind}: only {kept} of 16");
    }
}

#[test]
fn chapters_on_odd_pages_and_numbers_of_the_book_survive_a_sentence() {
    let design = json!({"enabled":true,"elements":[{"type":"text","content":"{chapterTitle} {page} of {totalPages}",
        "placement":{"anchor":{"to":"band"}}}]});
    walk(
        json!({"headings":{"levels":[{"level":1,"breakBefore":{"parity":"odd"}}]},"header":design,
            "footnotes":{"numbering":"page"}}),
        12,
    );
    walk(json!({"footnotes":{"placement":"chapterEnd"},"layout":{"layoutType":"oneAndHalf"}}), 8);
}

/// The place of a title is printed in another chapter.
#[test]
fn a_title_that_changes_its_page_is_corrected_in_the_contents() {
    let e = engine();
    let mut texts: Vec<_> = (0..3).map(chapter).collect();
    texts[0].insert_str(0, ":::toc\n\n");
    let chapters = texts.iter().enumerate().map(|(i, s)| Chapter::new(format!("{i}.md"), "", s.as_str())).collect();
    let doc = Document::book("Survey", "en", chapters, json!({"layout":{"layoutType":"single"}})).unwrap();
    let mut session = e.session(doc).unwrap();
    let mut view = session.compose().unwrap();
    for i in 0..12 {
        let at = 1 + i % 2;
        let text = view.document().chapter(at).unwrap().source.text().into_owned();
        let place = text.find("stand and").unwrap() + 5;
        let edit = Edit::new(&view, at, place..place, ", some of them empty since the winter,");
        view = session.edit(edit).unwrap().snapshot;
        compare(&e, &view);
    }
}
