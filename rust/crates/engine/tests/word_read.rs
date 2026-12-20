#![cfg(feature = "publication")]
use postext_compress::{ZipEntryInput, zip};
use postext_engine::{
    CancellationToken, Document, Engine, Error, Format,
    publication::word::{ChapterMode, ImportOptions, ReadOptions, WordDocument},
};
use serde_json::json;
use std::sync::Arc;
const OLD: &[u8] = include_bytes!("../../../../packages/postext/src/word/__fixtures__/old-lantern.docx");
const NS: &str = r#"xmlns:d="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main""#;
const PKG: &str = "http://schemas.openxmlformats.org/package/2006/relationships";
const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
fn package(xml: &[u8], links: &str, extra: &[(&str, &[u8])]) -> Vec<u8> {
    let root = format!(
        r#"<Relationships xmlns="{PKG}"><Relationship Id="root" Type="{REL}/officeDocument" Target="/book/main.xml"/></Relationships>"#
    );
    let links = format!(r#"<Relationships xmlns="{PKG}">{links}</Relationships>"#);
    let entries =
        [("_rels/.rels", root.as_bytes()), ("book/main.xml", xml), ("book/_rels/main.xml.rels", links.as_bytes())];
    zip(&entries
        .iter()
        .chain(extra.iter())
        .map(|(name, data)| ZipEntryInput { name: name.as_bytes(), data, level: 6, dos_date: 0, dos_time: 0 })
        .collect::<Vec<_>>())
}
fn story(body: &str) -> String {
    format!(r#"<d:document {NS}><d:body>{body}</d:body></d:document>"#)
}
fn plain(body: &str) -> Vec<u8> {
    package(story(body).as_bytes(), "", &[])
}
fn para(text: &str) -> String {
    format!("<d:p><d:r><d:t>{text}</d:t></d:r></d:p>")
}
fn engine() -> Engine {
    let mut engine = Engine::new();
    let font: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    for family in ["EB Garamond", "Open Sans"] {
        engine.register_font(family, font).unwrap();
    }
    engine
}
fn single() -> ImportOptions {
    ImportOptions { chapters: ChapterMode::Single, ..Default::default() }
}

#[test]
fn legacy_template_preserves_structure_and_typography_without_private_source() {
    let doc = WordDocument::open(OLD).unwrap();
    assert_eq!(doc.block_count(), 25);
    assert_eq!(doc.template().unwrap()["version"], 1);
    assert!(doc.export_id().is_none());
    let converted = doc.import(&ImportOptions::default()).unwrap();
    assert_eq!(&*converted.chapters[0].title, "The lantern");
    let md = converted.chapters[0].source.text();
    assert!(md.starts_with("# The lantern {style=\"portada\"}\n"));
    assert!(md.contains(":::paragraphs{style=\"verso\"}\nNunca fuera caballero\n\nde damas tan bien servido\n:::"));
    assert!(md.contains("Inside the box, with :chip[Esc]{style=\"key\"}."));
    assert!(md.contains(
        "- First item\n- Second item\n  - Nested item\n- Third item\n1. One\n2. Two\n   1. Two point one\n3. Three"
    ));
    assert!(md.ends_with("[^1]: The staircase has 112 steps.\n"));
}
#[test]
fn accepts_bom_and_arbitrary_namespace_prefixes_and_ignores_deleted_or_hidden_text() {
    let xml = story(
        r#"<d:p><d:r><d:t>One</d:t><d:br/><d:t>- two</d:t></d:r>
      <d:del><d:r><d:t>old</d:t></d:r></d:del><d:ins><d:r><d:t> 🦉</d:t></d:r></d:ins>
      <d:r><d:rPr><d:vanish/></d:rPr><d:t>secret</d:t></d:r></d:p>"#,
    );
    for be in [true, false] {
        let bytes = std::iter::once(0xfeff)
            .chain(xml.encode_utf16())
            .flat_map(|u| if be { u.to_be_bytes() } else { u.to_le_bytes() })
            .collect::<Vec<_>>();
        let doc = WordDocument::open(package(&bytes, "", &[])).unwrap();
        let data = doc.import(&single()).unwrap();
        assert_eq!(data.chapters[0].source.text(), "One\\\n\u{2060}- two 🦉\n");
    }
}
#[test]
fn honors_style_chains_named_styles_and_explicit_overrides() {
    let styles = format!(
        r#"<d:styles {NS}>
      <d:style d:styleId="s"><d:name d:val="Heading 1"/></d:style>
      <d:style d:styleId="h"><d:name d:val="Portada"/><d:basedOn d:val="s"/></d:style>
      <d:style d:styleId="cmd"><d:name d:val="Tecla"/></d:style>
      <d:style d:styleId="term"><d:name d:val="Postext Style: Concept"/></d:style>
      <d:style d:styleId="bx"><d:name d:val="Callout: Nota"/></d:style>
      </d:styles>"#
    );
    let body = story(
        r#"<d:p><d:pPr><d:pStyle d:val="h"/></d:pPr><d:r><d:t>Inicio</d:t></d:r></d:p>
     <d:p><d:pPr><d:pStyle d:val="bx"/></d:pPr><d:r><d:t>Press </d:t></d:r>
     <d:r><d:rPr><d:rStyle d:val="cmd"/></d:rPr><d:t>Esc</d:t></d:r><d:r><d:t> for </d:t></d:r>
     <d:r><d:rPr><d:rStyle d:val="term"/></d:rPr><d:t>help</d:t></d:r></d:p>"#,
    );
    let rel = format!(r#"<Relationship Id="s" Type="{REL}/styles" Target="styles.xml"/>"#);
    let doc = WordDocument::open(package(body.as_bytes(), &rel, &[("book/styles.xml", styles.as_bytes())])).unwrap();
    let mut opts = ImportOptions {
        config: json!({"headingStyles":[{"id":"cover","name":"Portada"}],"chipStyles":[{"id":"key","name":"Tecla"}],
        "characterStyles":[{"id":"concept"}],"calloutStyles":[{"id":"note","name":"Nota"}]}),
        ..Default::default()
    };
    let c = doc.import(&opts).unwrap();
    assert_eq!(&*c.chapters[0].title, "Inicio");
    assert_eq!(
        c.chapters[0].source.text(),
        "# Inicio {style=\"cover\"}\n\n:::callout{type=\"note\"}\nPress :chip[Esc]{style=\"key\"} for :span[help]{style=\"concept\"}\n:::\n"
    );
    opts.template =
        Some(json!({"version":1,"paragraphs":{"portada":{"kind":"drop"}},"characters":{"Tecla":{"kind":"bold"}}}));
    let second = doc.import(&opts).unwrap();
    assert!(!second.chapters[0].source.text().contains("Inicio"));
    assert!(second.chapters[0].source.text().contains("Press **Esc**"));
}
#[test]
fn picture_references_are_relative_internal_and_shared_until_export() {
    let rel = format!(
        r#"<Relationship Id="img" Type="{REL}/image" Target="../media/lamp.svg"/>
    <Relationship Id="skip" Type="{REL}/image" Target="https://invalid.invalid/no.png" TargetMode="External"/>"#
    );
    let image = |id: &str| {
        format!(
            r#"<d:p><d:r><d:drawing><wp:inline><wp:extent cx="952500" cy="476250"/>
    <wp:docPr name="image 1" descr="Lámpara antigua"/><a:blip r:embed="{id}"/></wp:inline></d:drawing></d:r></d:p>"#
        )
    };
    let body = story(&(image("img") + &image("img") + &image("skip")));
    let art =
        br#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="50"><rect width="100" height="50"/></svg>"#;
    let doc = WordDocument::open(package(body.as_bytes(), &rel, &[("media/lamp.svg", art)])).unwrap();
    assert_eq!(doc.diagnostics()[0].code, "docxExternalImage");
    let imported = doc.import(&ImportOptions { existing_ids: vec!["lampara-antigua".into()], ..single() }).unwrap();
    let p = &imported.pictures;
    assert_eq!(p.len(), 2);
    assert!(Arc::ptr_eq(&p[0].bytes, &p[1].bytes));
    assert_eq!(p[1].id, "lampara-antigua-3");
    assert_eq!(p[0].dimensions(), Some((100, 50)));
    let book = imported.into_document("es", json!({})).unwrap();
    let item = book.resource("lampara-antigua-2").unwrap();
    assert_eq!(item.metadata()["alt"], "Lámpara antigua");
    assert_eq!(&*book.file(item.file().unwrap()).unwrap(), art);
    let svg = engine().compose(&book).unwrap().export(Format::Svg).unwrap();
    assert!(String::from_utf8(svg.bytes).unwrap().contains("data:image/svg+xml;base64,"));
}
#[test]
fn rectangular_table_keeps_headers_fills_horizontal_and_vertical_spans() {
    let body = r#"<d:tbl><d:tblGrid><d:gridCol d:w="180"/><d:gridCol d:w="360"/><d:gridCol d:w="270"/></d:tblGrid>
      <d:tr><d:trPr><d:tblHeader/></d:trPr><d:tc><d:tcPr><d:gridSpan d:val="2"/><d:vMerge d:val="restart"/><d:shd d:fill="ABCDEF"/></d:tcPr>
      <d:p><d:r><d:rPr><d:b/></d:rPr><d:t>Name</d:t></d:r></d:p></d:tc><d:tc><d:p/></d:tc></d:tr>
      <d:tr><d:tc><d:tcPr><d:gridSpan d:val="2"/><d:vMerge/></d:tcPr></d:tc>
      <d:tc><d:p><d:r><d:t>1</d:t><d:br/><d:t>2</d:t></d:r></d:p></d:tc></d:tr></d:tbl>"#;
    let doc = WordDocument::open(plain(body)).unwrap();
    let result = doc.import(&single()).unwrap();
    let m = &result.tables[0].model;
    assert_eq!(
        m["rows"][0][0],
        json!({"content":"**Name**","colSpan":2,"rowSpan":2,"background":{"hex":"#abcdef","model":"hex"},"isHeader":true})
    );
    assert_eq!(m["rows"][1][1]["hiddenBy"], json!({"row":0,"col":0}));
    assert_eq!(m["rows"][1][2]["content"], "1\n2");
    assert_eq!(m["columnWidths"], json!([1, 2, 1.5]));
    assert_eq!(m["headerRowCount"], 1);
    let book = result.into_document("en", json!({})).unwrap();
    assert_eq!(book.resource("table-1").unwrap().metadata()["table"]["model"]["rows"][0][0]["rowSpan"], 2);
    assert!(engine().compose(&book).unwrap().page_count() > 0);
}
#[test]
fn cancels_and_bounds_archive_xml_map_and_expanded_grid_independently() {
    let bytes =
        Document::markdown("A new manuscript.").manuscript().unwrap().export(Format::DocxSemantic).unwrap().bytes;
    let cancel = CancellationToken::new();
    let doc = WordDocument::open(bytes.clone()).unwrap();
    assert!(doc.export_id().is_some());
    let visible = WordDocument::open_with(
        &bytes[..],
        &ReadOptions { map_bytes: 1, review_map: false, ..Default::default() },
        &cancel,
    )
    .unwrap();
    assert!(visible.export_id().is_none());
    assert_eq!(visible.import(&single()).unwrap().chapters[0].source.text(), "A new manuscript.\n");
    cancel.cancel();
    assert!(matches!(WordDocument::open_with(&bytes[..], &ReadOptions::default(), &cancel), Err(Error::Cancelled)));
    assert!(matches!(doc.import_with(&single(), &cancel), Err(Error::Cancelled)));
    for opts in [
        ReadOptions { map_bytes: 8, ..Default::default() },
        ReadOptions { xml_nodes: 4, ..Default::default() },
        ReadOptions { limits: postext_engine::Limits { archive_bytes: 2, ..Default::default() }, ..Default::default() },
    ] {
        assert!(WordDocument::open_with(&bytes[..], &opts, &CancellationToken::new()).is_err());
    }
    let huge = WordDocument::open(plain(
        r#"<d:tbl><d:tr><d:tc><d:tcPr><d:gridSpan d:val="4000000000"/></d:tcPr></d:tc></d:tr></d:tbl>"#,
    ))
    .unwrap();
    assert!(matches!(huge.import(&single()), Err(Error::Limit(_))));
}
#[test]
fn ambiguous_relationships_traversal_and_entities_fail_closed() {
    let xml = story(&para("A"));
    let link = format!(r#"<Relationship Id="one" Type="{REL}/image" Target="img.png"/>"#);
    for links in [link.repeat(2), link.replace("img.png", "../../file"), link.replace("img.png", "file:///tmp/nope")] {
        assert!(WordDocument::open(package(xml.as_bytes(), &links, &[])).is_err());
    }
    let injected = format!(r#"<!DOCTYPE d:document [<!ENTITY x "test">]>{xml}"#);
    assert!(WordDocument::open(package(injected.as_bytes(), "", &[])).is_err());
    assert!(WordDocument::open(package(xml.as_bytes(), "", &[("book/main.xml", xml.as_bytes())])).is_err());
    assert!(
        WordDocument::open(plain(&format!("{}{}{}", "<d:ins>".repeat(100), para("deep"), "</d:ins>".repeat(100))))
            .is_err()
    );
}

#[test]
fn bounded_story_matches_a_single_tree_through_entities_and_utf8_boundaries() {
    // Includes XML-looking characters in comments, text and CDATA.
    let mut body = String::new();
    for i in 0..1200 {
        body.push_str(&format!(r#"<d:p><!-- </d:p> --><d:r><d:t>{i} 🐈 العربية &amp; &#x41; </d:t><d:t><![CDATA[</d:p>]]></d:t></d:r></d:p>"#));
    }
    let xml = format!("\u{feff}<?xml version=\"1.0\"?><?test a?>{}", story(&body));
    let bytes = package(xml.as_bytes(), "", &[]);
    let control = WordDocument::open(&bytes[..]).unwrap();
    let expected = control.import(&single()).unwrap();
    assert_eq!(control.block_count(), 1200);
    for window in [1731, 4096, 65537] {
        let options = ReadOptions { xml_batch_bytes: window, ..Default::default() };
        let doc = WordDocument::open_with(&bytes[..], &options, &CancellationToken::new()).unwrap();
        assert_eq!(doc.block_count(), control.block_count());
        let candidate = doc.import(&single()).unwrap();
        assert_eq!(candidate.chapters[0].source.text(), expected.chapters[0].source.text());
    }
}

#[test]
fn batch_limits_apply_to_whole_parts_and_to_indivisible_children() {
    let repeated = para("Written in several parts.").repeat(500);
    let bytes = plain(&repeated);
    let options = ReadOptions { xml_batch_bytes: 2048, ..Default::default() };
    let open = |bytes: Vec<u8>| WordDocument::open_with(bytes, &options, &CancellationToken::new());
    assert_eq!(open(bytes.clone()).unwrap().block_count(), 500);
    let narrow = ReadOptions { xml_nodes: 100, ..options };
    assert!(WordDocument::open_with(bytes, &narrow, &CancellationToken::new()).is_err());
    let giant = plain(&para(&"a".repeat(9000)));
    assert!(matches!(open(giant), Err(Error::Limit("Word XML batch"))));
    let text = story(&repeated);
    for malformed in [
        text.replace("</d:body>", "<d:p></d:body>"),
        text.replace("</d:body>", "<d:o bad=\"0\" bad=\"1\"/></d:body>"),
        text.replace("</d:body>", "<unbound:o/></d:body>"),
        text.replace("</d:document>", ""),
        format!("<!DOCTYPE d:document>{text}"),
        format!("{text}<d:p/>"),
    ] {
        assert!(open(package(malformed.as_bytes(), "", &[])).is_err());
    }
}
