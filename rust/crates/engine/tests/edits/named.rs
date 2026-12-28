//! Edits in a book whose notes, printed after each chapter, name figures and
//! cite works, and in readings over marks: each revision equals the book
//! composed from nothing (#2803).
use super::{Chapter, Document, Edit, Snapshot, compare, engine};
use postext_engine::OpenOptions;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const WORDS: &str = "the river carries fine sand along the bank where the older houses stand and the road turns north ";

fn book(source: &str, config: Value) -> Document {
    let figure = |id: &str, place: &str| {
        json!({"id":id,"kind":"svg","typeId":"figure","caption":format!("The {id} of [@ann]"),
            "svg":{"fileId":"map.svg","width":100,"height":30},"placement":{"position":place}})
    };
    let resources =
        [figure("map", "auto"), figure("tree", "top"), figure("near", "paragraph"), figure("plan", "bottom")];
    let manifest = json!({"name":"Notes","version":2,"id":"notes","configVersion":29,"locale":"en",
        "chapters":[{"file":"a.md","title":"A"}],"config":config,"resources":resources});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='30'/>";
    let files = BTreeMap::from([("map.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("a.md", "A", source)], files).unwrap()
}

/// Make each change at the first place that has its words, then undo it.
fn walk(source: &str, config: Value, changes: &[(&str, &str)]) {
    let e = engine();
    let mut session = e.session(book(source, config)).unwrap();
    let mut view: Snapshot = session.compose().unwrap();
    for &(old, new) in changes {
        let first = view.document().chapter(0).unwrap().source.text().into_owned();
        for back in [false, true] {
            let text = view.document().chapter(0).unwrap().source.text().into_owned();
            let at = first.find(old).unwrap_or_else(|| panic!("{old} is not in the text"));
            let (from, to) = if back { (new, old) } else { (old, new) };
            assert!(text[at..].starts_with(from));
            view = session.edit(Edit::new(&view, 0, at..at + from.len(), to)).unwrap().snapshot;
            compare(&e, &view);
        }
        assert_eq!(view.document().chapter(0).unwrap().source.text(), first);
    }
}

#[test]
fn notes_after_a_chapter_keep_their_figures() {
    let words = |n: usize| format!("{}.", WORDS.repeat(n).trim_end());
    let source = format!(
        ":::references\n- id: ann\n  type: book\n  title: Salt\n  author: [{{family: Ann, given: Mary}}]\n  issued: {{year: 2020}}\n:::\n\n\
        # One\n\nFirst[^a] and second[^b] calls.\n\n{}\n\nA third :ref{{id=\"near\"}}.\n\n{}\n\n\
        [^b]: Second :ref{{id=\"tree\"}} [@ann].\n\n[^a]: Note :ref{{id=\"map\"}} and :ref{{id=\"near\"}} here.\n\n\
        # Two\n\nMore[^c] :ref{{id=\"map\"}}.\n\n{}\n\n[^c]: Third :ref{{id=\"plan\"}}[^d].\n\n[^d]: Last.\n\n\
        :::figure{{resource=\"map\" caption=\"Mine of [@ann]\" alt=\"Hills\"}}\n:::\n",
        words(6),
        words(9),
        words(5)
    );
    let changes = [
        ("fine sand", "fine white sand"),
        ("Note ", "A long note about "),
        ("First[^a] and second[^b]", "First[^b] and second[^a]"),
        ("[^b] calls", " calls"),
        (":ref{id=\"tree\"}", ":ref{id=\"plan\"}"),
        (" and :ref{id=\"near\"} here", " here"),
        ("Third :ref{id=\"plan\"}[^d]", "Third"),
        ("caption=\"Mine", "caption=\"Hers"),
        (" caption=\"Mine of [@ann]\"", ""),
        ("A third :ref{id=\"near\"}", "A third"),
        ("# Two", "Two"),
    ];
    for layout in ["single", "double", "oneAndHalf"] {
        let config =
            json!({"footnotes":{"placement":"chapterEnd"},"layout":{"layoutType":layout},"citations":{"style":"apa"}});
        walk(&source, config, &changes);
    }
    walk(&source, json!({"citations":{"style":"apa"}}), &changes);
}

#[test]
fn a_part_of_a_base_can_be_written_again() {
    let source = "Before {*one* two|x y} and {see :ref{id=\"map\"}|z} here.\n\nA *b {c* d|e} f* :ruby[* g*]{rt=\"h\"} {i\\|j|k} end.\n\nLast.\n";
    let changes = [
        ("*one* two", "one *two*"),
        ("*one* two", "**one** two"),
        ("|x y}", "|x}"),
        ("|x y}", "}"),
        ("see :ref", "as :ref"),
        ("{c* d", "{c d"),
        ("* g*", "*g*"),
        ("i\\|j", "i|j"),
        (" end", " the end"),
    ];
    walk(source, json!({"layout":{"layoutType":"single"}}), &changes);
}
