//! Letters changed in a book whose columns are balanced. Each revision must
//! equal the book composed from nothing, also where the paragraph was
//! offered a line more or fewer.
use super::{compare, engine};
use postext_engine::{Chapter, Document, Edit, Reflow, Snapshot};
use serde_json::{Value, json};
use std::fmt::Write;

fn source(sections: usize) -> String {
    let mut s = String::from("# The survey\n\n");
    let words = "the river carries fine sand along the bank where the older houses stand and the road turns north ";
    for i in 0..sections {
        let _ = write!(s, "## Section {i} of the survey\n\n");
        for p in 0..4 {
            let _ = write!(s, "Place {i} {p} marks {}\n\n", words.repeat(2 + (i * 5 + p * 3) % 5).trim_end());
        }
        let _ = write!(s, "### Findings\n\n- first point about {words}here\n- second point\n- third point\n\n");
        let _ = write!(s, "Closing {i} {}\n\n", words.repeat(1 + i % 4).trim_end());
    }
    s
}

/// Share of the edits that stayed in their paragraph, in percent.
fn walk(config: Value, edits: usize) -> usize {
    let e = engine();
    let mut config = config;
    config["layout"] = json!({"layoutType": "double"});
    let doc = Document::book("Survey", "en", vec![Chapter::new("x.md", "", source(10).as_str())], config).unwrap();
    let mut session = e.session(doc).unwrap();
    let mut view: Snapshot = session.compose().unwrap();
    let mut state = 7_u64;
    let mut next = |n: usize| {
        state = state.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (state >> 33) as usize % n
    };
    let mut local = 0;
    for i in 0..edits {
        let text = view.document().chapter(0).unwrap().source.text().into_owned();
        // The last letter of a word of the running text.
        let places: Vec<_> = [("river", 4), ("sand", 3), ("older", 4), ("north", 4), ("turns", 4)]
            .iter()
            .flat_map(|(word, n)| text.match_indices(word).map(move |(at, _)| at + n))
            .collect();
        let at = places[next(places.len())];
        let new = ["", "m", "ll", "i", "wander"][next(5)];
        let end = at + usize::from(i % 3 > 0);
        let update = session.edit(Edit::new(&view, 0, at..end, new)).unwrap();
        local += usize::from(update.reflow == Reflow::Paragraph);
        view = update.snapshot;
        compare(&e, &view);
    }
    local * 100 / edits
}

#[test]
fn a_letter_in_balanced_columns_stays_in_its_paragraph() {
    let share = walk(json!({}), 60);
    assert!(share >= 60, "only {share} % of the edits stayed local");
}

#[test]
fn short_columns_and_whole_words_at_their_feet_survive_edits() {
    walk(json!({"headings":{"balancing":{"fillShortColumns":true}}}), 40);
    walk(json!({"bodyText":{"hyphenateAcrossColumns":false}}), 40);
    walk(
        json!({"bodyText":{"hyphenateAcrossColumns":"withinPage"},"headings":{"balancing":{"maxLooseParagraphs":4}}}),
        30,
    );
}
