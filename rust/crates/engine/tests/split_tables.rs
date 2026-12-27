//! A table that is cut between columns or pages stays one table for
//! readers, and becomes one table per place in the page formats.
#![cfg(feature = "publication")]
use postext_engine::{CONFIG_VERSION, Document, Engine, Format, OpenOptions, Snapshot, vdt::Table};
use serde_json::json;
use std::{collections::BTreeMap, sync::Arc};

const ROWS: usize = 90;
const FONT: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");

fn book(overflow: &str, position: &str) -> Document {
    let mut rows = vec![json!([{"content":"Tide"},{"content":"Depth"}])];
    rows.extend((1..=ROWS).map(|n| json!([{"content":format!("tide-{n}.")},{"content":format!("{n} m")}])));
    let table = json!({"id":"tides","kind":"table","typeId":"table","caption":"Tides of the year",
        "placement":{"position":position},"table":{"model":{"headerRowCount":1,"rows":rows}}});
    let source = if position == "here" {
        "Before.\n\n::resource{id=\"tides\"}\n\nAfter."
    } else {
        "See :ref{id=\"tides\"}.\n\nAfter."
    };
    let preset = json!({"id":"tides","version":2,"name":"Tides","locale":"en-us","configVersion":CONFIG_VERSION,
        "config":{"layout":{"layoutType":"single"},"tableStyle":{"overflow":overflow}},
        "chapters":[{"file":"a.md","title":"Tides"}],"resources":[table]});
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    files.insert("preset.json".into(), serde_json::to_vec(&preset).unwrap().into());
    files.insert("a.md".into(), source.as_bytes().into());
    OpenOptions::default().from_provider(Arc::new(files)).unwrap()
}

fn compose(doc: &Document) -> Snapshot {
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans", "Source Code Pro"] {
        engine.register_font(family, FONT).unwrap();
    }
    engine.compose(doc).unwrap()
}

fn parts(view: &Snapshot) -> Vec<&Table> {
    view.pages().flat_map(|p| p.tables()).collect()
}

/// The text of the package entries whose name ends so.
fn story(bytes: &[u8], name: &str) -> String {
    let files = postext_compress::unzip(bytes, 32 << 20).unwrap().into_iter();
    files.filter(|f| f.name.ends_with(name.as_bytes())).map(|f| String::from_utf8(f.data).unwrap()).collect()
}

fn once(text: &str, what: &str) {
    for n in 1..=ROWS {
        assert_eq!(text.matches(&format!("tide-{n}.")).count(), 1, "{what} row {n}");
    }
}

#[test]
fn every_row_stands_once_under_its_repeated_header() {
    for position in ["here", "top"] {
        let view = compose(&book("split", position));
        let parts = parts(&view);
        assert!(parts.len() > 1, "{position}");
        let mut next = 0;
        for (i, t) in parts.iter().enumerate() {
            let part = t.part.as_ref().unwrap();
            assert_eq!((part.start, part.continues), (next, i + 1 < parts.len()));
            assert_eq!((t.rows, t.entire().rows), (ROWS + 1, ROWS + 1));
            assert!(t.cells.iter().any(|c| c.header && c.row == 0));
            next = part.end;
        }
        assert_eq!(next, ROWS + 1);
    }
}

#[test]
fn readers_get_one_table() {
    for position in ["here", "top"] {
        let view = compose(&book("split", position));
        let html = String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes.to_vec()).unwrap();
        assert_eq!(html.matches("<table").count(), 1);
        assert_eq!(html.matches("<tr").count(), ROWS + 1);
        once(&html, "reflowable");
    }
}

#[test]
fn page_formats_get_one_table_for_each_place() {
    for position in ["here", "top"] {
        let view = compose(&book("split", position));
        let parts = parts(&view).len();
        let html = String::from_utf8(view.export(Format::Html).unwrap().bytes.to_vec()).unwrap();
        assert_eq!(html.matches("<table").count(), parts);
        assert_eq!(html.matches("<tr").count(), ROWS + parts);

        let xml = story(&view.export(Format::DocxFacsimile).unwrap().bytes, "word/document.xml");
        assert_eq!(xml.matches("<w:tbl>").count(), parts);
        assert_eq!(xml.matches("<w:tr>").count() + xml.matches("<w:tr ").count(), ROWS + parts);
        once(&xml, "facsimile");
        let xml = story(&view.export(Format::DocxSemantic).unwrap().bytes, "word/document.xml");
        assert_eq!(xml.matches("<w:tbl>").count(), 1);
        once(&xml, "semantic");
    }
}

#[cfg(feature = "pdf")]
#[test]
fn a_tagged_pdf_has_one_table_with_every_row() {
    for (overflow, position) in [("split", "here"), ("split", "top"), ("clip", "top")] {
        let view = compose(&book(overflow, position));
        let shown = parts(&view).last().unwrap().end_row();
        let bytes = view.export(Format::Pdf).unwrap().bytes;
        let pdf = String::from_utf8_lossy(&bytes);
        let tags = |kind: &str| pdf.matches(&format!("/S /{kind} ")).count();
        assert_eq!((tags("Table"), tags("TR"), tags("TD")), (1, shown, 2 * (shown - 1)), "{overflow} {position}");
        assert_eq!((tags("TH"), tags("Caption")), (2, 1));
    }
}

#[test]
fn hidden_and_clipped_tables_do_not_go_on() {
    for overflow in ["hide", "clip"] {
        let view = compose(&book(overflow, "top"));
        let parts = parts(&view);
        assert!(parts.len() <= 1, "{overflow}");
        assert!(parts.iter().all(|t| t.end_row() < ROWS + 1 && !t.part.as_ref().unwrap().continues));
    }
}

#[test]
fn indesign_stories_have_the_rows_of_each_place() {
    let view = compose(&book("split", "top"));
    let xml = story(&view.export(Format::Idml).unwrap().bytes, ".xml");
    assert_eq!(xml.matches("<Row ").count(), ROWS + parts(&view).len());
    once(&xml, "InDesign");
}

#[test]
fn cells_after_the_cut_keep_their_marks_on_the_page() {
    use postext_engine::Chapter;
    let rows: String = (1..=ROWS).map(|n| format!("| [tide](https://1.org/{n}.) | `code{n}.` |\n")).collect();
    let manifest = json!({"version":1,"id":"t","name":"T","locale":"en","configVersion":CONFIG_VERSION,"markdown":"a.md",
        "config":{"layout":{"layoutType":"single"},"tableStyle":{"overflow":"split"}}});
    let chapter = Chapter::new("a.md", "", format!("Before.\n\n| A | B |\n|---|---|\n{rows}\nAfter."));
    let view = compose(&OpenOptions::default().from_parts(manifest, vec![chapter], Default::default()).unwrap());
    assert!(parts(&view).len() > 1);
    let html = String::from_utf8(view.export(Format::Html).unwrap().bytes).unwrap();
    let html = html.split_once("<main").unwrap().1;
    let epub = view.export(Format::EpubFixed).unwrap().bytes;
    for (name, text) in [("html", html), ("epub", &story(&epub, ".xhtml"))] {
        for n in 1..=ROWS {
            assert!(text.contains(&format!("href=\"https://1.org/{n}.\"")), "{name} link {n}");
        }
        assert!(text.matches("<code").count() >= ROWS, "{name} code");
    }
}
