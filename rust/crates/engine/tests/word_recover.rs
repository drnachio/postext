//! Word files whose export map went with their editor. Google Docs drops
//! every custom XML part and keeps the properties and the bookmarks.
#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, unzip, zip};
use postext_engine::{
    Chapter, Document, Format,
    publication::word::{RecoveryNote, WordDocument},
};
use serde_json::json;

const FIRST: &str = "# Dusk\n\nA small light in the garden, and *nobody* near it.\n\n\
    The gate stood open all night long.[^n]\n\nNo sound came from the road below.\n\n[^n]: A note on the gate.";
const SECOND: &str = "# Dawn\n\nOther pages follow here, one after the other.\\\nThey end.";

fn book(first: &str, second: &str) -> Document {
    Document::book(
        "Notebook",
        "en",
        vec![Chapter::new("one.md", "First", first), Chapter::new("two.md", "Last", second)],
        json!({}),
    )
    .unwrap()
}
fn text(book: &Document, chapter: usize) -> String {
    book.chapter(chapter).unwrap().source.text().into_owned()
}
fn export(book: &Document) -> Vec<u8> {
    book.manuscript().unwrap().export(Format::DocxSemantic).unwrap().bytes
}
/// The file without its map, with every part changed by `f`.
fn saved(bytes: &[u8], f: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut entries = unzip(bytes, 16 << 20).unwrap();
    entries.retain(|e| !e.name.starts_with(b"customXml/"));
    for e in &mut entries {
        let name = String::from_utf8(e.name.clone()).unwrap();
        if name.ends_with(".xml") {
            e.data = f(&name, String::from_utf8(std::mem::take(&mut e.data)).unwrap()).into_bytes();
        }
    }
    zip(&entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect::<Vec<_>>())
}
/// Replaces a text of the story, which has to be there.
fn story(from: &'static str, to: &'static str) -> impl Fn(&str, String) -> String {
    move |name, xml| {
        if name != "word/document.xml" {
            return xml;
        }
        assert!(xml.contains(from), "no {from}");
        xml.replacen(from, to, 1)
    }
}
fn same(_: &str, xml: String) -> String {
    xml
}
/// The file read against `book`: its notes and the book with the edits.
fn back(bytes: Vec<u8>, book: &Document) -> (Vec<RecoveryNote>, Document) {
    let mut file = WordDocument::open(bytes).unwrap();
    assert!(file.map_lost());
    let notes = file.recover(book).unwrap().expect("a map");
    (notes, file.apply(book).unwrap().document)
}

#[test]
fn an_unedited_file_changes_nothing() {
    let book = book(FIRST, SECOND);
    let (notes, after) = back(saved(&export(&book), same), &book);
    assert_eq!(notes, [RecoveryNote::MapRebuilt]);
    assert_eq!((text(&after, 0), text(&after, 1)), (FIRST.into(), SECOND.into()));
}
#[test]
fn edits_come_back_to_their_source() {
    let book = book(FIRST, SECOND);
    let bytes = export(&book);
    let (_, after) = back(saved(&bytes, story("small light", "silver light")), &book);
    assert_eq!(text(&after, 0), FIRST.replace("small", "silver"));
    // The emphasis of the book stays, and one taken away goes.
    let (_, after) = back(saved(&bytes, story("nobody", "no one")), &book);
    assert_eq!(text(&after, 0), FIRST.replace("nobody", "no one"));
    let (_, after) = back(
        saved(
            &bytes,
            |name, xml| if name == "word/footnotes.xml" { xml.replace("on the gate", "on gates") } else { xml },
        ),
        &book,
    );
    assert_eq!(text(&after, 0), FIRST.replace("on the gate", "on gates"));
}
#[test]
fn a_paragraph_without_its_bookmark_is_known_by_its_place() {
    let book = book(FIRST, SECOND);
    let bytes = saved(&export(&book), |name, xml| {
        if name != "word/document.xml" {
            return xml;
        }
        let at = xml.find("No sound came").unwrap();
        let mark = xml[..at].rfind("_ptx_").unwrap();
        format!("{}_was_{}", &xml[..mark], xml[mark + 5..].replacen("No sound came", "No voice came", 1))
    });
    let (_, after) = back(bytes, &book);
    assert_eq!(text(&after, 0), FIRST.replace("No sound", "No voice"));
}
#[test]
fn a_book_that_changed_keeps_what_it_gained() {
    let bytes = saved(&export(&book(FIRST, SECOND)), story("small light", "silver light"));
    let grown = FIRST.replace("The gate stood", "A cat went by, black as the wall behind it.\n\nThe gate stood");
    let now = book(&grown, SECOND);
    let (notes, after) = back(bytes, &now);
    assert_eq!(text(&after, 0), grown.replace("small", "silver"));
    let [RecoveryNote::MapRebuilt, RecoveryNote::BookChanged { chapters, unverified: false, left }] = &notes[..] else {
        panic!("{notes:?}");
    };
    assert_eq!(chapters, &["one.md"]);
    assert_eq!((left.unplaced, left.foreign), (1, 0));
}
#[test]
fn a_chapter_that_the_book_lost_is_told() {
    let bytes = saved(&export(&book(FIRST, SECOND)), story("small light", "silver light"));
    let one = Document::book("Notebook", "en", vec![Chapter::new("one.md", "First", FIRST)], json!({})).unwrap();
    let (notes, after) = back(bytes, &one);
    assert!(notes.contains(&RecoveryNote::ChaptersMissing { count: 1 }));
    assert_eq!(text(&after, 0), FIRST.replace("small", "silver"));
}
#[test]
fn a_file_without_properties_is_read_and_said_to_be_unverified() {
    let book = book(FIRST, SECOND);
    let bytes =
        saved(
            &export(&book),
            |name, xml| {
                if name == "docProps/custom.xml" { xml.replace("postext.", "other.") } else { xml }
            },
        );
    let (notes, after) = back(bytes, &book);
    assert_eq!(notes, [RecoveryNote::MapRebuilt, RecoveryNote::BookUnverified]);
    assert_eq!(text(&after, 0), FIRST);
}
#[test]
fn another_writer_or_another_book_is_told_apart() {
    let kept = book(FIRST, SECOND);
    let native = |name: &str, xml: String| {
        if name != "docProps/custom.xml" {
            return xml;
        }
        assert!(xml.contains("postext-native-word-semantic"));
        xml.replace("postext-native-word-semantic", "postext-word-semantic")
    };
    let (notes, after) = back(saved(&export(&kept), native), &kept);
    assert!(notes.iter().any(|n| n.code() == "writer-changed"), "{notes:?}");
    assert_eq!((text(&after, 0), text(&after, 1)), (FIRST.into(), SECOND.into()));
    // The breaks, the capitals and the marks of the other writer are no edits.
    let styled = |name: &str, xml: String| {
        let xml = native(name, xml);
        let xml = xml.replace(">Dawn<", ">DAWN<").replace("<w:br/>", r#"<w:t xml:space="preserve"> </w:t>"#);
        xml.replace("They end.", "They ended.")
    };
    let (_, after) = back(saved(&export(&kept), styled), &kept);
    assert_eq!(text(&after, 1), SECOND.replace("end.", "ended."));

    let other = Document::markdown("# Sums\n\nTwo and two make four in every case.");
    let mut file = WordDocument::open(saved(&export(&kept), same)).unwrap();
    assert_eq!(file.recover(&other).unwrap(), None);
    assert!(file.map_lost());
}
#[test]
fn a_file_with_its_map_or_without_any_is_not_recovered() {
    let kept = book(FIRST, SECOND);
    let mut file = WordDocument::open(export(&kept)).unwrap();
    assert!(!file.map_lost() && file.recover(&kept).unwrap().is_none());
    let old: &[u8] = include_bytes!("../../../../packages/postext/src/word/__fixtures__/old-lantern.docx");
    let mut file = WordDocument::open(old).unwrap();
    assert!(!file.map_lost() && file.recover(&kept).unwrap().is_none());
}
/// What the source writes otherwise than the page shows keeps its source.
#[test]
fn characters_written_otherwise_are_not_edits() {
    let source = "One\\\ntwo \\* \"three\" &amp; four... five:tab six.";
    let kept = book(source, SECOND);
    let bytes = export(&kept);
    let revision = WordDocument::open(bytes.clone()).unwrap().apply(&kept).unwrap();
    assert!(!revision.changed(), "{:?}", revision.changes);
    let (_, after) = back(saved(&bytes, story("six", "seven")), &kept);
    assert_eq!(text(&after, 0), source.replace("six", "seven"));
}

#[cfg(feature = "raster")]
#[test]
fn drawn_diagrams_need_no_faces_to_come_back() {
    const FENCE: &str =
        "One.\n\n```mermaid {caption=\"The way home\"}\nflowchart LR\n  A[Start] --> B[End]\n```\n\nTwo.";
    let book = book(FENCE, SECOND);
    let mut fonts = postext_engine::FontLibrary::new();
    let face: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    fonts.register("EB Garamond", face).unwrap();
    let drawn = book.manuscript().unwrap().with_fonts(&fonts).export(Format::DocxSemantic).unwrap().bytes;
    // Drawn or left as source, the file is known again.
    for bytes in [drawn, export(&book)] {
        let (notes, after) = back(saved(&bytes, story("Two.", "Three.")), &book);
        assert_eq!(notes, [RecoveryNote::MapRebuilt]);
        assert_eq!(text(&after, 0), FENCE.replace("Two.", "Three."));
    }
}
