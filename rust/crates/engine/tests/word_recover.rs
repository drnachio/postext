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
    edited(bytes, true, f)
}
fn edited(bytes: &[u8], remove_map: bool, f: impl Fn(&str, String) -> String) -> Vec<u8> {
    let mut entries = unzip(bytes, 16 << 20).unwrap();
    if remove_map {
        entries.retain(|e| !e.name.starts_with(b"customXml/"));
    }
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
    use postext_engine::publication::word::{BookReview, ReviewStatus};
    let cancel = postext_engine::CancellationToken::new();
    assert_eq!(BookReview::status(&bytes[..], &cancel).unwrap(), ReviewStatus::Lost);
    let mut review = BookReview::open(&bytes[..], &cancel).unwrap();
    assert!(review.map_lost());
    let compact_notes = review.recover(book, &cancel).unwrap().expect("a recovered book");
    let compact = review.apply(book, &cancel).unwrap();
    let mut file = WordDocument::open(bytes).unwrap();
    assert!(file.map_lost());
    let notes = file.recover(book).unwrap().expect("a map");
    let complete = file.apply(book).unwrap();
    assert_eq!(compact_notes, notes);
    assert_eq!(compact.changes, complete.changes);
    assert_eq!(compact.comments, complete.comments);
    for i in 0..book.chapter_count() {
        assert_eq!(text(&compact.document, i), text(&complete.document, i));
    }
    (notes, complete.document)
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
fn a_pasted_review_map_cannot_authorize_an_edit() {
    let draft = book(FIRST, SECOND);
    let bytes = export(&draft);
    let original = WordDocument::open(bytes.clone()).unwrap();
    let wrong = edited(&bytes, false, |name, xml| match name {
        "docProps/custom.xml" => xml.replace(original.export_id().unwrap(), "another-export"),
        "word/document.xml" => xml.replace("Dawn", "Moonrise"),
        _ => xml,
    });
    use postext_engine::{
        CancellationToken,
        publication::word::{ReadOptions, ReviewStatus},
    };
    let status = |b: &[u8]| WordDocument::review_status(b, &ReadOptions::default(), &CancellationToken::new()).unwrap();
    assert_eq!(status(&bytes), ReviewStatus::Embedded);
    assert_eq!(status(&wrong), ReviewStatus::Lost);
    assert_eq!(
        status(&saved(&bytes, |part, xml| if part == "docProps/custom.xml" {
            xml.replace("postext.exportId", "other.id")
        } else {
            xml
        })),
        ReviewStatus::Lost
    );
    let other: &[u8] = include_bytes!("../../../../packages/postext/src/word/__fixtures__/old-lantern.docx");
    assert_eq!(status(other), ReviewStatus::Absent);
    let mut returned = WordDocument::open(wrong).unwrap();
    assert!(returned.export_id().is_none());
    assert!(returned.map_lost());
    assert!(returned.apply(&draft).is_err());
    // An explicit recovery against the right manuscript is still possible.
    let notes = returned.recover(&draft).unwrap().unwrap();
    assert!(notes.contains(&RecoveryNote::MapRebuilt));
    assert_eq!(returned.export_id(), Some("another-export"));
    assert_eq!(text(&returned.apply(&draft).unwrap().document, 1), SECOND.replace("Dawn", "Moonrise"));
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

#[test]
fn clearing_a_story_does_not_orphan_its_surviving_note_call() {
    let source = "First call.[^a] Then more text.\n\nSecond call.[^b] And the end.\n\n\
                  [^a]: Note to clear.\n\n[^b]: Another note.\n";
    let kept = book(source, SECOND);
    for remove_bookmark in [true, false] {
        let bytes = saved(&export(&kept), |name, xml| {
            if name == "word/footnotes.xml" {
                assert!(xml.contains("Note to clear."));
                let mut xml = xml.replace("Another note.", "A later note.");
                let text = xml.find("Note to clear.").unwrap();
                if remove_bookmark {
                    let from = xml[..text].rfind("<w:bookmarkStart ").unwrap();
                    let end = text + xml[text..].find("<w:bookmarkEnd ").unwrap();
                    let to = end + xml[end..].find("/>").unwrap() + 2;
                    xml.replace_range(from..to, "");
                    xml
                } else {
                    xml.replace("Note to clear.", "")
                }
            } else {
                xml
            }
        });
        let (_, after) = back(bytes, &kept);
        let result = text(&after, 0);
        let removed = if remove_bookmark { " Note to clear." } else { "Note to clear." };
        assert_eq!(result, source.replace(removed, "").replace("Another note.", "A later note."));
        let next = export(&after);
        let parts = unzip(&next, 16 << 20).unwrap();
        let xml = |name: &[u8]| {
            let entry = parts.iter().find(|e| e.name == name).unwrap();
            std::str::from_utf8(&entry.data).unwrap()
        };
        let story = xml(b"word/document.xml");
        assert_eq!(story.matches("<w:footnoteReference ").count(), 2);
        assert!(!story.contains("[^a]"));
        assert!(xml(b"word/footnotes.xml").contains("A later note."));
        assert!(!WordDocument::open(next).unwrap().apply(&after).unwrap().changed());
    }
}

#[test]
fn editor_rebuild_respects_the_current_chapter_order_and_embedded_map() {
    use postext_engine::{
        CancellationToken, ExportOptions,
        publication::word::{ChapterIdentity, Editor},
    };
    let ids = ["desk/../dusk", "file:two"];
    let source = "Watching.\r\n\r\nMoon over 🐚 sand.";
    let draft = book(source, "Early light.");
    let manuscript = draft.manuscript().unwrap();
    let editor = Editor {
        chapters: ids.iter().map(|id| ChapterIdentity { id: (*id).into(), title: None }).collect(),
        created_at: Some("2026-03-08T10:12:34.125Z".into()),
        ..Editor::default()
    };
    let token = CancellationToken::new();
    let mut options = ExportOptions::default();
    options.metadata.modified = "2026-03-08T10:12:34Z".into();
    let format = Format::DocxSemantic;
    let original = editor.export(&manuscript, format, &options, &token).unwrap().bytes;
    let mut with = WordDocument::open(original.clone()).unwrap();
    assert!(!with.restore_review(b"invalid", &token).unwrap());
    assert!(!with.apply_named(&draft, ids, &token).unwrap().changed());

    let returned = saved(&original, story("sand.", "stones."));
    let mut file = WordDocument::open(returned).unwrap();
    let rebuild = |book: &Document| file.rebuild_review(book, &editor, &options, false, &token).unwrap();
    assert!(rebuild(&book("Unrelated project.", "Other material.")).is_none());
    let restored = rebuild(&draft).expect("editor review");
    assert_eq!(restored, rebuild(&draft).unwrap());
    assert!(file.map_lost());
    let mut invalid: serde_json::Value = serde_json::from_slice(&restored).unwrap();
    let mut other = invalid.clone();
    other["map"]["exportId"] = "unrelated".into();
    assert!(file.restore_review(&serde_json::to_vec(&other).unwrap(), &token).is_err());
    assert!(file.map_lost());
    assert_eq!(invalid["map"]["createdAt"], "2026-03-08T10:12:34.125Z");
    assert_eq!(invalid["map"]["chapters"][0]["id"], ids[0]);
    let id = invalid["map"]["fragments"][0]["id"].as_str().unwrap().to_string();
    invalid["looks"][id] = json!([[999, "i"]]);
    assert!(file.restore_review(&serde_json::to_vec(&invalid).unwrap(), &token).is_err());
    assert!(file.map_lost());
    assert!(file.restore_review(&restored, &token).unwrap());
    let current = book("Early light.", source);
    let result = file.apply_named(&current, [ids[1], ids[0]], &token).unwrap();
    assert_eq!(text(&result.document, 0), "Early light.");
    assert_eq!(text(&result.document, 1), source.replace("sand.", "stones."));
    assert_eq!(result.changes[0].chapter, ids[0]);
    assert!(result.changes[0].start.utf16 >= 13);
    assert_eq!(text(&current, 1), source);
}

#[test]
fn without_any_bookmark_a_named_chapter_needs_its_original_text() {
    let source = "Back on the far shore.\n\nThe tale ends here.\n";
    let original = Document::markdown(source);
    let bytes = saved(&export(&original), |name, mut xml| {
        if name == "word/document.xml" {
            assert!(xml.contains("<w:bookmarkStart "));
            assert!(xml.contains("<w:bookmarkEnd "));
            while let Some(at) = xml.find("<w:bookmark") {
                let end = at + xml[at..].find("/>").unwrap() + 2;
                xml.replace_range(at..end, "");
            }
            xml = xml.replace("far shore", "green island");
        }
        xml
    });
    let mut file = WordDocument::open(bytes).unwrap();
    // Matching chapter names alone do not identify the text of an export.
    for other in
        [Document::markdown("Three cheers for the new year."), book("The patient sleeps.", "Near the cottage.")]
    {
        assert_eq!(file.recover(&other).unwrap(), None);
        assert!(file.map_lost());
    }
    // A failed attempt leaves the file available to its original author.
    let notes = file.recover(&original).unwrap().expect("the original manuscript");
    assert_eq!(notes, [RecoveryNote::MapRebuilt]);
    let review = file.apply(&original).unwrap();
    assert_eq!(text(&review.document, 0), source);
}
