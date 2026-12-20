#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, zip};
use postext_engine::{
    CancellationToken,
    publication::idml::{Code, Limits, MIMETYPE, Package},
};

fn stored(entries: &[(&str, &[u8])]) -> Vec<u8> {
    zip(&entries
        .iter()
        .map(|(name, data)| ZipEntryInput { name: name.as_bytes(), data, level: 0, dos_time: 0, dos_date: 33 })
        .collect::<Vec<_>>())
}

const MAP: &[u8] = b"<Document/>";
const HOST: &[u8] = include_bytes!("../../../../packages/postext-idml/src/__fixtures__/reference.idml");

#[test]
fn reads_all_eight_reference_archives_in_memory() {
    let files = &[
        HOST,
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/anchored.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/book-flow.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/cjk-rtl.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/links-notes.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/magazine-pages.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/styles.idml"),
        include_bytes!("../../../../packages/postext-idml/src/__fixtures__/corpus/tables.idml"),
    ];
    let (mut count, mut size) = (0, 0);
    for input in files {
        let pkg = Package::open(input).unwrap();
        assert_eq!(pkg.mimetype(), Some(MIMETYPE));
        assert!(pkg.text("./designmap.xml").unwrap().unwrap().contains("<Document"));
        for name in pkg.names() {
            assert!(pkg.contains(name));
            count += 1;
            size += pkg.bytes(name).unwrap().unwrap().len();
            if name.ends_with(".xml") {
                let xml = pkg.xml(name, Limits::default(), &CancellationToken::new()).unwrap().unwrap();
                assert!(!xml.root.local().is_empty());
            }
        }
    }
    assert_eq!((count, size), (159, 1834361));
}

#[test]
fn trailing_damage_is_checked_on_demand_and_never_partially_returned() {
    let large = "independent byte stream".repeat(9000);
    let mut raw = stored(&[("designmap.xml", MAP), ("Links/example.bin", large.as_bytes())]);
    let at = raw.windows(12).position(|w| w == b"independent ").unwrap();
    raw[at + large.len() - 1] ^= 1;
    let pkg = Package::open(&raw).unwrap();
    assert!(pkg.mimetype().is_none());
    assert_eq!(pkg.bytes("designmap.xml").unwrap().unwrap(), MAP);
    let err = pkg.bytes("Links\\example.bin").unwrap_err();
    assert_eq!(err.code, Code::Malformed);
    assert_eq!(err.part.as_deref(), Some("Links/example.bin"));
    assert!(pkg.bytes("Links/missing").unwrap().is_none());
}

#[test]
fn bounds_apply_before_inflation_and_cancellation_remains_distinct() {
    let token = CancellationToken::new();
    let data = stored(&[("designmap.xml", MAP), ("extra", b"1234")]);
    let small = Limits { max_total_bytes: MAP.len() + 4, max_part_bytes: MAP.len(), max_parts: 2, ..Limits::default() };
    assert!(Package::open_with(&data, small, &token).is_ok());
    for (limits, code) in [
        (Limits { max_parts: 1, ..small }, Code::TooManyParts),
        (Limits { max_total_bytes: MAP.len() + 3, ..small }, Code::TooLarge),
        (Limits { max_total_bytes: 0, ..small }, Code::TooLarge),
        (Limits { max_part_bytes: MAP.len() - 1, ..small }, Code::TooLarge),
        (Limits { max_archive_bytes: data.len() - 1, ..small }, Code::TooLarge),
    ] {
        assert_eq!(Package::open_with(&data, limits, &token).err().unwrap().code, code);
    }
    let pkg = Package::open(&data).unwrap();
    token.cancel();
    assert_eq!(Package::open_with(&data, small, &token).err().unwrap().code, Code::Cancelled);
    assert_eq!(pkg.bytes_with("extra", &token).unwrap_err().code, Code::Cancelled);
}

#[test]
fn relative_names_and_error_codes_are_unambiguous() {
    let mut indd = [0; 64];
    indd[..4].copy_from_slice(&[6, 6, 0xed, 0xf5]);
    assert_eq!(Package::open(&indd).err().unwrap().code, Code::Indd);
    assert_eq!(Package::open(b"text").err().unwrap().code, Code::NotZip);
    for bytes in [
        stored(&[("word/document.xml", MAP)]),
        stored(&[("mimetype", b"application/epub+zip"), ("designmap.xml", MAP)]),
    ] {
        assert_eq!(Package::open(&bytes).err().unwrap().code, Code::NotIdml)
    }
    let repeated = stored(&[("designmap.xml", MAP), ("./designmap.xml", MAP)]);
    assert_eq!(Package::open(&repeated).err().unwrap().code, Code::Malformed);
    let data = stored(&[("designmap.xml", b"\xef\xbb\xbf<Document/>"), ("Stories//./s.xml", b"abc"), ("../x", b"bad")]);
    let pkg = Package::open(&data).unwrap();
    assert_eq!(pkg.text("designmap.xml").unwrap().as_deref(), Some("<Document/>"));
    assert_eq!(pkg.names().collect::<Vec<_>>(), ["designmap.xml", "Stories/s.xml"]);
    for key in ["../x", "/x", "\\x", "./C:/a", "..\\x", "x\0", "folder/../x"] {
        assert!(!pkg.contains(key));
        assert_eq!(pkg.bytes(key).unwrap_err().code, Code::UnsafePath);
    }
    for end in 0..data.len() {
        assert!(Package::open(&data[..end]).is_err());
    }
}

fn parse(
    source: &str,
    limits: Limits,
) -> postext_engine::publication::idml::Result<postext_engine::publication::idml::xml::Part> {
    let bytes = stored(&[("designmap.xml", source.as_bytes())]);
    Package::open(&bytes)?.xml("designmap.xml", limits, &CancellationToken::new()).map(Option::unwrap)
}

#[test]
fn text_and_property_trees_keep_names_instructions_entities_and_whitespace() {
    use postext_engine::publication::idml::xml::Node;
    let data = r#"<?xml version="1.0"?><?aid product="21.6(57)"?>
        <!DOCTYPE idPkg:Story [<!ENTITY ext SYSTEM "file:///never">]>
        <idPkg:Story><Story Self="s&amp;&#x31;" Hidden="false"><Properties>
        <Width type="unit">12 pt</Width></Properties>
        <Content>  A&amp;&#65;&#x1f989;&ext;&unknown;&#0;<?ACE 4?>  </Content>
        <Content><![CDATA[<em>&lt;</em>]]></Content></Story></idPkg:Story>"#;
    let doc = parse(data, Limits::default()).unwrap();
    assert_eq!(doc.prolog.len(), 1);
    assert_eq!(doc.prolog[0].pi, "aid");
    assert_eq!(doc.prolog[0].data, "product=\"21.6(57)\"");
    assert_eq!(doc.root.name, "idPkg:Story");
    assert_eq!(doc.root.local(), "Story");
    let story = doc.root.child("Story").unwrap();
    assert_eq!(story.attr("Self"), Some("s&1"));
    assert_eq!(story.boolean("Hidden"), Some(false));
    assert_eq!(story.property("Width").unwrap().text(), "12 pt");
    let content = story.child("Content").unwrap();
    assert_eq!(content.text(), "  A&A🦉&ext;&unknown;&#0;  ");
    assert!(matches!(&content.children[1],Node::Instruction(op) if op.pi=="ACE" && op.data=="4"));
    assert_eq!(story.named("Content").nth(1).unwrap().text(), "<em>&lt;</em>");
    assert_eq!(
        doc.root.descendants().map(|e| e.local()).collect::<Vec<_>>(),
        ["Story", "Properties", "Width", "Content", "Content"]
    );
}

#[test]
fn interrupted_content_is_readable_and_pathological_parts_are_bounded() {
    let part = parse("<Story><Content>Kept</Content><Content>cut he", Limits::default()).unwrap();
    assert_eq!(part.root.text(), "Keptcut he");
    let part = parse("<Story><Range><Content>A</Story>", Limits::default()).unwrap();
    assert_eq!(part.root.text(), "A");
    for raw in ["no document", "", &"<Group>".repeat(10000), &"<".repeat(1_000_000)] {
        let error = parse(raw, Limits::default()).unwrap_err();
        assert_eq!(error.code, Code::Malformed);
        assert_eq!(error.part.as_deref(), Some("designmap.xml"));
    }
    let limit = Limits { max_depth: 1, ..Limits::default() };
    assert_eq!(parse("<Document><Spread></Spread></Document>", limit).unwrap_err().code, Code::Malformed);
    let limit = Limits { max_nodes: 2, ..Limits::default() };
    assert_eq!(parse("<Document><Page/><Page/></Document>", limit).unwrap_err().code, Code::TooLarge);
    let nested = format!("{}x{}", "<A>".repeat(256), "</A>".repeat(256));
    assert_eq!(parse(&nested, Limits::default()).unwrap().root.text(), "x");
}
