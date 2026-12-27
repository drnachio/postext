//! Workers start for what a round has to try, not for what is known.
use crate::{Chapter, Document, Edit, Engine, FontDescriptor};
use serde_json::json;
use std::{cell::RefCell, fmt::Write};

thread_local! {
    /// The paragraphs tried by the workers, each time that they started.
    pub(super) static STARTS: RefCell<Vec<usize>> = const { RefCell::new(vec![]) };
}

/// One chapter that ends short columns in many places.
fn long() -> String {
    let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
    let set = |n: usize| words.repeat(n).trim_end().to_owned();
    let mut s = String::from("# Survey\n\n");
    for i in 0..300 {
        let _ = write!(s, "## Section {i} of the survey\n\n");
        for p in 0..4 {
            let _ = write!(s, "Place {i} {p} marks {}.\n\n", set(2 + (i * 5 + p * 3) % 5));
        }
        let _ = write!(s, "- first point about {}\n- second point\n\nClosing {i} {}.\n\n", set(1), set(1 + i % 4));
    }
    s
}

#[test]
fn an_edit_starts_no_worker_for_trials_that_are_known() {
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    engine.register_font(FontDescriptor::new("EB Garamond"), font.to_vec()).unwrap();
    engine.options_mut().threads = 4;
    let source = long();
    let chapters = vec![Chapter::new("a.md", "A", source.as_str())];
    let doc = Document::book("T", "en", chapters, json!({"layout": {"layoutType": "double"}}));
    let mut session = engine.session(doc.unwrap()).unwrap();
    session.compose().unwrap();
    let first = STARTS.take();
    assert!(first.iter().sum::<usize>() > 50, "{first:?}");
    // A paragraph in two, and one again: the pages are balanced as a whole.
    let (one, two) = (" fine sand", "\n\nfine sand");
    let places: Vec<_> = source.match_indices(one).map(|m| m.0).collect();
    for i in 0..12 {
        let at = places[i * 104_729 % places.len()];
        for (from, to) in [(one, two), (two, one)] {
            let view = session.snapshot().unwrap().clone();
            session.edit(Edit::new(&view, 0, at..at + from.len(), to)).unwrap();
        }
    }
    let starts = STARTS.take();
    assert!(starts.iter().all(|tried| *tried > 0), "{starts:?}");
}
