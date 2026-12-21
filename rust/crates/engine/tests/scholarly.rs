#![cfg(feature = "publication")]
#[path = "common/scholarly.rs"]
mod fixtures;
use fixtures::fixture;
use postext_engine::{CancellationToken, Companion, Error, ExportOptions, Format, Stage, publication::scholarly::*};
use serde_json::json;
use std::collections::BTreeMap;

const ARTICLE: &str = include_str!("../../../../packages/postext/src/jats/__fixtures__/article.publishing.xml");
const BOOK: &str = include_str!("../../../../packages/postext/src/jats/__fixtures__/book.bits.xml");
const LIMIT: usize = 4 * 1024 * 1024;

#[test]
fn original_goldens_and_sidecars_are_byte_identical() {
    for (name, format, expected) in [("article", Format::Jats, ARTICLE), ("book", Format::Bits, BOOK)] {
        let d = fixture(name);
        let source = d.manuscript().unwrap();
        let record = source.scholarly(format, &ExportOptions::default()).unwrap();
        assert_eq!(record.xml, expected);
        assert!(record.findings.is_empty(), "{:?}", record.findings);
        assert_eq!(record.asset_ids, ["fig-sensors"]);
        assert_eq!(record.references.len(), 2);
        let export = source.export(format).unwrap();
        assert_eq!(export.bytes, expected.as_bytes());
        assert_eq!(export.files[0].name, "fig-sensors.svg");
        assert_eq!(
            export.files[0].bytes,
            &include_bytes!("../../../../packages/postext/src/jats/__fixtures__/resources/sensors.svg")[..]
        );
    }
}
#[test]
fn article_numbering_respects_explicit_scope_and_custom_labels() {
    let doc = fixture("article");
    for (scope, template, expected) in [
        ("auto", "{h1}.{n}", "Figure 1"),
        ("chapter", "{h1}.{n}", "Figure 1.1"),
        ("document", "{h1}-{n}", "Figure 1"),
        ("document", "F-{h1}.{n}", "Figure F-1.1"),
    ] {
        let mut cfg = doc.config().clone();
        cfg["numbering"] = json!({"scope":scope});
        let ty = cfg["resourceTypes"].as_array_mut().unwrap().iter_mut().find(|t| t["id"] == "figure").unwrap();
        ty["numberingTemplate"] = json!(template);
        let record = doc
            .with_config(cfg)
            .unwrap()
            .manuscript()
            .unwrap()
            .scholarly(Format::Jats, &ExportOptions::default())
            .unwrap();
        assert!(record.xml.contains(&format!("<label>{expected}</label>")), "{scope} {template}");
    }
}
fn unpack(record: &Record, kind: Package) -> BTreeMap<String, Vec<u8>> {
    let bytes = record.package(kind, "article", Some(b"pdf"), LIMIT, &CancellationToken::new()).unwrap();
    postext_compress::unzip(&bytes, LIMIT)
        .unwrap()
        .into_iter()
        .map(|f| (String::from_utf8(f.name).unwrap(), f.data))
        .collect()
}
#[test]
fn delivery_preserves_relative_paths_or_rewrites_flat_links() {
    let mut options = ExportOptions::default();
    options.scholarly.asset_dir = "media/pictures/".into();
    let mut record = fixture("article").manuscript().unwrap().scholarly(Format::Jats, &options).unwrap();
    for kind in [Package::Zip, Package::Meca, Package::Pmc] {
        let members = unpack(&record, kind);
        let prefix = if kind == Package::Meca { "content/" } else { "" };
        let path = if kind == Package::Pmc { "fig-sensors.svg" } else { "media/pictures/fig-sensors.svg" };
        assert_eq!(members[&format!("{prefix}article.pdf")], b"pdf");
        assert_eq!(members[&format!("{prefix}{path}")], record.assets[0].bytes);
        let xml = std::str::from_utf8(&members[&format!("{prefix}article.xml")]).unwrap();
        assert!(xml.contains(&format!("xlink:href=\"{path}\"")));
        if kind == Package::Meca {
            let manifest = std::str::from_utf8(&members["manifest.xml"]).unwrap();
            assert!(manifest.contains("content/media/pictures/fig-sensors.svg"));
            assert!(manifest.contains("content/article.pdf"));
        }
    }
    let package = |r: &Record, kind, name| r.package(kind, name, None, LIMIT, &CancellationToken::new());
    record.assets.push(Companion { name: "other/fig-sensors.svg".into(), mime: "image/svg+xml", bytes: vec![1] });
    assert!(matches!(package(&record, Package::Pmc, "article"), Err(Error::InvalidPath(_))));
    assert!(package(&record, Package::Zip, "article").is_ok());
    for name in ["../bad", "/tmp/path", "..", "f\\g", "a:b", "\n"] {
        assert!(matches!(package(&record, Package::Zip, name), Err(Error::InvalidPath(_))));
        record.assets[1].name = name.into();
        assert!(matches!(package(&record, Package::Meca, "paper"), Err(Error::InvalidPath(_))));
    }
}
#[test]
fn validation_is_offline_bounded_and_reports_locations() {
    for text in [
        "<!DOCTYPE article [<!ENTITY x SYSTEM 'file:///x'>]><article>&x;</article>",
        "<article>",
        "<not-an-article/>",
        "<!DOCTYPE book [<!ENTITY a 'test'>]><book/>",
    ] {
        assert!(check(text, Profile::General).is_err());
    }
    let deep = format!("<article>{}{}</article>", "<p>".repeat(300), "</p>".repeat(300));
    assert!(matches!(check(&deep, Profile::General), Err(Error::Limit(_))));
    let xml = "<article><front><article-meta><aff/></article-meta></front><body><p id='p'/><p id='p'><xref rid='missing'/><graphic/></p></body></article>";
    let issues = check(xml, Profile::General).unwrap();
    assert_eq!(issues.iter().filter(|w| w.code == "xmlInvalid").count(), 2);
    assert!(issues.iter().any(|w| w.code == "missingAltText" && w.path.as_deref().unwrap().contains("p[2]")));
    for (profile, code) in [(Profile::Pmc, "pmcRule"), (Profile::Scielo, "scieloRule")] {
        assert!(check(xml, profile).unwrap().iter().any(|w| w.code == code));
    }
}
#[test]
fn operations_do_not_deliver_partial_bytes() {
    let doc = fixture("article");
    let source = doc.manuscript().unwrap();
    let mut options = ExportOptions::default();
    let record = source.scholarly(Format::Jats, &options).unwrap();
    let token = CancellationToken::new();
    assert!(record.package(Package::Pmc, "a", None, 64, &token).is_err());
    let cancelled = source.scholarly_with(Format::Jats, &options, &token, |p| {
        if p.stage == Stage::Export && p.completed == 1 {
            token.cancel();
        }
    });
    assert!(matches!(cancelled, Err(Error::Cancelled)));
    assert!(matches!(record.package(Package::Pmc, "a", None, LIMIT, &token), Err(Error::Cancelled)));
    options.scholarly.asset_dir = "../fig".into();
    assert!(matches!(source.scholarly(Format::Jats, &options), Err(Error::InvalidPath(_))));
    options.scholarly.asset_dir.clear();
    options.max_bytes = 128;
    assert!(matches!(source.scholarly(Format::Jats, &options), Err(Error::Limit(_))));
}
#[test]
fn local_crossref_issue_has_earliest_date_and_validates_membership() {
    let d = fixture("article");
    let source = d.manuscript().unwrap();
    let a = source.scholarly(Format::Jats, &ExportOptions::default()).unwrap();
    let mut b = source.scholarly(Format::Jats, &ExportOptions::default()).unwrap();
    let token = CancellationToken::new();
    let batch = Deposit {
        name: "A & B",
        email: "a@b.example",
        registrant: "Press",
        timestamp: "20261201090000",
        batch_id: None,
    };
    let issue =
        |b: &Record| crossref_deposit(&[(&a, "https://a.example"), (b, "https://b.example")], &batch, LIMIT, &token);
    b.metadata["doi"] = json!("10.5555/new");
    b.metadata["dates"]["published"] = json!("2025-08-03");
    let body = issue(&b).unwrap();
    assert!(body.contains("<depositor_name>A &amp; B</depositor_name>"));
    assert!(body.contains(
        "<journal_issue><publication_date media_type=\"online\"><month>08</month><day>03</day><year>2025</year>"
    ));
    assert_eq!(body.matches("<journal_article ").count(), 2);
    assert_eq!(body.matches("<citation key=").count(), 4);
    assert!(body.contains("<jats:abstract>"));
    assert!(body.contains("<fr:program "));
    assert_eq!(body, issue(&b).unwrap());
    assert!(crossref_deposit(&[], &batch, LIMIT, &token).is_err());
    assert!(crossref_deposit(&[(&a, "x")], &batch, 100, &token).is_err());
    b.metadata["issue"] = json!("other");
    assert!(issue(&b).is_err());
    b.metadata["issue"] = a.metadata["issue"].clone();
    b.metadata["journal"]["title"] = json!("Another");
    assert!(issue(&b).is_err());
    b.metadata["doi"] = json!(null);
    assert!(issue(&b).is_err());
}
#[test]
fn figure_conversion_never_silently_substitutes_another_format() {
    let doc = fixture("article");
    let book = doc.manuscript().unwrap();
    let mut options = ExportOptions::default();
    for (format, mime, signature) in
        [(FigureFormat::Png, "image/png", &b"\x89PNG"[..]), (FigureFormat::Tiff, "image/tiff", &b"II\x2a\0"[..])]
    {
        options.scholarly.figure_format = format;
        let record = book.scholarly(Format::Jats, &options).unwrap();
        if cfg!(feature = "raster") {
            assert_eq!(record.assets[0].mime, mime);
            let bytes = &record.assets[0].bytes;
            assert!(bytes.starts_with(signature));
            if format == FigureFormat::Png {
                assert_eq!(&bytes[16..24], &[0, 0, 2, 113, 0, 0, 1, 57]);
            } else {
                assert_eq!(bytes.len(), 180 + 625 * 313 * 3);
            }
            assert!(record.xml.contains(&record.assets[0].name));
        } else {
            assert_eq!(record.assets[0].mime, "image/svg+xml");
            assert!(record.findings.iter().any(|w| w.code == "figureFormatKept"));
        }
    }
    #[cfg(feature = "raster")]
    {
        options.max_pixels = 100;
        assert!(matches!(book.scholarly(Format::Jats, &options), Err(Error::Limit(_))));
    }
}
#[cfg(feature = "raster")]
#[test]
fn tiff_directory_and_alpha_are_physical_rgb() {
    use postext_engine::publication::Bitmap;
    let mut img = Bitmap { x: 0, y: 0, width: 2, height: 1, rgba: vec![1, 2, 3, 255, 255, 0, 0, 0] };
    let data = img.encode_tiff(300).unwrap();
    let word = |i: usize| u32::from_le_bytes(data[i..i + 4].try_into().unwrap());
    assert_eq!(word(4), 8);
    assert_eq!(&data[8..10], &[12, 0]);
    let fields: BTreeMap<_, _> = (0..12).map(|i| (word(10 + 12 * i) & 0xffff, word(18 + 12 * i))).collect();
    assert_eq!((fields[&256], fields[&257], fields[&279]), (2, 1, 6));
    assert_eq!(word(fields[&282] as usize), 300);
    assert_eq!(&data[fields[&273] as usize..], &[1, 2, 3, 255, 255, 255]);
    assert!(img.encode_tiff(0).is_err());
    img.rgba.pop();
    assert!(img.encode_tiff(300).is_err());
}

#[test]
fn configured_publication_reuses_the_same_addressed_markers() {
    let doc = fixture("article");
    let source = doc.manuscript().unwrap();
    let stopped = CancellationToken::new();
    stopped.cancel();
    assert!(matches!(source.citations_with(&stopped), Err(Error::Cancelled)));
    let c = source.citations().unwrap();
    assert_eq!(c.context().occurrences().len(), 3);
    let at = &c.context().occurrences()[0];
    assert_eq!(c.marker(at.block, at.span).unwrap().plain(), "(Obanor et\u{a0}al., 2008; Viruega & Moral, 2011)");
    let a = c.context().occurrences().iter().find(|p| p.caption.is_some()).unwrap();
    let (id, part) = a.caption.as_ref().unwrap();
    assert_eq!(*part, "caption");
    assert_eq!(c.caption(id, part, a.span).unwrap().plain(), "(Obanor et\u{a0}al., 2008)");
    let mut opt = ExportOptions::default();
    opt.scholarly.reference_style = ReferenceStyle::Configured;
    let record = source.scholarly(Format::Jats, &opt).unwrap();
    assert!(record.xml.contains("<italic>Plant Pathology</italic>, <italic>57</italic>(5), 860–868."));
    assert!(record.xml.contains(r#"rid="viruega2011">(Viruega &amp; Moral, 2011)</xref>"#));
    assert!(record.xml.contains(r#"xlink:href="https://doi.org/10.1111/j.1365-3059.2008.01834.x""#));
    assert_eq!(record.references.len(), 2);
    assert!(std::ptr::eq(c, source.citations().unwrap()));
    assert!(matches!(source.citations_with(&stopped), Err(Error::Cancelled)));
    assert_eq!(source.scholarly(Format::Jats, &ExportOptions::default()).unwrap().xml, ARTICLE);
}
#[test]
fn citation_settings_do_not_mutate_structured_metadata() {
    let doc = fixture("article");
    let mut opt = ExportOptions::default();
    opt.scholarly.reference_style = ReferenceStyle::Configured;
    for policy in ["hide", "text", "link"] {
        let d = doc
            .with_config(json!({"citations":{"style":"apa","bibliography":{"title":"Further reading","doi":policy}}}))
            .unwrap();
        let m = d.manuscript().unwrap();
        let e = m.citations().unwrap();
        assert_eq!(e.title(), "Further reading");
        let body = &e.entry("obanor2008").unwrap().body;
        assert_eq!(body.plain().contains("doi.org"), policy != "hide");
        assert_eq!(body.runs().iter().any(|r| r.href.is_some()), policy == "link");
        let record = m.scholarly(Format::Jats, &opt).unwrap();
        assert!(record.xml.contains("<title>References</title>"));
        assert!(record.xml.contains(r#"<pub-id pub-id-type="doi">10.1111/j.1365-3059.2008.01834.x</pub-id>"#));
    }
}
#[test]
fn scholarly_caption_without_a_counter_or_prefix_uses_no_generated_label() {
    let doc = fixture("article");
    for patch in [json!({"numberingTemplate":""}), json!({"captionPrefix":""})] {
        let mut cfg = doc.config().clone();
        let ty = cfg["resourceTypes"].as_array_mut().unwrap().iter_mut().find(|t| t["id"] == "figure").unwrap();
        ty.as_object_mut().unwrap().extend(patch.as_object().unwrap().clone());
        let d = doc.with_config(cfg).unwrap();
        let export = d.manuscript().unwrap().scholarly(Format::Jats, &ExportOptions::default()).unwrap();
        let start = export.xml.find("<article ").unwrap();
        let xml = roxmltree::Document::parse(&export.xml[start..]).unwrap();
        let fig = xml.descendants().find(|n| n.has_tag_name("fig")).unwrap();
        assert!(fig.children().any(|n| n.has_tag_name("caption")));
        assert!(!fig.children().any(|n| n.has_tag_name("label")));
    }
}
