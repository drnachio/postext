//! What 1.x sets for a chapter without text: a page of its own, wherever the
//! chapter stands and whether the next one opens a page or not. An edit that
//! empties a chapter, or fills one, gives the pages of a new composition.
//! Also the source of an exercise that no column can hold.
#[path = "common/pages.rs"]
mod pages;

use pages::px;
use postext_engine::{CONFIG_VERSION, Chapter, Document, Edit, OpenOptions, Snapshot};
use serde_json::{Value, json};

const ONE: &str = "# One\n\nThe river rises in the hills and runs for many miles through a dry valley.\n";
const TWO: &str = "# Two\n\nThe river rises in the hills and runs for many miles through a dry valley.\n";
const PART: &str = ":::part{number=I title=\"P\"}\n:::\n";

fn book(texts: &[&str], opens: bool) -> Document {
    let files = (0..texts.len()).map(|n| json!({"file":format!("{n}.md"),"title":format!("T{n}")})).collect::<Vec<_>>();
    let mut headings = json!({"fontFamily":"Open Sans","fontWeight":600});
    if !opens {
        headings["levels"] = json!([{"level":1,"breakBefore":{"enabled":false}}]);
    }
    let manifest = json!({"id":"e","name":"Empty","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":files,"config":pages::config(json!({"headings":headings})),"resources":[]});
    let chapters =
        texts.iter().enumerate().map(|(n, t)| Chapter::new(format!("{n}.md"), format!("T{n}"), *t)).collect();
    OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap()
}

/// The title that opens each page, or a stroke for a page without text.
fn openings(view: &Snapshot) -> String {
    let title = |page: &postext_engine::Page| {
        page.fragments.iter().find(|f| !f.lines.is_empty()).map_or("-".into(), |f| f.lines[0].text().to_string())
    };
    view.pages().map(title).collect::<Vec<_>>().join(" ")
}

#[test]
fn a_chapter_without_text_has_a_page() {
    let engine = pages::engine();
    // The titles that open a page open it on the right.
    for (texts, opening, running) in [
        (vec![ONE, "", TWO], "One - - - Two", "One - Two"),
        (vec!["", ONE, TWO], "- - One - Two", "- One Two"),
        (vec![ONE, TWO, ""], "One - Two -", "One Two -"),
        (vec![ONE, "", "", TWO], "One - - - Two", "One - - Two"),
        (vec!["", "", ""], "- - -", "- - -"),
        (vec![ONE, ":::space{lines=2}\n", TWO], "One - - - Two", "One - Two"),
        (vec![ONE, PART, TWO], "One - I P - Two", "One - I P Two"),
    ] {
        for (opens, want) in [(true, opening), (false, running)] {
            let view = engine.compose(&book(&texts, opens)).unwrap();
            assert_eq!(openings(&view), want, "{texts:?}, {opens}");
        }
    }
}

#[test]
fn an_edit_empties_and_fills_a_chapter() {
    let engine = pages::engine();
    for opens in [true, false] {
        let mut session = engine.session(book(&[ONE, "", TWO, ""], opens)).unwrap();
        let mut view = session.compose().unwrap();
        let steps = [
            (1, 0..0, "Some words.\n"),
            (0, 0..ONE.len(), ""),
            (3, 0..0, ONE),
            (1, 0..12, ""),
            (2, 0..TWO.len(), PART),
            (3, 0..ONE.len(), ""),
            (0, 0..0, "# Again\n\nText.\n"),
            (2, 0..PART.len(), ""),
        ];
        for (n, (chapter, range, put)) in steps.into_iter().enumerate() {
            view = session.edit(Edit::new(&view, chapter, range, put)).unwrap().snapshot;
            let clean = engine.compose(view.document()).unwrap();
            assert_eq!(openings(&view), openings(&clean), "step {n}, {opens}");
            assert!(view.pages().zip(clean.pages()).all(|(a, b)| a == b), "step {n}, {opens}");
        }
    }
}

#[test]
fn an_exercise_too_large_for_its_column_is_named_whole() {
    let text = ":::exercise{type=open lines=30}\nWhich one?\n:::";
    let own = json!({"page":{"width":px(400.),"height":px(260.),"margins":{"top":px(30.),"bottom":px(30.),
        "left":px(30.),"right":px(30.)}}});
    let view = pages::view(&format!("The river.\n\n{text}\n\nThe hills.\n"), own, &[]);
    let tree: Value = view.document_tree();
    let warnings = tree["contentWarnings"].as_array().unwrap();
    let found = warnings.iter().find(|w| w["kind"] == "calloutOverflow").unwrap();
    assert_eq!((found["sourceStart"].as_u64(), found["sourceEnd"].as_u64()), (Some(12), Some(12 + text.len() as u64)));
}

#[test]
fn a_design_file_has_nothing_to_compose() {
    let file = include_bytes!("../../../../apps/web/public/designs/novel.postext");
    let doc = Document::from_bundle(file).unwrap();
    let told = pages::engine().compose(&doc).err().unwrap().to_string();
    assert_eq!(told, "layout failed: the book has no chapters");
}
