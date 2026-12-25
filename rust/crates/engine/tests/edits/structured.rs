//! Words changed in list items, and beside references and notes. The edit
//! stays in its block while the structure of the block is the same, and
//! signs that could change it go through the whole layout.
use super::{Chapter, Document, Edit, Reflow, Snapshot, compare, engine};
use postext_engine::OpenOptions;
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};

const TEXT: &str = "## The harbour

The old harbour kept its boats behind a wall, as :ref{id=\"ship\"} shows, and the wall[^wall] was mended every spring by the same family.

- the first boat carries salt and timber to the islands
- the second boat carries letters
  - for the school beside the lighthouse
  - and for the harbour office[^office]
- the third boat is **never** counted

1. they counted the boats at dawn
2. they counted the nets, see :ref{id=\"ship\"}

::resource{id=\"ship\"}

The keeper wrote [a short note](https://example.org/note) about it, and the harbour was quiet.

[^wall]: A wall of stone, repaired in lime.

[^office]: Closed on Sundays.
";

fn book() -> Document {
    let manifest = json!({"name":"Harbour","version":1,"id":"harbour","configVersion":29,"locale":"en","markdown":"one.md",
        "config":{"layout":{"layoutType":"single"},"bodyText":{"hyphenation":{"enabled":false}}},
        "resources":[{"id":"ship","kind":"svg","typeId":"figure","svg":{"fileId":"ship.svg","width":100,"height":30}}]});
    let svg = b"<svg xmlns='http://www.w3.org/2000/svg' width='100' height='30'/>";
    let files = BTreeMap::from([("ship.svg".into(), Arc::<[u8]>::from(svg.as_slice()))]);
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", TEXT)], files).unwrap()
}

fn write(view: &Snapshot, after: &str, new: &str) -> (usize, String) {
    let text = view.document().chapter(0).unwrap().source.text().into_owned();
    (text.find(after).unwrap_or_else(|| panic!("{after}")) + after.len(), new.into())
}

#[test]
fn letters_beside_references_and_in_items_stay_in_their_block() {
    let e = engine();
    let mut session = e.session(book()).unwrap();
    let mut view = session.compose().unwrap();
    compare(&e, &view);
    for (after, new) in [
        ("The old harb", "e"),
        ("mended ev", "e"),
        ("carries sal", "l"),
        ("carries lett", "e"),
        ("for the sch", "o"),
        ("harbour off", "f"),
        ("third boa", "t"),
        ("counted the ne", "t"),
        ("counted the bo", "a"),
        ("keeper wro", "o"),
    ] {
        let (at, new) = write(&view, after, new);
        let update = session.edit(Edit::new(&view, 0, at..at, &new)).unwrap();
        assert_eq!(update.reflow, Reflow::Paragraph, "{after}");
        assert_eq!(update.damage.len(), 1, "{after}");
        view = update.snapshot;
        compare(&e, &view);
    }
}

#[test]
fn signs_that_change_the_structure_are_laid_out_again() {
    let e = engine();
    let mut session = e.session(book()).unwrap();
    let mut view = session.compose().unwrap();
    // Each is written and taken away: the numbers and the notes come back.
    for (after, new) in [
        ("behind a ", "[^office] "),
        ("behind a ", ":ref{id=\"ship\"} "),
        ("carries salt ", "**"),
        ("the first ", "\n- "),
        ("letters", "\n\n"),
        ("the wall", "["),
        ("was mended", "[^wall]"),
        ("counted the nets", ", and more than once on the long evenings of the winter when no boat could leave"),
        (":ref{id=\"sh", "o"),
        ("the wall[^wa", "l"),
        ("[a short no", "o"),
        ("- ", "["),
        ("- ", "["),
    ] {
        let (at, new) = write(&view, after, new);
        view = session.edit(Edit::new(&view, 0, at..at, &new)).unwrap().snapshot;
        compare(&e, &view);
        view = session.edit(Edit::new(&view, 0, at..at + new.len(), "")).unwrap().snapshot;
        compare(&e, &view);
    }
    assert_eq!(view.document().chapter(0).unwrap().source.text(), TEXT);
}
