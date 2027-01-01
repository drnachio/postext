//! Paragraphs added, taken away, joined, divided and moved in Word.
#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, unzip, zip};
use postext_engine::{
    Chapter, Document, Format,
    publication::word::{Change, ChangeKind, ChangeStatus, Revision, WordDocument},
};
use serde_json::json;

const ONE: &str = "# One\n\nFirst para.\n\n- item a\n- item b\n\nLast para.\n";
const TWO: &str = "# Two\n\nSecond chapter.\n";

fn book(one: &str, two: &str) -> Document {
    let list = vec![Chapter::new("one.md", "First", one), Chapter::new("two.md", "Last", two)];
    Document::book("Notebook", "en", list, json!({})).unwrap()
}
fn texts(book: &Document) -> [String; 2] {
    [0, 1].map(|i| book.chapter(i).unwrap().source.text().into_owned())
}
/// The file of the book with its story changed, with its map or without.
fn file(book: &Document, map: bool, edit: &dyn Fn(&str) -> String) -> WordDocument {
    let bytes = book.manuscript().unwrap().export(Format::DocxSemantic).unwrap().bytes;
    let mut entries = unzip(&bytes, 16 << 20).unwrap();
    entries.retain(|e| map || !e.name.starts_with(b"customXml/"));
    let story = entries.iter_mut().find(|e| e.name == b"word/document.xml").unwrap();
    let old = String::from_utf8(std::mem::take(&mut story.data)).unwrap();
    let new = edit(&old);
    assert!(new != old, "nothing edited");
    story.data = new.into_bytes();
    let entries: Vec<_> = entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect();
    let mut file = WordDocument::open(zip(&entries)).unwrap();
    if !map {
        file.recover(book).unwrap().expect("a map");
    }
    file
}
/// Both ways of reading the file give these chapters.
fn check(book: &Document, edit: impl Fn(&str) -> String, one: &str, two: &str) -> Revision {
    let [own, _] = [true, false].map(|map| {
        let file = file(book, map, &edit);
        let r = file.apply(book).unwrap();
        assert_eq!(texts(&r.document), [one, two], "own map: {map}, {:?}", r.changes);
        // The same file says nothing new to the book that took its edits.
        let again = file.apply(&r.document).unwrap();
        assert!(!again.changed(), "own map: {map}, {:?}", again.changes);
        r
    });
    own
}
fn told(r: &Revision) -> Vec<(ChangeKind, ChangeStatus, Option<&'static str>)> {
    r.changes.iter().map(|c: &Change| (c.kind, c.status, c.reason)).collect()
}
fn para(text: &str, properties: &str) -> String {
    format!(r#"<w:p><w:pPr>{properties}</w:pPr><w:r><w:t xml:space="preserve">{text}</w:t></w:r></w:p>"#)
}
/// Where the paragraph that holds `text` starts and ends.
fn around(xml: &str, text: &str) -> (usize, usize) {
    let at = xml.find(&format!(">{text}<")).unwrap_or_else(|| panic!("no {text}"));
    let start = xml[..at].rfind("<w:p>").max(xml[..at].rfind("<w:p ")).unwrap();
    (start, at + xml[at..].find("</w:p>").unwrap() + 6)
}
fn after(xml: &str, text: &str, add: &str) -> String {
    let (_, end) = around(xml, text);
    format!("{}{add}{}", &xml[..end], &xml[end..])
}
fn without(xml: &str, text: &str) -> String {
    let (start, end) = around(xml, text);
    format!("{}{}", &xml[..start], &xml[end..])
}
const APPLIED: (ChangeKind, ChangeStatus, Option<&str>) = (ChangeKind::Paragraph, ChangeStatus::Applied, None);

#[test]
fn a_paragraph_typed_between_two_goes_between_them() {
    let new = ONE.replace("First para.", "First para.\n\nTyped \\*here\\*.");
    let r = check(&book(ONE, TWO), |x| after(x, "First para.", &para("Typed *here*.", "")), &new, TWO);
    assert_eq!(told(&r), [APPLIED]);
    assert_eq!(r.changes[0].chapter, "one.md");
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    let new = ONE.replace("First para.", "First para.\n\nOne.\n\nTwo.");
    check(&book(ONE, TWO), |x| after(x, "First para.", &(para("One.", "") + &para("Two.", ""))), &new, TWO);
}
#[test]
fn its_style_tells_a_heading_and_its_list_an_item() {
    let new = ONE.replace("First para.", "First para.\n\n## New section");
    let heading = para("New section", r#"<w:pStyle w:val="Heading2"/>"#);
    check(&book(ONE, TWO), |x| after(x, "First para.", &heading), &new, TWO);
    let new = ONE.replace("- item b", "- item b\n- item c\n  - deeper");
    let item = |x: &str| {
        let at = x.find("<w:numPr>").unwrap();
        let own = x[at..at + x[at..].find("</w:numPr>").unwrap() + 10].to_owned();
        let deep = own.replace(r#"<w:ilvl w:val="0"/>"#, r#"<w:ilvl w:val="1"/>"#);
        assert_ne!(own, deep);
        after(x, "item b", &(para("item c", &own) + &para("deeper", &deep)))
    };
    check(&book(ONE, TWO), item, &new, TWO);
}
#[test]
fn a_chapter_takes_what_is_typed_where_it_starts_or_ends() {
    let new = ONE.replace("Last para.\n", "Last para.\n\nThe end.\n");
    let end = |x: &str| {
        let at = x.find("<w:sectPr").unwrap();
        let start = x[..at].rfind("<w:p>").unwrap();
        format!("{}{}{}", &x[..start], para("The end.", ""), &x[start..])
    };
    check(&book(ONE, TWO), end, &new, TWO);
    let start = |x: &str| {
        let at = x.find("</w:sectPr></w:pPr></w:p>").unwrap() + 25;
        format!("{}{}{}", &x[..at], para("Foreword.", ""), &x[at..])
    };
    check(&book(ONE, TWO), start, ONE, &format!("Foreword.\n\n{TWO}"));
    let first = para("Title page", r#"<w:pStyle w:val="Heading1"/>"#);
    let new = format!("# Title page\n\n{ONE}");
    check(&book(ONE, TWO), |x| x.replace("<w:body>", &format!("<w:body>{first}")), &new, TWO);
}
#[test]
fn marks_and_links_of_a_typed_paragraph_come_with_it() {
    let new = ONE.replace("First para.", "First para.\n\nA **bold *and*** word.");
    let run =
        |text: &str, marks: &str| format!(r#"<w:r><w:rPr>{marks}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#);
    let typed = format!(
        "<w:p>{}{}{}{}</w:p>",
        run("A ", ""),
        run("bold ", "<w:b/>"),
        run("and", "<w:b/><w:i/>"),
        run(" word.", "")
    );
    let r = file(&book(ONE, TWO), true, &|x| after(x, "First para.", &typed)).apply(&book(ONE, TWO)).unwrap();
    let got = texts(&r.document);
    assert!(got[0] == new || got[0] == new.replace("**bold *and***", "**bold** ***and***"), "{}", got[0]);
}
#[test]
fn text_typed_beside_a_bookmark_is_of_its_passage() {
    let tail = |x: &str| {
        let (_, end) = around(x, "First para.");
        format!(r#"{}<w:r><w:t xml:space="preserve"> More.</w:t></w:r>{}"#, &x[..end - 6], &x[end - 6..])
    };
    check(&book(ONE, TWO), tail, &ONE.replace("First para.", "First para. More."), TWO);
    let head = |x: &str| {
        let (start, end) = around(x, "First para.");
        let mark = start + x[start..end].find("<w:bookmarkStart").unwrap();
        format!(r#"{}<w:r><w:t xml:space="preserve">The </w:t></w:r>{}"#, &x[..mark], &x[mark..])
    };
    check(&book(ONE, TWO), head, &ONE.replace("First para.", "The First para."), TWO);
}
#[test]
fn a_paragraph_divided_is_two_and_an_item_two_items() {
    let split = |text: &'static str, a: &'static str, b: &'static str| {
        move |x: &str| {
            let from = format!(r#"<w:t xml:space="preserve">{text}</w:t>"#);
            assert!(x.contains(&from), "{x}");
            x.replace(&from, &format!("<w:t>{a}</w:t></w:r></w:p><w:p><w:r><w:t>{b}</w:t>"))
        }
    };
    let new = ONE.replace("First para.", "First\n\npara.");
    check(&book(ONE, TWO), split("First para.", "First", "para."), &new, TWO);
    let new = ONE.replace("- item a", "- item\n- a");
    check(&book(ONE, TWO), split("item a", "item", "a"), &new, TWO);
    let ordered = "1. one two\n2. three\n";
    check(&book(ordered, TWO), split("one two", "one", "two"), "1. one\n2. two\n2. three\n", TWO);
    let quote = "> one two\n";
    check(&book(quote, TWO), split("one two", "one", "two"), "> one\n>\n> two\n", TWO);
}
#[test]
fn a_passage_deleted_whole_goes_with_its_lines() {
    let r = check(&book(ONE, TWO), |x| without(x, "First para."), &ONE.replace("First para.\n\n", ""), TWO);
    assert_eq!(told(&r), [APPLIED]);
    assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
    check(&book(ONE, TWO), |x| without(x, "item a"), &ONE.replace("- item a\n", ""), TWO);
    check(&book(ONE, TWO), |x| without(x, "item b"), &ONE.replace("- item b\n", ""), TWO);
    check(&book(ONE, TWO), |x| without(x, "Last para."), &ONE.replace("\nLast para.\n", ""), TWO);
    let both = |x: &str| without(&without(x, "item b"), "Last para.");
    check(&book(ONE, TWO), both, "# One\n\nFirst para.\n\n- item a\n", TWO);
}
#[test]
fn a_paragraph_emptied_or_deleted_with_changes_tracked_goes_too() {
    let empty = |x: &str| {
        let (start, end) = around(x, "First para.");
        format!("{}{}{}", &x[..start], x[start..end].replace("First para.", ""), &x[end..])
    };
    check(&book(ONE, TWO), empty, &ONE.replace("First para.\n\n", ""), TWO);
    let tracked = |x: &str| {
        let run = r#"<w:r><w:t xml:space="preserve">First para.</w:t></w:r>"#;
        assert!(x.contains(run));
        x.replace(run, r#"<w:del w:id="4" w:author="Ana"><w:r><w:delText>First para.</w:delText></w:r></w:del>"#)
    };
    let r = check(&book(ONE, TWO), tracked, &ONE.replace("First para.\n\n", ""), TWO);
    assert_eq!(told(&r), [(ChangeKind::Tracked, ChangeStatus::Applied, None)]);
}
#[test]
fn a_note_goes_with_the_paragraph_that_called_it() {
    let one = "One.[^a]\n\nTwo.[^b]\n\n[^a]: First note.\n\n[^b]: Second note.\n";
    let gone = |x: &str| {
        let at = x.find("Two.").unwrap();
        let start = x[..at].rfind("<w:p>").max(x[..at].rfind("<w:p ")).unwrap();
        let end = at + x[at..].find("</w:p>").unwrap() + 6;
        format!("{}{}", &x[..start], &x[end..])
    };
    let book = book(one, TWO);
    // Word takes the note out of its part. Here it stays, without a call.
    let r = file(&book, true, &gone).apply(&book).unwrap();
    assert_eq!(texts(&r.document)[0], one.replace("Two.[^b]\n\n", ""));
}
#[test]
fn a_box_goes_with_the_last_of_what_it_held() {
    let one = "Before.\n\n:::callout{type=\"note\"}\nInside.\n\nMore.\n:::\n\nAfter.\n";
    let part = |x: &str| without(x, "More.");
    check(&book(one, TWO), part, &one.replace("\n\nMore.", "\n"), TWO);
    let all = |x: &str| without(&without(x, "More."), "Inside.");
    check(&book(one, TWO), all, "Before.\n\nAfter.\n", TWO);
}
#[test]
fn a_paragraph_that_lost_only_its_bookmark_stays() {
    let bare = |x: &str| {
        let (start, end) = around(x, "First para.");
        let own = &x[start..end];
        let mark = own.find("<w:bookmarkStart").unwrap();
        let close = mark + own[mark..].find("/>").unwrap() + 2;
        // Moved after the list, without its bookmark.
        let moved = format!("{}{}", &own[..mark], &own[close..]);
        after(&without(x, "First para."), "Last para.", &moved)
    };
    let book = book(ONE, TWO);
    for map in [true, false] {
        let r = file(&book, map, &bare).apply(&book).unwrap();
        assert_eq!(texts(&r.document), [ONE, TWO]);
        assert!(r.changes.is_empty(), "{:?}", r.changes);
        assert!(r.diagnostics.iter().any(|d| d.code == "docxLostBookmarks"));
    }
}
#[test]
fn a_file_without_any_bookmark_changes_nothing() {
    let none = |x: &str| x.replace("_ptx_", "_was_").replace("First para.", "Other words.");
    let book = book(ONE, TWO);
    let r = file(&book, true, &none).apply(&book).unwrap();
    assert!(!r.changed());
}
#[test]
fn paragraphs_joined_are_one() {
    let join = |a: &'static str, b: &'static str| {
        move |x: &str| {
            let (_, end) = around(x, a);
            let (start, _) = around(x, b);
            let open = start + x[start..].find("</w:pPr>").map_or(5, |i| i + 8);
            format!("{}{}", &x[..end - 6], &x[open..])
        }
    };
    let one = "One here.\n\nTwo there.\n\nThree.\n\n## Four {#four}\n\n- a\n- b\n";
    let r = check(&book(one, TWO), join("One here.", "Two there."), &one.replace(".\n\nTwo", ".Two"), TWO);
    assert_eq!(told(&r), [APPLIED]);
    // What stood between the two went.
    check(&book(one, TWO), join("One here.", "Three."), &one.replace(".\n\nTwo there.\n\nThree", ".Three"), TWO);
    check(&book(one, TWO), join("a", "b"), &one.replace("- a\n- b", "- ab"), TWO);
    check(&book(one, TWO), join("Three.", "Four"), &one.replace("\n\n## Four {#four}", "Four"), TWO);
}
#[test]
fn a_mark_deleted_with_changes_tracked_joins_two_paragraphs() {
    let one = "One here.\n\nTwo there.\n";
    let mark = |x: &str| {
        let (start, end) = around(x, "One here.");
        let own = &x[start..end];
        let del = r#"<w:rPr><w:del w:id="9" w:author="Ana"/></w:rPr>"#;
        let own = match own.find("</w:pPr>") {
            Some(i) => format!("{}{del}{}", &own[..i], &own[i..]),
            None => own.replacen("<w:p>", &format!("<w:p><w:pPr>{del}</w:pPr>"), 1),
        };
        format!("{}{own}{}", &x[..start], &x[end..])
    };
    check(&book(one, TWO), mark, "One here.Two there.\n", TWO);
}
#[test]
fn a_paragraph_moved_is_told_and_stays() {
    let moved = |x: &str| {
        let (start, end) = around(x, "First para.");
        let own = x[start..end].to_owned();
        after(&without(x, "First para."), "Last para.", &own)
    };
    let r = check(&book(ONE, TWO), moved, ONE, TWO);
    assert_eq!(told(&r), [(ChangeKind::Paragraph, ChangeStatus::Rejected, Some("moved"))]);
    assert_eq!(r.changes[0].before, "First para.");
}
#[test]
fn rows_of_a_table_in_the_text_go_and_new_ones_are_told() {
    let one = "Before.\n\n| A | B |\n| - | - |\n| c | d |\n| e | f |\n\nAfter.\n";
    let row = |x: &str, text: &str| {
        let at = x.find(&format!(">{text}<")).unwrap();
        let start = x[..at].rfind("<w:tr>").max(x[..at].rfind("<w:tr ")).unwrap();
        (start, at + x[at..].find("</w:tr>").unwrap() + 7)
    };
    let gone = |x: &str| {
        let (start, end) = row(x, "c");
        format!("{}{}", &x[..start], &x[end..])
    };
    check(&book(one, TWO), gone, &one.replace("| c | d |\n", ""), TWO);
    let added = |x: &str| {
        let (_, end) = row(x, "c");
        let cell = |t| format!("<w:tc>{}</w:tc>", para(t, ""));
        format!("{}<w:tr>{}{}</w:tr>{}", &x[..end], cell("g"), cell("h"), &x[end..])
    };
    let r = check(&book(one, TWO), added, one, TWO);
    let row = (ChangeKind::Paragraph, ChangeStatus::Rejected, Some("table-row"));
    assert_eq!(told(&r), [row, row]);
    let table = |x: &str| {
        let (start, end) = (x.find("<w:tbl>").unwrap(), x.find("</w:tbl>").unwrap() + 8);
        format!("{}{}", &x[..start], &x[end..])
    };
    check(&book(one, TWO), table, "Before.\n\nAfter.\n", TWO);
}
#[test]
fn a_row_of_a_resource_and_a_figure_deleted_whole_are_told() {
    let book = Document::from_bundle(include_bytes!("../../../../docs/examples/open-bundle/lantern.postext")).unwrap();
    let cut = |x: &str, text: &str, name: &str| {
        let at = x.find(&format!(">{text}<")).unwrap();
        let start = x[..at].rfind(&format!("<w:{name}>")).max(x[..at].rfind(&format!("<w:{name} "))).unwrap();
        let close = format!("</w:{name}>");
        format!("{}{}", &x[..start], &x[at + x[at..].find(&close).unwrap() + close.len()..])
    };
    for (name, reason, before) in [("tr", "table-row", "Winter | 17:00"), ("tbl", "resource-removed", "Season")] {
        for map in [true, false] {
            let r = file(&book, map, &|x| cut(x, "Winter", name)).apply(&book).unwrap();
            assert_eq!(told(&r)[0], (ChangeKind::Paragraph, ChangeStatus::Rejected, Some(reason)), "{:?}", r.changes);
            assert_eq!(r.changes[0].before, before);
            assert_eq!(r.changes[0].resource.as_ref().unwrap().id.as_ref(), "hours");
            assert_eq!(r.document.manifest(), book.manifest());
        }
    }
    // A cell that stands with no text is a cell emptied.
    let r = file(&book, true, &|x| x.replace(">17:00<", "><")).apply(&book).unwrap();
    assert!(r.changed());
}
#[test]
fn a_table_made_in_the_file_is_told_once() {
    let table = format!(
        "<w:tbl><w:tr><w:tc>{}</w:tc><w:tc>{}</w:tc></w:tr></w:tbl>{}",
        para("g", ""),
        para("h", ""),
        para("After it.", "")
    );
    let new = ONE.replace("First para.", "First para.\n\nAfter it.");
    let r = check(&book(ONE, TWO), |x| after(x, "First para.", &table), &new, TWO);
    let told = r.changes.iter().find(|c| c.reason == Some("table-added")).unwrap();
    assert_eq!((told.status, told.after.as_str()), (ChangeStatus::Rejected, "g | h"));
}
#[test]
fn what_is_typed_after_a_box_stays_out_of_it() {
    let one = "Before.\n\n:::callout{type=\"note\"}\nInside.\n:::\n\nAfter.\n";
    let out = |x: &str| {
        let (start, _) = around(x, "After.");
        format!("{}{}{}", &x[..start], para("Typed.", ""), &x[start..])
    };
    check(&book(one, TWO), out, &one.replace(":::\n\nAfter", ":::\n\nTyped.\n\nAfter"), TWO);
    let within = |x: &str| {
        let (start, end) = around(x, "Inside.");
        let own = &x[start..end];
        let style = own.find("<w:pPr>").map(|i| &own[i + 7..own.find("</w:pPr>").unwrap()]).unwrap_or("");
        after(x, "Inside.", &para("Typed.", style))
    };
    check(&book(one, TWO), within, &one.replace("Inside.", "Inside.\n\nTyped."), TWO);
}
#[test]
fn a_note_typed_in_the_file_closes_its_chapter() {
    let one = "One.[^a]\n\nTwo here.\n\n[^a]: First note.\n";
    let book = book(one, TWO);
    let mark = r#"<w:r><w:footnoteReference w:id="7"/></w:r>"#;
    let bytes = book.manuscript().unwrap().export(Format::DocxSemantic).unwrap().bytes;
    let mut entries = unzip(&bytes, 16 << 20).unwrap();
    for e in &mut entries {
        let own = String::from_utf8_lossy(&e.data).into_owned();
        if e.name == b"word/document.xml" {
            let own = own.replace("Two here.</w:t></w:r>", &format!("Two here.</w:t></w:r>{mark}"));
            let new = para("Three.", "").replace("</w:p>", &format!("{}</w:p>", mark.replace('7', "8")));
            e.data = after(&own, "Two here.", &new).into_bytes();
        } else if e.name == b"word/footnotes.xml" {
            let note = |id, text| format!(r#"<w:footnote w:id="{id}">{}</w:footnote>"#, para(text, ""));
            let more = note(7, " Typed *one*.") + &note(8, "Typed two.");
            e.data = own.replace("</w:footnotes>", &format!("{more}</w:footnotes>")).into_bytes();
        }
    }
    let entries: Vec<_> = entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect();
    let r = WordDocument::open(zip(&entries)).unwrap().apply(&book).unwrap();
    let new = "One.[^a]\n\nTwo here.[^w7]\n\nThree.[^w8]\n\n[^a]: First note.\n\n[^w7]: Typed \\*one\\*.\n\n[^w8]: Typed two.\n";
    assert_eq!(texts(&r.document), [new, TWO], "{:?}", r.changes);
}
#[test]
fn text_deleted_across_marks_goes_and_the_marks_that_stay_are_whole() {
    let one = "# One\n\nAlpha **beta gamma** delta [link text](https://a.b) end.\n";
    let cut = |x: &str, go: &[(&str, &str)]| {
        go.iter().fold(x.to_owned(), |x, (a, b)| {
            assert!(x.contains(&format!(">{a}<")), "{a}: {x}");
            x.replacen(&format!(">{a}<"), &format!(">{b}<"), 1)
        })
    };
    let new = "# One\n\nAlpha delta [link text](https://a.b) end.\n";
    check(&book(one, TWO), |x| cut(x, &[("beta gamma", ""), (" delta ", "delta ")]), new, TWO);
    // Half of the bold goes with the words before it.
    let new = "# One\n\n**gamma** delta [link text](https://a.b) end.\n";
    check(&book(one, TWO), |x| cut(x, &[("Alpha ", ""), ("beta gamma", "gamma")]), new, TWO);
}
#[test]
fn a_line_of_a_stanza_goes_with_its_end() {
    let one = "# One\n\n:::verse\nFirst line\nSecond line\nThird line\n:::\n";
    let new = one.replace("Second line\n", "");
    check(&book(one, TWO), |x| without(x, "Second line"), &new, TWO);
    let new = one.replace("First line\n", "");
    check(&book(one, TWO), |x| without(x, "First line"), &new, TWO);
}
#[test]
fn a_line_with_marks_or_an_indent_goes_whole() {
    let one = "# One\n\n:::verse\n*First line*\n*Second line*\n*Third line*\n:::\n";
    check(&book(one, TWO), |x| without(x, "First line"), &one.replace("*First line*\n", ""), TWO);
    let one = "# One\n\n:::verse\nFirst line, here\n  Buckle! AND\nThird line\n:::\n";
    check(&book(one, TWO), |x| without(x, "First line, here"), &one.replace("First line, here\n  ", ""), TWO);
}
#[test]
fn a_line_of_a_stanza_is_not_the_paragraph_deleted_before_it() {
    let one = "# One\n\nTo the reader.\n\n:::verse\nFirst line\nSecond line\nThird line\n:::\n";
    let new = "# One\n\n:::verse\nSecond line\nThird line\n:::\n";
    check(&book(one, TWO), |x| without(&without(x, "To the reader."), "First line"), new, TWO);
}

#[test]
fn the_verse_fences_stay_until_the_last_stanza_goes() {
    let first = "First line\nSecond line";
    let last = "New stanza\nIts end";
    let poem = |lines: &str| format!(":::verse\n{lines}\n:::\n\nFinal prose.\n");
    let one = poem(&format!("{first}\n\n{last}"));
    for (remove, remaining) in [
        (first, poem(last)),
        (last, poem(first)),
        ("First line\nSecond line\nNew stanza\nIts end", "Final prose.\n".to_string()),
    ] {
        let r = check(
            &book(&one, TWO),
            |x| remove.lines().fold(x.to_owned(), |xml, line| without(&xml, line)),
            &remaining,
            TWO,
        );
        assert!(r.diagnostics.iter().all(|d| d.code != "docxLostBookmarks"));
    }
    let one = poem("First line\n\nMiddle\n\nNew stanza");
    for (a, b, remaining) in [("First line", "Middle", "New stanza"), ("New stanza", "Middle", "First line")] {
        check(&book(&one, TWO), |x| without(&without(x, a), b), &poem(remaining), TWO);
    }
}
#[test]
fn a_deleted_initial_line_leaves_the_other_verse_lines_together() {
    let one = ":::verse\n  Indented first[^n]\n  Indented second[^m]\nThird line\n:::\n";
    check(&book(one, TWO), |x| without(x, "Indented first"), &one.replace("  Indented first[^n]\n", ""), TWO);
}

#[test]
fn the_only_stanza_or_box_still_has_evidence_of_the_deletion() {
    let single =
        |one: &str| Document::book("Notebook", "en", vec![Chapter::new("one.md", "First", one)], json!({})).unwrap();
    let verse = ":::verse\n  Indented first[^n]\n  Indented second[^m]\nThird line\n:::\n";
    let poem = single(verse);
    let box_text = ":::callout{type=\"note\"}\nBoxed words alone.\n:::\n";
    let boxed = single(box_text);
    let revise = |d: &Document, edit: &dyn Fn(&str) -> String, expected: &str| {
        let doc = file(d, true, edit);
        let r = doc.apply(d).unwrap();
        assert_eq!(r.document.chapter(0).unwrap().source.text(), expected, "{:?}", r.changes);
        assert!(r.changes.iter().all(|c| c.status == ChangeStatus::Applied), "{:?}", r.changes);
        assert!(!doc.apply(&r.document).unwrap().changed());
    };
    revise(&poem, &|x| without(x, "Indented first"), ":::verse\n  Indented second[^m]\nThird line\n:::\n");
    revise(&boxed, &|x| without(x, "Boxed words alone."), "");
    let pair = single(&box_text.replace(" alone.", " alone.\n\nOther words."));
    revise(&pair, &|x| without(&without(x, "Boxed words alone."), "Other words."), "");
}

#[test]
fn ambiguous_loss_of_the_only_bookmark_keeps_the_source() {
    let intact = |one: &str, edit: &dyn Fn(&str) -> String| {
        let book = Document::book("Notebook", "en", vec![Chapter::new("one.md", "First", one)], json!({})).unwrap();
        let r = file(&book, true, edit).apply(&book).unwrap();
        assert!(!r.changed(), "{:?}", r.changes);
        assert!(r.changes.iter().any(|c| c.reason == Some("bookmarks-lost")), "{:?}", r.changes);
    };
    let verse = ":::verse\nFirst line\nSecond line\nThird line\n:::\n";
    intact(verse, &|x| without(x, "First line").replace("Second line", "Other words"));
    intact(verse, &|x| without(x, "First line").replace("chapter_", "lost_"));
    intact(verse, &|x| without(x, "First line").replace("PostextVerse", "Plain"));
    let boxed = ":::callout{type=\"note\"}\nInside.\n:::\n";
    intact(boxed, &|x| without(x, "Inside.").replace("chapter_", "lost_"));
    intact(boxed, &|x| without(x, "Inside.").replace("ptx:box:note", "ptx:box:other"));
    intact(boxed, &|x| x.replace("_ptx_", "_was_").replace("Inside.", "Other words."));
    // One surviving control cannot speak for two boxes of the same kind.
    intact(&format!("{boxed}\n{boxed}"), &|x| {
        let start = x.rfind("<w:sdt>").unwrap();
        let end = x[start..].find("</w:sdt>").unwrap() + start + "</w:sdt>".len();
        without(&format!("{}{}", &x[..start], &x[end..]), "Inside.")
    });
}
