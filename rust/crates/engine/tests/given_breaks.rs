//! A paragraph that says where its lines end, `{breaks="27,49-"}`. The
//! hyphen it asks for is painted, and no copy of the text has it. The places
//! come from 1.x (`tests/chapter_rules.rs` and `tests/document_tree.rs`).
#![cfg(feature = "publication")]
use postext_engine::{
    Affinity, CONFIG_VERSION, Chapter, Document, Edit, Engine, ExportOptions, Format, OpenOptions, Point, Snapshot,
    publication::idml::LineBreaks,
};
use serde_json::{Value, json};

const TEXT: &str = "The mill stood by the river for more than two hundred years, and every family in the \
    village had carried its grain there on the first market day of the month.";
const PLACES: &str = " {breaks=\"27,49-,84,104\"}";

fn engine() -> Engine {
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    engine
}

fn read(markdown: &str, body: Value) -> Document {
    book(markdown, "en", body)
}

fn book(markdown: &str, locale: &str, body: Value) -> Document {
    let pt = |value: f64| json!({"value":value,"unit":"pt"});
    let config = json!({"locale":locale,"bodyText":body,"layout":{"layoutType":"single"},"cjk":{"paragraphStartBracket":"half"},"header":{"elements":[]},"footer":{"elements":[]},
        "page":{"sizePreset":"custom","width":pt(300.),"height":pt(420.)}});
    let manifest = json!({"version":1,"id":"text","name":"Text","locale":locale,"configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":config,"resources":[]});
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], Default::default()).unwrap()
}

fn compose(markdown: &str) -> Snapshot {
    engine().compose(&read(markdown, json!({}))).unwrap()
}

fn lines(book: &Snapshot) -> Vec<String> {
    book.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect()
}

const SET: [&str; 4] = [
    "The mill stood by the river",
    "for more than two hun-",
    "dred years, and every family in the",
    "village had carried",
];

#[test]
fn no_copy_of_the_text_has_the_hyphen() {
    let book = compose(&format!("{TEXT}{PLACES}\n"));
    assert_eq!(lines(&book)[..4], SET);
    let html = String::from_utf8(book.export(Format::Html).unwrap().bytes).unwrap();
    assert!(html.contains("hun") && !html.contains("hun-"), "the text layer has the hyphen");
    // The tree tells it from a hyphen of the text.
    let tree = book.document_tree().to_string();
    assert_eq!(tree.matches("\"givenBreakHyphen\":true").count(), 1);
    assert!(!tree.contains("hardHyphen"));
    #[cfg(feature = "pdf")]
    {
        let pdf = streams(&book.export(Format::Pdf).unwrap().bytes);
        assert_eq!(pdf.matches("/ActualText <FEFF>").count(), 1, "the hyphen is read");
    }
}

/// These files divide the text again, or have none of the lines.
#[test]
fn a_text_without_pages_is_the_one_without_the_places() {
    let (with, without) = (compose(&format!("{TEXT}{PLACES}\n")), compose(&format!("{TEXT}\n")));
    for format in [Format::HtmlReflowable, Format::Brf, Format::Jats] {
        let [a, b] = [&with, &without].map(|b| String::from_utf8_lossy(&b.export(format).unwrap().bytes).into_owned());
        assert!(!a.contains("breaks"), "{format:?} prints the places");
        assert_eq!(a, b, "{format:?}");
    }
    let mut options = ExportOptions::default();
    options.idml.line_breaks = LineBreaks::Reflow;
    for (format, part) in [(Format::Epub, ".xhtml"), (Format::Docx, "word/document.xml"), (Format::Idml, "Stories/")] {
        let [a, b] = [&with, &without].map(|b| {
            let files = postext_compress::unzip(&export(b, format, &options), 0).unwrap();
            let named = files.into_iter().map(|f| (String::from_utf8(f.name).unwrap(), f.data));
            let parts = named.filter(|(name, _)| name.contains(part));
            parts.map(|(_, data)| words(&String::from_utf8(data).unwrap())).collect::<String>()
        });
        assert!(a.contains("two hundred years"), "{format:?}: {a}");
        assert_eq!(a, b, "{format:?}");
    }
}

fn export(book: &Snapshot, format: Format, options: &ExportOptions) -> Vec<u8> {
    book.export_with(format, options, &Default::default(), |_| ()).unwrap().bytes
}

/// The text of a file, without its tags.
fn words(xml: &str) -> String {
    xml.split('<').filter_map(|part| part.split_once('>')).map(|(_, text)| text).collect()
}

#[test]
fn a_pointer_on_the_hyphen_is_at_the_cut_of_the_word() {
    let book = compose(&format!("{TEXT}{PLACES}\n"));
    let page = book.pages().next().unwrap();
    let line = page.lines().map(|(_, l)| l).find(|l| l.text() == SET[1]).unwrap();
    let bounds = line.advance_bounds();
    let hit = book.caret_at(0, Point::new(bounds.x + bounds.width - 1., bounds.y + bounds.height / 2.)).unwrap();
    assert_eq!((hit.offset.utf16, hit.affinity), (49, Affinity::Upstream));
}

/// The line leaves the column at its end, as in 1.x, whatever the alignment.
#[test]
fn a_line_that_is_too_wide_keeps_its_start() {
    let first = |markdown: &str, align: &str| {
        let page =
            json!({"textAlign":align,"fontSize":{"value":20,"unit":"pt"},"firstLineIndent":{"value":0,"unit":"pt"}});
        let book = engine().compose(&read(markdown, page)).unwrap();
        let line = book.pages().next().unwrap().lines().next().unwrap().1.advance_bounds();
        (line.x, line.width)
    };
    let (start, _) = first(TEXT, "left");
    for align in ["left", "center", "right"] {
        let (x, width) = first(&format!("{TEXT} {{breaks=\"104\"}}"), align);
        assert!(width > 900. && (x - start).abs() < 0.01, "{align}: {x} is not {start}");
    }
}

/// In 1.x the author chose the width of the line, so nothing is told, and a
/// bracket that opens it does not move it into the indent.
#[test]
fn a_given_line_of_japanese_is_a_line_of_1x() {
    let mut engine = Engine::new();
    let face =
        &include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    engine.register_font("Noto Serif JP", &face[..]).unwrap();
    let body = json!({"fontFamily":"Noto Serif JP","fontSize":{"value":20,"unit":"pt"},"firstLineIndent":{"value":20,"unit":"pt"}});
    let start = |markdown: &str| {
        let book = engine.compose(&book(markdown, "ja", body.clone())).unwrap();
        let x = book.pages().next().unwrap().lines().next().unwrap().1.advance_bounds().x;
        (x, book.document_tree().to_string().contains("Overflow"))
    };
    let words = "「かな」は1789ねんからここにあって、みんながよんだほんです。";
    let given = format!("{words} {{breaks=\"5\"}}");
    let ((own, _), (kept, _)) = (start(words), start(&given));
    assert!((kept - own - 10. * 300. / 72.).abs() < 0.01, "{own} {kept}");
    assert!(!start(&format!("1789{} {{breaks=\"30\"}}", "かなのほんです".repeat(6))).1);
}

/// A space without room stays after its word in the order of the pieces.
#[test]
fn a_tight_arabic_line_has_its_pieces_in_order() {
    let mut engine = Engine::new();
    let face = std::fs::read(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../apps/web/public/presets/alf-layla/fonts/Amiri-Regular.ttf"
    ));
    engine.register_font("Amiri", face.unwrap()).unwrap();
    let words = "كان الطاحون على ضفة النهر منذ أكثر من مئتي عام وكانت كل عائلة في القرية تحمل حبوبها إليه";
    let body = json!({"fontFamily":"Amiri","fontSize":{"value":20,"unit":"pt"},"textAlign":"justify"});
    let book = engine.compose(&book(&format!("{words} {{breaks=\"52\"}}"), "ar", body)).unwrap();
    let tree = book.document_tree();
    let line = &tree["pages"][0]["columns"][0]["blocks"][0]["lines"][0];
    assert!(line["justifiedSpaceRatio"].as_f64().unwrap() < 0., "{line}");
    assert_eq!(line["order"], Value::Null);
}

#[test]
fn an_edit_gives_the_pages_of_a_new_composition() {
    // The places have the hash of their lines from here on.
    let places = " {breaks=\"27:5e8083,49-:74903d,84:cde87e\"}";
    let engine = engine();
    let mut session = engine.session(read(&format!("Before it.\n\n{TEXT}{places}\n\nAfter it.\n"), json!({}))).unwrap();
    session.compose().unwrap();
    let edits = [
        ("river", "rivers"),
        ("rivers", "river"),
        ("dred years", "dred old years"),
        ("49-", "48-"),
        ("{breaks", "breaks"),
        ("After", "Then"),
    ];
    for (old, new) in edits {
        let view = session.snapshot().unwrap().clone();
        let source = view.document().chapter(0).unwrap().source.clone();
        let text = source.slice(0..source.len().utf8).unwrap().into_owned();
        let at = text.find(old).unwrap();
        session.edit(Edit::new(&view, 0, at..at + old.len(), new)).unwrap();
        let now = session.snapshot().unwrap();
        let fresh = engine.compose(now.document()).unwrap();
        assert_eq!(now.document_tree(), fresh.document_tree(), "{old} for {new}");
    }
}

/// The content of a file with its streams open.
#[cfg(feature = "pdf")]
fn streams(bytes: &[u8]) -> String {
    let find = |b: &[u8], w: &[u8]| b.windows(w.len()).position(|s| s == w);
    let mut out = String::new();
    let mut rest = bytes;
    while let Some(at) = find(rest, b"stream\n") {
        rest = &rest[at + 7..];
        let Some(end) = find(rest, b"\nendstream") else { break };
        // Two bytes open a zlib stream and four close it.
        if let Some(Ok(data)) =
            rest[..end].get(2..end.saturating_sub(4)).map(|b| postext_compress::inflate_raw(b, 1 << 22))
        {
            out.push_str(&String::from_utf8_lossy(&data));
        }
        rest = &rest[end + 10..];
    }
    out
}
