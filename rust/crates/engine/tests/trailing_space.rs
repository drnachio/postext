#[path = "common/pages.rs"]
mod pages;
use postext_engine::{Edit, Reflow};
use serde_json::json;

/// A writer who types at the end of a paragraph leaves a space there before
/// each new word. No such letter may cost a whole layout.
#[test]
fn a_space_at_the_end_of_a_paragraph_keeps_the_edit_local() {
    let engine = pages::engine();
    for (before, after) in
        [("One word here", "\n\nNext.\n"), ("- one\n- two words", "\n\nNext.\n"), ("The last words", "")]
    {
        let mut session = engine.session(pages::document(&format!("{before}{after}"), json!({}), &[])).unwrap();
        let mut view = session.compose().unwrap();
        let mut at = before.len();
        for letter in [" ", "a", "n", "d", " ", "i"] {
            let update = session.edit(Edit::new(&view, 0, at..at, letter)).unwrap();
            at += 1;
            view = update.snapshot;
            assert!(view.pages().eq(engine.compose(view.document()).unwrap().pages()), "{before}: {at}");
            assert_eq!(update.reflow, Reflow::Paragraph, "{before}: {at} {letter:?}");
        }
        // Back to where it was.
        let update = session.edit(Edit::new(&view, 0, before.len()..at, "")).unwrap();
        assert_eq!(update.reflow, Reflow::Paragraph, "{before}");
    }
}
