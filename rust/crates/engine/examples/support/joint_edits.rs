//! Test a new break policy, a change in UTF-8 length and restoration
//! inside the measured word while keeping its markup and link target.
use super::{Engine, Result, Snapshot, Value, forced_lines, open};
use postext_engine::Edit;

pub(super) fn check(engine: &Engine, row: &Value, reference: &Snapshot) -> Result<()> {
    let source = row["markdown"].as_str().unwrap();
    let mut at = source.find("echo ").unwrap() + "echo ".len();
    let mut end = source.rfind(" end.").unwrap();
    if source[at..end].starts_with("**") {
        assert!(source[at..end].ends_with("**"));
        at += 2;
        end -= 2;
    } else if source[at..end].starts_with('[') {
        at += 1;
        end = at + source[at..end].find("](").unwrap();
    }
    let old = &source[at..end];
    let mut session = engine.session(open(row, source)?)?;
    let first = session.compose()?;
    let mut view = first.clone();
    let mut length = old.len();
    let key = &row["key"];
    for word in ["ACC/AHA", "edi\u{ad}torial\u{200b}e\u{301}", old] {
        let mut text = source.to_owned();
        text.replace_range(at..end, word);
        let fresh = engine.compose(&open(row, &text)?)?;
        view = session.edit(Edit::new(&view, 0, at..at + length, word))?.snapshot;
        length = word.len();
        assert!(fresh.pages().eq(view.pages()), "pages {key} {word}");
        assert_eq!(fresh.diagnostics(), view.diagnostics(), "diagnostics {key} {word}");
        for (i, d) in fresh.diagnostics().iter().enumerate() {
            assert_eq!(view.diagnostic(i).as_ref(), Some(d), "finding {key} {word}");
            assert_eq!(view.diagnostic_line(i), fresh.diagnostic_line(i), "line ID {key} {word}");
        }
        assert_eq!(forced_lines(&fresh, true, true), forced_lines(&view, true, true), "lines {key} {word}");
    }
    assert!(reference.pages().eq(first.pages()) && reference.pages().eq(view.pages()), "restore {key}");
    Ok(())
}
