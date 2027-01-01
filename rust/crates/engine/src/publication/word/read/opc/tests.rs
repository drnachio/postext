//! Scaled-down archive and batch budgets exercise the large book path
//! without a multi-hundred-megabyte fixture in the test suite.
use super::{
    super::{BookReview, REL, ReviewStatus, WORD},
    CancellationToken, Error, PKG, Parts, ReadOptions, Result, WordDocument,
};
use postext_compress::{ZipEntryInput, zip};

fn options() -> ReadOptions {
    ReadOptions {
        limits: crate::Limits { file_bytes: 4096, ..Default::default() },
        xml_nodes: 100,
        xml_batch_bytes: 2048,
        ..Default::default()
    }
}

fn story(n: usize) -> String {
    let rows = "<w:p><w:r><w:t>café</w:t></w:r></w:p>".repeat(n);
    format!(r#"<w:document xmlns:w="{WORD}"><w:body>{rows}</w:body></w:document>"#)
}

fn package(xml: &[u8], styles: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let rel = |kind, target| {
        format!(
            r#"<Relationships xmlns="{PKG}"><Relationship Id="rel" Type="{REL}/{kind}" Target="{target}"/></Relationships>"#
        )
    };
    let root = rel("officeDocument", "book/pages.xml");
    let links = rel("styles", styles);
    let mut files = vec![("_rels/.rels", root.as_bytes()), ("book/pages.xml", xml)];
    if !styles.is_empty() {
        files.push(("book/_rels/pages.xml.rels", links.as_bytes()));
    }
    files.extend_from_slice(extra);
    zip(&files
        .iter()
        .map(|(name, data)| ZipEntryInput { name: name.as_bytes(), data, level: 6, dos_date: 0, dos_time: 0 })
        .collect::<Vec<_>>())
}

fn parts<'a>(input: Vec<u8>, opts: &'a ReadOptions, cancel: &'a CancellationToken) -> Result<Parts<'a>> {
    Parts::streaming(input.into(), opts, cancel, 32 << 10, 5_000)
}

#[test]
fn only_the_streamed_main_story_gets_the_book_allowance() {
    let opts = options();
    let cancel = CancellationToken::new();
    let bytes = package(story(240).as_bytes(), "", &[]);
    assert!(matches!(WordDocument::open_with(&bytes[..], &opts, &cancel), Err(Error::Limit("file size"))));
    assert_eq!(parts(bytes.clone(), &opts, &cancel).unwrap().status().unwrap(), ReviewStatus::Absent);
    assert_eq!(parts(bytes.clone(), &opts, &cancel).unwrap().read().unwrap().block_count(), 240);
    let book = parts(bytes.clone(), &opts, &cancel).unwrap().review().unwrap();
    assert_eq!(book.0.block_count(), 0);
    // A foreign document without a map, trace or anchor does not collect
    // review records. The reader still visits all 240 paragraphs.
    assert_eq!(book.0.review.paragraphs, 240);
    assert!(book.0.review.loose.is_empty());
    // Verify the ordinary limits on a smaller file with many nodes.
    let dense = package(story(80).as_bytes(), "", &[]);
    assert!(WordDocument::open_with(&dense[..], &opts, &cancel).is_err());
    assert_eq!(parts(dense, &opts, &cancel).unwrap().read().unwrap().block_count(), 80);
    let narrow = Parts::streaming(bytes.clone().into(), &opts, &cancel, 32 << 10, 700).unwrap();
    assert!(narrow.read().is_err(), "nodes must accumulate across batches");
    cancel.cancel();
    assert!(matches!(BookReview::open(&bytes[..], &cancel), Err(Error::Cancelled)));
    assert!(matches!(BookReview::status(bytes, &cancel), Err(Error::Cancelled)));
}

#[test]
fn secondary_relationships_and_unused_entries_cannot_borrow_the_allowance() {
    let opts = options();
    let cancel = CancellationToken::new();
    let long = story(240);
    let main = long.as_bytes();
    let alias = package(main, "pages.xml", &[]);
    assert!(matches!(parts(alias, &opts, &cancel).unwrap().read(), Err(Error::Limit("file size"))));
    let unused = package(story(1).as_bytes(), "", &[("unused.bin", main)]);
    assert!(matches!(parts(unused.clone(), &opts, &cancel).unwrap().status(), Err(Error::Limit("file size"))));
    assert!(matches!(parts(unused, &opts, &cancel).unwrap().read(), Err(Error::Limit("file size"))));
    assert!(matches!(parts(package(main, "", &[("font.bin", main)]), &opts, &cancel), Err(Error::Limit("file size"))));
    let styles = format!("<styles>{}</styles>", "<s/>".repeat(150));
    let dense = package(main, "styles.xml", &[("book/styles.xml", styles.as_bytes())]);
    assert!(parts(dense, &opts, &cancel).unwrap().read().is_err());
}

#[test]
fn no_whole_part_fallback_or_partial_story_on_failure() {
    let opts = options();
    let cancel = CancellationToken::new();
    let xml = story(240);
    let utf16: Vec<u8> = std::iter::once(0xfeff).chain(xml.encode_utf16()).flat_map(u16::to_le_bytes).collect();
    let bytes = package(&utf16, "", &[]);
    assert!(matches!(parts(bytes, &opts, &cancel).unwrap().read(), Err(Error::Limit("file size"))));
    let bad_end = package(xml.trim_end_matches("</w:document>").as_bytes(), "", &[]);
    assert!(parts(bad_end, &opts, &cancel).unwrap().read().is_err());
    let too_large = package(story(1000).as_bytes(), "", &[]);
    assert!(matches!(parts(too_large, &opts, &cancel), Err(Error::Limit("file size"))));
    let huge_child = story(1).replace("café", &"é".repeat(3000));
    let bytes = package(huge_child.as_bytes(), "", &[]);
    assert!(matches!(parts(bytes, &opts, &cancel).unwrap().read(), Err(Error::Limit("Word XML batch"))));
}
