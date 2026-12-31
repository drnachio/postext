//! A chapter that is set alone with what its longer book gives to it: the
//! contents and the index of all of it, the names of its other chapters, its
//! solutions, its citations and its glossary.
#[path = "common/pages.rs"]
mod pages;

use postext_engine::{BookContext, BookStart, Document, Edit, HeldTree, Session, Snapshot};
use serde_json::{Value, json};

fn config(own: Value) -> Value {
    pages::config(own)
}
fn session(source: &str, own: Value, book: Value) -> Session {
    let doc = Document::markdown(source).with_config(config(own)).unwrap();
    let doc = doc.with_context(Some(BookContext::from_value(book).unwrap()));
    pages::engine().session(doc).unwrap()
}
fn compose(source: &str, own: Value, book: Value) -> Snapshot {
    session(source, own, book).compose().unwrap()
}
fn text(view: &Snapshot) -> String {
    let lines = view.pages().flat_map(|p| p.fragments.iter()).flat_map(|f| f.lines.iter()).map(|l| l.text().to_owned());
    lines.collect::<Vec<_>>().join("\n")
}
fn head(level: u8, number: &str, title: &str, page: usize) -> Value {
    json!({"kind":"heading","level":level,"title":title,"number":number,"numbered":!number.is_empty(),
        "pageIndex":page,"pageLabel":(page + 1).to_string(),"pageFormat":"decimal","headingSource":page * 100})
}
fn outline() -> Value {
    json!([
        {"kind":"part","title":"First","number":"I","numbered":true,"pageIndex":1,"pageLabel":"2","palette":{"ink":"#ff0000"}},
        head(1, "1", "Bees", 2),
        {"kind":"resource","number":"1","pageIndex":3,"pageLabel":"4","spans":[{"text":"The hive. In "},{"text":"May","bold":true}],
            "resource":{"id":"hive","typeId":"figure","prefix":"Figure"}},
        head(2, "1.1", "Flight", 5),
        {"kind":"heading","level":1,"title":"Hidden","number":"","numbered":false,"listed":false,"pageIndex":7,"pageLabel":"8"},
        {"kind":"heading","level":1,"title":"Hives","number":"2","numbered":true,"anchorId":"hives","pageIndex":9,"pageLabel":"10"},
        {"kind":"anchor","level":0,"title":"","number":"","anchorId":"spot","pageIndex":10,"pageLabel":"11"},
        {"kind":"anchor","level":0,"title":"","number":"2.4","numbered":true,"numberLabel":"(2.4)","anchorId":"eq","pageIndex":10,"pageLabel":"11"},
        {"kind":"indexMark","pageIndex":3,"pageLabel":"4","pageFormat":"decimal","indexMark":{"path":["Honey"]}},
        {"kind":"indexMark","pageIndex":4,"pageLabel":"5","pageFormat":"decimal","indexMark":{"path":["Honey"]}},
        {"kind":"indexMark","pageIndex":8,"pageLabel":"9","pageFormat":"decimal","indexMark":{"path":["Wax"],"main":true}},
        {"kind":"indexMark","indexMark":{"path":["Comb"],"see":"Wax"}},
        {"kind":"exercise","number":"1","exercise":{"key":"b","solution":["Because."],"chapter":"Bees"}},
        {"kind":"exercise","number":"2","exercise":{"key":"c","chapter":"Hives"}},
    ])
}

#[test]
fn the_contents_list_the_whole_book() {
    let view = compose("# Contents\n\n:::toc\n:::\n", json!({}), json!({"outline":outline()}));
    let words = text(&view);
    for row in ["Bees", "Hives", "10"] {
        assert!(words.contains(row), "{row} in {words}");
    }
    assert!(!words.contains("Hidden"), "{words}");
    let tree = view.document_tree().to_string();
    assert!(tree.contains(r#""pageIndex":9"#) && tree.contains(r#""headingSource":200"#), "{tree}");
    // The same chapter alone lists its own titles.
    let own = pages::engine()
        .compose(&Document::markdown("# Contents\n\n:::toc\n:::\n").with_config(config(json!({}))).unwrap());
    assert!(!text(&own.unwrap()).contains("Bees"));
}

#[test]
fn another_outline_changes_only_the_rows() {
    let source = "# Contents\n\n:::toc\n:::\n\nThe text after them.\n";
    let mut session = session(source, json!({}), json!({"outline":outline()}));
    let before = session.compose().unwrap();
    let mut book = outline();
    book[1]["pageLabel"] = "33".into();
    book[1]["pageIndex"] = 32.into();
    let (after, composed) =
        session.place_in_book(None, Some(BookContext::from_value(json!({"outline":book.clone()})).unwrap())).unwrap();
    assert!(composed);
    assert_eq!(after.revision(), before.revision() + 1);
    let (a, b) = (text(&before), text(&after));
    let differ: Vec<_> = a.lines().zip(b.lines()).filter(|(a, b)| a != b).collect();
    assert_eq!((a.lines().count(), differ.len()), (b.lines().count(), 1), "{differ:?}");
    // The places of the titles in the text of the other chapters move at
    // each key. Nothing prints them.
    book[1]["headingSource"] = 7.into();
    let (moved, composed) =
        session.place_in_book(None, Some(BookContext::from_value(json!({"outline":book.clone()})).unwrap())).unwrap();
    assert!(!composed);
    assert!(std::ptr::eq(moved.page(0).unwrap(), after.page(0).unwrap()));
    assert!(moved.document_tree().to_string().contains(r#""headingSource":7"#));
    let same = Some(BookContext::from_value(json!({"outline":book})).unwrap());
    assert_eq!(session.place_in_book(None, same).unwrap().0.revision(), moved.revision());
}

#[test]
fn a_list_of_figures_opens_with_the_titles_of_the_book() {
    let source = ":::toc{of=figure keep=1 label=prefixed caption=sentence}\n:::\n";
    let words = text(&compose(source, json!({}), json!({"outline":outline()})));
    assert!(words.contains("Bees") && words.contains("Figure\u{a0}1") && words.contains("The hive"), "{words}");
    assert!(!words.contains("May") && !words.contains("Hives"), "{words}");
}

#[test]
fn references_name_the_other_chapters() {
    let source = "# Own {#own}\n\nSee :ref{#hives}, :ref{#spot style=page}, :ref{#eq}, :ref{#own style=pageNumber} and :ref{#lost}.\n";
    let mut book = outline();
    book.as_array_mut().unwrap().push(
        json!({"kind":"heading","level":1,"title":"Own","number":"","anchorId":"own","pageIndex":40,"pageLabel":"41"}),
    );
    let view = compose(source, json!({}), json!({"outline":book}));
    let words = text(&view);
    assert!(words.contains("(2.4)") && words.contains("11") && words.contains("41") && words.contains('?'), "{words}");
    let tree = view.document_tree().to_string();
    assert!(tree.contains(r#""refPageIndex":9"#) && tree.contains(r#""refPageIndex":40"#), "{tree}");
    let lost: Vec<_> = view.diagnostics().iter().filter(|d| d.code == "unresolved-reference").collect();
    assert_eq!(lost.len(), 1);
}

#[test]
fn the_index_and_the_solutions_are_those_of_the_book() {
    let view = compose(":::index\n:::\n", json!({}), json!({"outline":outline()}));
    let words = text(&view);
    assert!(
        words.contains("Honey") && words.contains("4–5") && words.contains("Wax") && words.contains("Comb"),
        "{words}"
    );
    assert!(view.document_tree().to_string().contains(r#""pageLink":3"#));
    let words = text(&compose(":::solutions{scope=book}\n:::\n", json!({}), json!({"outline":outline()})));
    let places: Vec<_> = ["Bees", "Because.", "Hives"].iter().map(|w| words.find(w).unwrap()).collect();
    assert!(places.is_sorted(), "{words}");
}

#[cfg(feature = "csl")]
#[test]
fn a_registered_processor_supplies_the_words_but_the_chapter_still_places_the_reference() {
    let own = json!({"citations":{"style":"ieee"}});
    let source = "Read [@b].\n";
    let mut book = json!({"citations":{
        "items":[{"id":"a","type":"book","title":"First"},{"id":"b","type":"book","title":"Second"}],
        "clusters":[{"items":[{"id":"a"}]}, {"items":[{"id":"b"}]}],
        "local":[1],"placed":false,"last":true,
        "supplied":{
            "citations":[[{"text":"(away)"}],[{"text":"(see "},{"text":"here","italic":true},{"text":")"}]],
            "entries":[{"id":"b","body":[{"text":"Selected bibliography"}]}]
        }
    }});
    let mut document = session(source, own.clone(), book.clone());
    let words = text(&document.compose().unwrap());
    assert!(words.contains("Read (see here).") && words.contains("Selected bibliography"), "{words}");
    assert!(!words.contains("away") && !words.contains("First"), "{words}");
    book["citations"].as_object_mut().unwrap().remove("supplied");
    let (fresh, changed) = document.place_in_book(None, Some(BookContext::from_value(book.clone()).unwrap())).unwrap();
    assert!(changed);
    assert_eq!(text(&fresh), text(&compose(source, own.clone(), book.clone())));
    assert!(text(&fresh).contains("[2]"));
    book["citations"]["supplied"] = json!({"citations":[[]]});
    assert!(session(source, own, book).compose().is_err());
}

#[cfg(feature = "csl")]
#[test]
fn citations_have_the_numbers_of_the_book() {
    let book = |last: bool| {
        let cite = |id: &str, note: usize| json!({"items":[{"id":id}],"mode":"parenthetical","noteIndex":note});
        let work = |id: &str, title: &str| json!({"id":id,"type":"book","title":title,"author":[{"family":title}]});
        json!({"citations":{"items":[work("a", "Ada"), work("b", "Bell")],"nocite":[],"issues":[],
            "clusters":[cite("b", 1),cite("a", 2),cite("b", 3)],"local":[1],"placed":false,"last":last}})
    };
    let own = json!({"citations":{"style":"ieee"}});
    let words = text(&compose("One [@a].\n", own.clone(), book(false)));
    assert!(words.contains("[2]") && !words.contains("Ada"), "{words}");
    let view = compose("One [@a].\n", own.clone(), book(true));
    let words = text(&view);
    assert!(words.contains("Bell") && words.contains("Ada"), "{words}");
    // A citation that the book does not know yet stays as it is written.
    let words = text(&compose("One [@a] and [@b].\n", own, book(false)));
    assert!(words.contains("[2]") && words.contains("[@b]"), "{words}");
}

#[cfg(feature = "csl")]
#[test]
fn an_explicit_list_overrides_a_book_scan_that_missed_the_directive() {
    // An earlier Sandbox passed placed=false for a chapter with no @.
    // The automatic list must give way as soon as the chapter places one.
    let book = json!({"citations":{
        "items":[{"id":"a","type":"book","title":"The Bees"}],
        "clusters":[{"items":[{"id":"a"}]}],
        "local":[], "placed":false, "last":true
    }});
    let own = json!({"citations":{"style":"ieee"}});
    for (source, n) in
        [("# Works", 1), ("# Works\n\n:::bibliography", 1), (":::bibliography\n\n# Also\n\n:::bibliography", 2)]
    {
        let words = text(&compose(source, own.clone(), book.clone()));
        assert_eq!(words.matches("References").count(), n, "{words}");
        assert_eq!(words.matches("The Bees").count(), n, "{words}");
    }
}

#[test]
fn the_glossary_links_numbers_to_the_pages_of_the_book() {
    let mark = |page, label| {
        json!({"kind":"indexMark","pageIndex":page,"pageLabel":label,"pageFormat":"decimal",
        "indexMark":{"index":"postext-glossary","path":["bees"]}})
    };
    let context = json!({
        "glossary":{"entries":[{"id":"bees","term":"Bees","description":"Insects."}],"used":["bees"]},
        "outline":[mark(Some(0), "1"),mark(Some(4), "5"),mark(None, "9")]
    });
    let view = compose(":::glossary\n", json!({}), context);
    let doc = view.document_tree();
    let line = &doc["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
    let links: Vec<_> = line["segments"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|s| Some((s["text"].as_str()?, s["pageLink"].as_u64()?)))
        .collect();
    assert_eq!(text(&view), "Bees\u{2002}Insects, 1, 5.");
    assert_eq!(links, [("1", 0), ("5", 4)], "{}", text(&view));
}

#[test]
fn a_term_is_introduced_once_in_the_book() {
    let entry = json!({"id":"pdf","short":"PDF","long":"Portable Document Format"});
    let book = |used: Value| json!({"glossary":{"entries":[entry],"used":used}});
    let words = text(&compose("A :gls{pdf} file.\n", json!({}), book(json!([]))));
    assert!(words.contains("Portable Document Format (PDF)"), "{words}");
    let mut session = session("A :gls{pdf} file.\n", json!({}), book(json!(["pdf"])));
    assert_eq!(text(&session.compose().unwrap()), "A PDF file.");
    let (view, composed) = session.place_in_book(None, None).unwrap();
    assert!(composed);
    assert_eq!(text(&view), "A pdf file.");
}

#[test]
fn a_place_in_the_book_equals_a_document_opened_there() {
    let source = "# Bees\n\nSee [](#hives).\n\n## Flight\n\nThe text of it.\n";
    let own = json!({"headings":{"fontFamily":"Open Sans","fontWeight":600,"levels":[{"level":1,"numberingTemplate":"{1}. "}]}});
    let start = json!({"pageIndexOffset":3,"pageNumbering":{"startAt":4},"headings":{"h1":6}});
    let start = BookStart::read(&start).unwrap();
    let context = || Some(BookContext::from_value(json!({"outline":outline()})).unwrap());
    let doc = Document::markdown(source).with_config(config(own)).unwrap();
    let mut moved = pages::engine().session(doc.clone()).unwrap();
    moved.compose().unwrap();
    let (view, composed) = moved.place_in_book(Some(&start), context()).unwrap();
    assert!(composed);
    let fresh = pages::engine().compose(&doc.with_start(Some(&start)).with_context(context())).unwrap();
    let tree = |view: &Snapshot| {
        let mut tree = view.document_tree();
        tree.as_object_mut().unwrap().remove("revision");
        tree
    };
    assert_eq!(tree(&view), tree(&fresh));
    assert!(text(&view).starts_with("7. Bees"), "{}", text(&view));
}

/// The book of the edits below, with its citations when they can be read.
fn whole(page: usize) -> Value {
    let mut entries = outline();
    entries[1]["pageIndex"] = page.into();
    entries[1]["pageLabel"] = (page + 1).to_string().into();
    entries[1]["headingSource"] = (page * 10).into();
    let work = |id: &str, title: &str| json!({"id":id,"type":"book","title":title,"author":[{"family":title}]});
    let cite = |id: &str, note: usize| json!({"items":[{"id":id}],"mode":"parenthetical","noteIndex":note});
    json!({"outline":entries,
        "citations":{"items":[work("a", "Ada"), work("b", "Bell")],"nocite":[],"issues":[],
            "clusters":[cite("b", 1),cite("a", 2),cite("b", 3)],"local":[1],"placed":false,"last":true},
        "glossary":{"entries":[{"id":"pdf","short":"PDF","long":"Portable Document Format"}],"used":["pdf"]}})
}
const MIXED: &str = "# Own {#own}\n\nThe first words of it.\n\n:::toc\n:::\n\nSee :ref{#hives} and a :gls{pdf} file [@a].\n\n\
    ## Honey\n\n:index[Honey]{index=\"\"} The last words.\n\n:::index\n:::\n";
fn tree(view: &Snapshot) -> Value {
    let mut tree = view.document_tree();
    tree.as_object_mut().unwrap().remove("revision");
    tree
}

#[test]
fn an_edit_after_a_place_in_the_book_equals_a_fresh_document() {
    let own = json!({"citations":{"style":"ieee"},"layout":{"layoutType":"single"}});
    let mut session = session(MIXED, own.clone(), whole(2));
    session.compose().unwrap();
    let mut source = MIXED.to_owned();
    let changes = [
        ("first words", "first two words"),
        ("Honey\n\n", "Honey and wax\n\n"),
        ("#hives", "#spot"),
        ("[@a]", "[@a] here"),
        (":gls{pdf}", ":gls{pdf} or :gls{pdf}"),
        ("The last words.", "The last words.\n\nAnother block."),
        (":::index\n:::\n", ""),
    ];
    for (n, (from, to)) in changes.into_iter().enumerate() {
        // The outline follows the text at each key.
        let context = |n: usize| Some(BookContext::from_value(whole(2 + n / 2)).unwrap());
        session.place_in_book(None, context(n)).unwrap();
        let at = source.find(from).unwrap();
        let revision = session.document().revision();
        let edit = Edit { chapter: 0, bytes: at..at + from.len(), text: to, revision };
        let update = session.edit(edit).unwrap();
        source.replace_range(at..at + from.len(), to);
        let doc = Document::markdown(&*source).with_config(config(own.clone())).unwrap().with_context(context(n));
        let fresh = pages::engine().compose(&doc).unwrap();
        assert_eq!(tree(&update.snapshot), tree(&fresh), "{from}");
    }
}

#[test]
fn a_reader_of_changes_has_the_place_in_the_book() {
    let source = "# Own\n\n:::toc\n:::\n\n:::pagebreak\n\nThe text after them.\n";
    let mut session = session(source, json!({"layout":{"layoutType":"single"}}), whole(2));
    let mut held = HeldTree::new(&session.compose().unwrap());
    let mut book = whole(2);
    // Only a place in the text of another chapter: no page is set again, and
    // the reader has the one with the row.
    book["outline"][1]["headingSource"] = 5.into();
    let (view, composed) = session.place_in_book(None, Some(BookContext::from_value(book).unwrap())).unwrap();
    held.replaced(&view, composed);
    let changes = held.update(&view);
    assert!(!composed && changes["pages"][0].is_object() && changes["pages"][1] == 1, "{changes}");
    let (view, composed) = session.place_in_book(None, Some(BookContext::from_value(whole(4)).unwrap())).unwrap();
    held.replaced(&view, composed);
    let changes = held.update(&view);
    assert!(composed && changes.get("moves").is_none());
    assert_eq!(changes, view.document_tree());
}

#[test]
fn a_last_chapter_without_text_lists_the_works_once() {
    let words = text(&compose("", json!({"citations":{"style":"ieee"}}), whole(2)));
    assert_eq!(words.matches("[1]").count(), usize::from(cfg!(feature = "csl")), "{words}");
}

#[test]
fn a_context_of_another_form_is_refused() {
    for bad in [
        &b"[]"[..],
        b"{",
        br#"{"outline":{}}"#,
        br#"{"outline":[{"title":"x"}]}"#,
        br#"{"citations":{"items":[]}}"#,
        br#"{"glossary":{"entries":[{}]}}"#,
        br#"{"outline":[{"kind":"heading","level":9}]}"#,
    ] {
        assert!(BookContext::read(bad).is_err(), "{}", String::from_utf8_lossy(bad));
    }
    assert!(BookContext::read(b"{}").unwrap().is_empty());
}
