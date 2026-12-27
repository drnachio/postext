//! The number of workers changes the time and nothing else.
use postext_engine::{CancellationToken, Chapter, Document, Engine, Error, Snapshot, Stage};
use serde_json::{Value, json};
use std::fmt::Write;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn engine(threads: usize) -> Engine {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    engine.options_mut().threads = threads;
    engine
}
/// Text, lists, poems, formulas, boxes and notes that count by page.
fn chapter(extra: &str) -> String {
    let mut out = String::from("# A chapter\n\n");
    for n in 0..90 {
        writeln!(out, "## Part {n}\n").unwrap();
        writeln!(
            out,
            "Paragraph {n} has *some* words, $x_{{{n}}}^2$ and a note.[^n{n}] {}\n",
            "It goes on for a while so that it takes several lines. ".repeat(4 + n % 5)
        )
        .unwrap();
        writeln!(out, "- One item\n- Another item that is longer\n\n1. First\n2. Second\n").unwrap();
        writeln!(out, ":::verse\nA line of a poem\nand the next {n}\n\nAnother stanza\n:::\n").unwrap();
        writeln!(out, ":::callout\nA remark with **strong** words.\n:::\n").unwrap();
        writeln!(out, "[^n{n}]: The note number {n} has its own words.\n").unwrap();
        if n == 60 {
            writeln!(out, "{extra}\n").unwrap();
        }
    }
    out
}
fn document(extra: &str) -> Document {
    let config = json!({"footnotes": {"numbering": "page"}});
    let chapters = vec![Chapter::new("a.md", "A", chapter(extra)), Chapter::new("b.md", "B", chapter(""))];
    Document::book("T", "en", chapters, config).unwrap()
}
fn tree(v: &Snapshot) -> Value {
    v.document_tree()
}

#[test]
fn several_workers_give_the_pages_of_one() {
    // The characters that the font lacks have to be told in their order.
    for extra in ["", "Some 漢字 here and $\\nosuch$ there."] {
        let doc = document(extra);
        let one = engine(1).compose(&doc).unwrap();
        let several = engine(5).compose(&doc).unwrap();
        assert!(one.page_count() > 40, "{}", one.page_count());
        assert_eq!(one.page_count(), several.page_count());
        assert_eq!(one.diagnostics(), several.diagnostics());
        assert!((0..one.page_count()).all(|n| one.page(n) == several.page(n)));
        assert_eq!(tree(&one), tree(&several));
        assert_eq!(one.findings(), several.findings());
        assert_eq!(one.statistics(), several.statistics());
        assert_eq!(one.diagnostics().iter().any(|d| d.code == "missing-glyphs"), !extra.is_empty());
    }
}

#[test]
fn errors_and_cancellation_leave_nobody_at_work() {
    let doc = document("Some 漢字 here.");
    for threads in [1, 4] {
        let mut engine = engine(threads);
        engine.options_mut().strict_fonts = true;
        assert!(matches!(engine.compose(&doc), Err(Error::MissingFont(_))));
    }
    let cancel = CancellationToken::new();
    let mut session = engine(4).session(doc).unwrap();
    let result = session.compose_with(&cancel, |p| {
        if p.stage == Stage::Measure {
            cancel.cancel();
        }
    });
    assert!(matches!(result, Err(Error::Cancelled)));
    assert!(session.compose().is_ok());
}
