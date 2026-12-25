//! Edits that change the blocks of a chapter, its titles or its number of
//! sheets. The other chapters move with their text, and each revision
//! equals the book composed from nothing.
use super::{Chapter, Document, Edit, Snapshot, chapters::chapter, compare, engine};
use postext_engine::OpenOptions;
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

fn book(config: &Value, front: &str) -> Document {
    let mut texts: Vec<_> = (0..5).map(chapter).collect();
    texts.insert(0, front.into());
    // Other chapters name a title, its page and a figure of this one.
    texts[2] += "See :ref{id=\"part-3-2\"} on :ref{id=\"part-3-2\" style=\"page\"}, and :ref{id=\"plan\"}.\n\n";
    texts[4] += "The plan is :ref{id=\"plan\"}, after :ref{id=\"part-1-0\"}.\n\n";
    let list: Vec<_> = (0..texts.len()).map(|n| json!({"file":format!("{n}.md"),"title":format!("{n}")})).collect();
    let figure = |id: &str| {
        json!({"id":id,"kind":"svg","typeId":"figure","caption":format!("The {id}"),
        "svg":{"fileId":"map.svg","width":100,"height":60}})
    };
    let manifest = json!({"name":"Survey","version":2,"id":"survey","configVersion":29,"locale":"en","chapters":list,
        "config":config,"resources":[figure("map"),figure("plan")]});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='60'/>";
    let files = BTreeMap::from([("map.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    let texts = texts.into_iter().enumerate();
    let chapters = texts.map(|(n, s)| Chapter::new(format!("{n}.md"), format!("{n}"), s)).collect();
    OpenOptions::default().from_parts(manifest, chapters, files).unwrap()
}

/// Paragraphs that each edit asks for, set again or kept.
fn walk(config: &Value, front: &str) -> Vec<(&'static str, usize)> {
    let e = engine();
    let mut session = e.session(book(config, front)).unwrap();
    let mut view: Snapshot = session.compose().unwrap();
    let long = " fine sand".repeat(700);
    let mut costs = vec![];
    for (what, at, old, new) in [
        ("parting", 2, " fine sand", "\n\nfine sand"),
        ("title", 3, "Part 1 of 2 ", "Part 1 of the second "),
        ("chapter title", 2, "# The survey", "# A survey"),
        ("sheet", 2, " fine sand", long.as_str()),
        ("words", 4, "stand and", "stand, some of them empty, and"),
        ("another sheet", 1, " fine sand", long.as_str()),
        ("sheet removed", 2, long.as_str(), " fine sand"),
        ("new title", 1, "- first point", "## Between\n\n- first point"),
        ("title removed", 3, "## Part 0 of 2 {#part-2-0}\n\n", ""),
        ("chapter title removed", 3, "# The survey of year 2\n\n", ""),
        ("earlier figure", 1, "Place 0 0", "Place :ref{id=\"plan\"} 0 0"),
        ("no earlier figure", 1, ":ref{id=\"plan\"}", "0"),
        ("note", 2, "Place 0 0", "Place[^x] 0 0"),
        ("note text", 2, "[^0]: By", "[^x]: Added later.\n\n[^0]: By"),
        ("target", 4, "{#part-3-2}", "{#other}"),
        ("target again", 4, "{#other}", "{#part-3-2}"),
        ("break", 1, "## Part 2 of 0", ":::pagebreak\n\n## Part 2 of 0"),
        ("last break", 5, "[^3]: By", ":::pagebreak\n\n[^3]: By"),
    ] {
        let source = view.document().chapter(at).unwrap().source.text().into_owned();
        let place = source.find(old).unwrap_or_else(|| panic!("{what}: no {old:?}"));
        let edit = Edit::new(&view, at, place..place + old.len(), new);
        view = session.edit(edit).unwrap().snapshot;
        compare(&e, &view);
        let stats = view.statistics();
        costs.push((what, stats.measured + stats.reused_paragraphs));
    }
    costs
}

const FRONT: &str = "# Opening\n\nA few words before the survey.\n";

#[test]
fn only_the_edited_chapter_is_set_again() {
    // Where a chapter opens on any page, the next ones move by one sheet.
    let level = json!({"level":1,"breakBefore":{"parity":"any"}});
    let costs = walk(&json!({"headings":{"levels":[level]},"layout":{"layoutType":"double"}}), FRONT);
    // Setting the book once asks for some 150 paragraphs, and all of these
    // edits but the title need a second pass for the pages named elsewhere.
    for (what, limit) in
        [("title", 70), ("words", 70), ("break", 70), ("parting", 130), ("sheet", 130), ("new title", 130)]
    {
        let &(_, asked) = costs.iter().find(|(name, _)| *name == what).unwrap();
        assert!((1..limit).contains(&asked), "{what}: {asked} paragraphs");
    }
}

#[test]
fn moved_chapters_print_their_new_folios() {
    let design = json!({"enabled":true,"elements":[{"type":"text","content":"{chapterTitle} {pageNumber}",
        "placement":{"anchor":{"to":"band"}}}]});
    for parity in ["any", "odd"] {
        for kind in ["single", "double"] {
            let level = json!({"level":1,"breakBefore":{"parity":parity}});
            walk(&json!({"headings":{"levels":[level]},"header":design,"layout":{"layoutType":kind}}), FRONT);
        }
    }
}

#[test]
fn lists_and_totals_follow_an_edit_in_another_chapter() {
    let total = json!({"enabled":true,"elements":[{"type":"text","content":"{pageNumber} of {totalPages}",
        "placement":{"anchor":{"to":"band"}}}]});
    let front = "# Contents\n\n:::toc{levels=\"1-2\"}\n\n:::toc{of=\"figure\"}\n";
    walk(&json!({"layout":{"layoutType":"single"}}), front);
    walk(&json!({"footer":total,"footnotes":{"numbering":"page"}}), front);
}

#[test]
fn the_colours_of_a_section_reach_the_next_chapter() {
    let config = json!({"colorPalette":[{"id":"ink","name":"Ink","value":{"hex":"#102030"}}],
        "headingStyles":[{"id":"red","palette":{"ink":"#aa2020"}}]});
    walk(&config, "# Opening {style=red}\n\nA few words before the survey.\n");
}
