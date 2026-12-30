//! What a chapter takes from the one before it, and what it counts alone.
//! Compared with whole books of 1.x made at random (`random/run.py books`).
#[path = "common/pages.rs"]
mod pages;
use pages::{STORY, config, engine, px};
use postext_engine::{
    CONFIG_VERSION, Chapter, Document, Edit, FontDescriptor, OpenOptions, Snapshot,
    vdt::{BlankReason, Decoration},
};
use serde_json::{Value, json};

fn book(own: Value, chapters: &[&str]) -> Document {
    let chapters = chapters.iter().enumerate().map(|(i, text)| Chapter::new(format!("{i}.md"), "", *text)).collect();
    Document::book("Test", "en", chapters, config(own)).unwrap()
}

fn header(content: &str) -> Value {
    json!({"elements":[{"kind":"text","id":"h","content":content,"fontFamily":"Open Sans","fontSize":px(12.),
        "fontWeight":600,"placement":{"anchor":{"to":"container","edge":"top-left"}}}]})
}

/// Titles open a page of either side.
fn levels() -> Value {
    json!({"fontFamily":"Open Sans","fontWeight":600,"levels":[{"level":1,"breakBefore":{"parity":"any"}}]})
}

fn heads(view: &Snapshot) -> Vec<String> {
    view.pages()
        .map(|page| {
            let words = page.decorations.iter().filter_map(|d| match d {
                Decoration::Text(t) => Some(t.line.text.to_string()),
                _ => None,
            });
            words.collect::<Vec<_>>().join(" ")
        })
        .collect()
}

#[test]
fn total_pages_counts_the_chapter_and_book_total_pages_the_book() {
    let own = json!({"header":header("{totalPages} of {bookTotalPages}"),
        "headings":{"fontFamily":"Open Sans","fontWeight":600}});
    // The blank page before a title belongs to the chapter that it opens.
    let doc = book(own, &["# One\n\nWords.\n\n:::pagebreak\n\nMore.\n", "# Two\n\nWords.\n", "Words.\n"]);
    let e = engine();
    let mut session = e.session(doc).unwrap();
    let view = session.compose().unwrap();
    let blank = |v: &Snapshot| v.pages().filter(|p| p.blank_reason.is_some()).map(|p| p.index).collect::<Vec<_>>();
    assert_eq!(blank(&view), [2, 3]);
    assert_eq!(heads(&view), ["2 of 6", "2 of 6", "3 of 6", "3 of 6", "3 of 6", "1 of 6"]);
    // A page more in the last chapter changes the totals of the others.
    let next = session.edit(Edit::new(&view, 2, 0..6, "Words.\n\n:::pagebreak\n\nMore.")).unwrap().snapshot;
    assert_eq!(heads(&next), ["2 of 7", "2 of 7", "3 of 7", "3 of 7", "3 of 7", "2 of 7", "2 of 7"]);
    assert!(e.compose(next.document()).unwrap().pages().eq(next.pages()));
}

#[test]
fn a_chapter_without_a_title_keeps_the_last_one() {
    let own = json!({"header":header("{chapterNumber} {chapterTitle}"),"headings":levels()});
    let view = engine().compose(&book(own, &["# One\n\nWords.\n", "Words.\n", "Words.\n\n# Two\n\nMore.\n"])).unwrap();
    assert_eq!(heads(&view), ["1 One", "1 One", "1 One", "2 Two"]);
}

#[test]
fn guide_words_start_again_in_each_chapter() {
    let own = json!({"header":header("{firstMark.h2}|{lastMark.h2}"),"headings":levels()});
    let view =
        engine().compose(&book(own, &["# One\n\n## Bee\n\n:::pagebreak\n\nMore.\n", "# Two\n\nWords.\n"])).unwrap();
    assert_eq!(heads(&view), ["Bee|Bee", "Bee|Bee", "|"]);
}

#[test]
fn a_break_at_the_end_of_a_chapter_adds_no_page_before_the_next_one() {
    let text = "Words.\n\n:::pagebreak\n";
    let count = |chapters: &[&str]| engine().compose(&book(json!({}), chapters)).unwrap().page_count();
    assert_eq!(count(&[text, "Words.\n"]), count(&[&format!("{text}\nWords.\n")]));
    assert_eq!(count(&[text, "Words.\n"]), 2);
    // Nothing takes the page that the last break opens.
    assert_eq!(count(&["Words.\n", text]), 3);
}

#[test]
fn a_chapter_never_goes_on_under_the_part_before_it() {
    let part = "# One\n\nWords.\n\n:::part{number=I title=\"Sea\"}\n:::\n";
    let own = |levels: Value| json!({"parts":{"breakAfter":{"enabled":false}},"headings":levels});
    let view = engine().compose(&book(own(levels()), &[part, "Words.\n"])).unwrap();
    let openers = |v: &Snapshot| v.pages().filter(|p| p.part_opener().is_some()).map(|p| p.index).collect::<Vec<_>>();
    assert_eq!((view.page_count(), openers(&view)), (4, vec![2]));
    // The blank pages of the title after it are others than its own.
    let always = json!({"fontFamily":"Open Sans","fontWeight":600});
    let view = engine().compose(&book(own(always), &[part, "# Two\n\nWords.\n"])).unwrap();
    assert_eq!((view.page_count(), openers(&view)), (5, vec![2]));
    let blank: Vec<_> = view.pages().map(|p| p.blank_reason).collect();
    assert_eq!(blank, [None, Some(BlankReason::Parity), None, Some(BlankReason::Forced), None]);
}

#[test]
fn a_break_at_the_end_of_a_box_is_told_on_the_page_of_the_box() {
    let page = |text: &str| {
        let view = engine().compose(&book(json!({"calloutStyles":[{"id":"note"}]}), &[text])).unwrap();
        view.written_notices().iter().map(|n| n.page).collect::<Vec<_>>()
    };
    assert_eq!(page(":::callout{type=note}\nWords.\n\n* * *\n:::\n\n:::pagebreak\n\nMore.\n"), [Some(0)]);
    assert_eq!(page(":::callout{type=note}\nWords.\n:::\n\n* * *\n\n:::pagebreak\n\nMore.\n"), [Some(1)]);
}

#[test]
fn a_picture_across_the_page_that_passes_its_foot_is_told_of() {
    let big = json!({"id":"big","typeId":"figure","kind":"svg","svg":{"fileId":"bee.svg","width":400,"height":500},
        "placement":{"position":"here","span":"page"}});
    for layout in ["single", "double"] {
        let own = json!({"layout":{"layoutType":layout,"gutterWidth":px(20.)}});
        let text = format!("{STORY}\n\n::resource{{id=\"big\"}}\n");
        let view = pages::view(&text, own, std::slice::from_ref(&big));
        let at = view.diagnostics().iter().position(|d| d.code == "calloutOverflow").unwrap();
        let over = view.diagnostic_callout(at).unwrap();
        let picture = view.pages().flat_map(|p| p.fragments.iter()).find(|f| f.object.is_some()).unwrap();
        assert!((over.overflow_px - (picture.bounds.bottom() - 400.)).abs() < 0.01, "{over:?} {:?}", picture.bounds);
        assert_eq!(over.column, 0);
    }
}

/// The room to the next line of the grid is no part of the table.
#[test]
fn a_table_across_the_page_is_told_of_by_what_is_drawn() {
    let rows: Vec<_> = (0..24).map(|n| json!([{"content":format!("Row {n}")}])).collect();
    let table = json!({"id":"big","typeId":"table","kind":"table","table":{"model":{"rows":rows}},
        "placement":{"position":"here","span":"page"}});
    let over = |layout: &str| {
        let own = json!({"layout":{"layoutType":layout,"gutterWidth":px(20.)}});
        let text = format!("{STORY}\n\n::resource{{id=\"big\"}}\n");
        let view = pages::view(&text, own, std::slice::from_ref(&table));
        let at = view.diagnostics().iter().position(|d| d.code == "calloutOverflow").unwrap();
        view.diagnostic_callout(at).unwrap().overflow_px
    };
    assert!(over("single") > 1.);
    assert!((over("single") - over("double")).abs() < 0.01, "{} {}", over("single"), over("double"));
}

#[test]
fn a_term_written_twice_in_one_chapter_is_told_of_in_any_chapter() {
    let terms = ":::terms\na:\n  term: A\n:::\n";
    let twice = format!("Text.\n\n{terms}\n{terms}");
    let count = |chapters: &[&str]| {
        let view = engine().compose(&book(json!({}), chapters)).unwrap();
        view.findings().iter().filter(|f| f.kind() == "glossary").count()
    };
    assert_eq!(count(&[&twice]), 1);
    assert_eq!(count(&[&format!("Text.\n\n{terms}"), &twice]), 1);
    assert_eq!(count(&[&format!("Text.\n\n{terms}"), &format!("Text.\n\n{terms}")]), 0);
}

/// Pictures take another size when the columns are cut again, and then the text
/// of the whole book is placed again. A chapter set alone has to know it.
#[test]
fn a_figure_that_changes_its_size_tells_the_other_chapters() {
    let case: Value = serde_json::from_str(include_str!("chapter_seams/figure_size.json")).unwrap();
    let texts: Vec<_> = case["chapters"].as_array().unwrap().iter().map(|t| t.as_str().unwrap()).collect();
    let listed: Vec<_> = (0..texts.len()).map(|i| json!({"file":format!("{i}.md"),"title":""})).collect();
    let manifest = json!({"id":"seams","name":"Seams","version":2,"locale":"en","configVersion":CONFIG_VERSION,
        "chapters":listed,"config":case["config"],"resources":case["resources"]});
    let chapters = texts.iter().enumerate().map(|(i, text)| Chapter::new(format!("{i}.md"), "", *text)).collect();
    let doc = OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap();
    let mut e = engine();
    let bold = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf");
    e.register_font(FontDescriptor::new("EB Garamond").style(700, false), &bold[..]).unwrap();
    let mut session = e.session(doc).unwrap();
    let view = session.compose().unwrap();
    // The letter joins two paragraphs of the first chapter.
    let at = texts[0].find("\n\nValley").unwrap() + 1;
    let next = session.edit(Edit::new(&view, 0, at..at, "e")).unwrap().snapshot;
    let pages = |v: &Snapshot| v.document_tree()["pages"].clone();
    let whole = e.compose(next.document()).unwrap();
    assert_eq!(pages(&next), pages(&whole));
    assert!(next.pages().eq(whole.pages()));
}

/// A running head is told once for the pages of a chapter. The blank page
/// before a part is one of them, and does not take the title of the part.
#[test]
fn a_part_does_not_tell_a_running_head_again() {
    let mut own = header("A running head far too long for its narrow box");
    let element = &mut own["elements"][0];
    element["overflow"] = json!("ellipsis-end");
    element["placement"]["size"] = json!({"width":px(60.),"height":"auto"});
    let own = json!({"header":own,"headings":levels(),"parts":{"breakBefore":{"parity":"odd"}}});
    let text = "# One\n\nWords.\n\n:::part{number=I title=\"Sea\"}\n:::\n\n# Two\n\nWords.\n";
    let view = engine().compose(&book(own, &[text])).unwrap();
    let blank: Vec<_> = view.pages().filter(|p| p.blank_reason.is_some()).map(|p| p.index).collect();
    assert_eq!(blank, [1]);
    let told: Vec<_> = view.design_text_notices().iter().map(|n| (n.slot, n.page)).collect();
    assert_eq!(told, [("header", 0), ("header", 3)]);
}
