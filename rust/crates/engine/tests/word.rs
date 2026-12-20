#![cfg(feature = "publication")]
use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_engine::{CancellationToken, Chapter, Document, Error, ExportOptions, Format, Stage};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};

fn xml(bytes: &[u8]) -> BTreeMap<String, String> {
    let mut files = BTreeMap::new();
    for f in postext_compress::unzip(bytes, 16 << 20).unwrap() {
        let name = String::from_utf8(f.name).unwrap();
        if !name.ends_with(".xml") && !name.ends_with(".rels") {
            continue;
        }
        let data = String::from_utf8(f.data).unwrap();
        roxmltree::Document::parse(&data).unwrap();
        assert!(files.insert(name, data).is_none());
    }
    files
}
fn decode(parts: &BTreeMap<String, String>) -> Value {
    let doc = roxmltree::Document::parse(&parts["customXml/item1.xml"]).unwrap();
    let data = STANDARD.decode(doc.root_element().text().unwrap()).unwrap();
    let value: Value = serde_json::from_slice(&postext_compress::inflate_raw(&data, 16 << 20).unwrap()).unwrap();
    assert_eq!(doc.root_element().attribute("exportId"), value["exportId"].as_str());
    assert_eq!(doc.root_element().attribute("variant"), value["variant"].as_str());
    value
}
fn write(doc: &Document, format: Format, options: &ExportOptions) -> Vec<u8> {
    let m = doc.manuscript().unwrap();
    assert!(format.supports_manuscript());
    let p = m.export_with(format, options, &CancellationToken::new(), |_| {}).unwrap();
    assert_eq!(p.format, format);
    assert!(format.mime().ends_with(".wordprocessingml.document"));
    assert!(p.files.is_empty());
    p.bytes
}

#[test]
fn editable_designs_recover_each_unicode_unit_and_own_their_bookmarks() {
    let md = "# Dusk\n\nA **small** light in *the* garden. [Visit](https://example.net).";
    let second = "El 🦉 viajó a Cafe\u{301}. שלום\n\n- One\n- Two\n\n3. Three";
    let d = Document::book(
        "Reader <A>",
        "en-us",
        vec![Chapter::new("one.md", "Early", md), Chapter::new("two.md", "Late", second)],
        json!({}),
    )
    .unwrap();
    for (fmt, design) in [(Format::DocxSemantic, "plain"), (Format::Docx, "book")] {
        let mut opt = ExportOptions::default();
        opt.word.export_id = Some("ed-&-1".into());
        let bytes = write(&d, fmt, &opt);
        assert_eq!(bytes, write(&d, fmt, &opt));
        let parts = xml(&bytes);
        let map = decode(&parts);
        assert_eq!(map["version"], 1);
        assert_eq!(map["variant"], "semantic");
        assert_eq!(map["design"], design);
        assert_eq!(map["chapters"][0]["hash"], "abf3db143175f6be");
        assert_eq!(map["snapshot"]["chapters"][1]["markdown"], second);
        let f = &map["fragments"][1];
        assert_eq!(f["m"], json!([8, 2, 12, 5, 19, 10, 30, 3, 34, 9, 44, 5, 71, 1]));
        assert_eq!(f["formats"][2], json!({"start":29,"end":34,"flags":"","href":"https://example.net"}));
        let body = &parts["word/document.xml"];
        assert!(body.contains("chapter_two_md") && body.contains("w:numPr"));
        assert!(parts["word/numbering.xml"].contains(r#"<w:startOverride w:val="3""#));
        assert!(parts["word/_rels/document.xml.rels"].contains("https://example.net"));
        let mut seen = BTreeSet::new();
        for f in map["fragments"].as_array().unwrap() {
            let id = f["id"].as_str().unwrap();
            assert!(seen.insert(id));
            assert_eq!(body.matches(&format!(r#"w:name="_ptx_{id}""#)).count(), 1);
            let c = f["target"]["chapter"].as_u64().unwrap() as usize;
            let source = [md, second][c].encode_utf16().collect::<Vec<_>>();
            let units = f["text"].as_str().unwrap().encode_utf16().collect::<Vec<_>>();
            let mut cursor = 0;
            for step in f["m"].as_array().unwrap().as_chunks::<2>().0 {
                let at = step[0].as_u64().unwrap() as usize;
                let n = step[1].as_u64().unwrap() as usize;
                assert_eq!(&source[at..at + n], &units[cursor..cursor + n]);
                cursor += n;
            }
            assert_eq!(cursor, units.len());
        }
    }
}

#[test]
fn protected_atoms_survive_equations_and_notes_in_reading_order() {
    let doc = Document::markdown(
        "The value is $x^2 + 1$.\n\n$$\n\\frac{a}{b} + \\sqrt{2}\n$$\n\nThen[^n].\n\n[^n]: A *note* [here](https://example.org).",
    );
    let parts = xml(&write(&doc, Format::DocxSemantic, &ExportOptions::default()));
    let m = decode(&parts);
    let fs = m["fragments"].as_array().unwrap();
    assert_eq!(fs[0]["atoms"][0], json!({"at":13,"start":13,"end":22,"kind":"math","hash":"9503deadfc2e081b"}));
    assert_eq!(fs[1]["atoms"][0]["hash"], "7eba023196033a0f");
    assert_eq!(fs[2]["atoms"][0]["kind"], "footnote");
    assert_eq!(fs[3]["role"], "footnote");
    assert_eq!(fs[3]["id"], "2");
    assert!(parts["word/document.xml"].contains("<m:f>"));
    assert!(parts["word/footnotes.xml"].contains("_ptx_2"));
    assert!(parts["word/_rels/footnotes.xml.rels"].contains("example.org"));
    assert!(!parts["word/_rels/document.xml.rels"].contains("example.org"));
}
#[test]
fn private_source_can_be_excluded_and_untrusted_links_have_no_relationship() {
    let d =
        Document::markdown("---\nprivate: sensitive-record\n---\n\n**Visible** [plain](file:///Users/private.txt).");
    let mut o = ExportOptions::default();
    o.word.include_source = false;
    let parts = xml(&write(&d, Format::Docx, &o));
    assert!(parts["word/document.xml"].contains("Visible"));
    assert!(!parts.contains_key("docProps/custom.xml"));
    assert!(!parts.keys().any(|k| k.contains("customXml")));
    for v in parts.values() {
        for forbidden in ["sensitive-record", "_ptx_", "file:///Users", "customXml/", "postext.digest"] {
            assert!(!v.contains(forbidden), "{forbidden}");
        }
    }
}
#[test]
fn export_limits_and_cancellation_leave_the_manuscript_reusable() {
    let d = Document::book(
        "Many",
        "en",
        vec![Chapter::new("one.md", "One", "Words"), Chapter::new("two.md", "Two", "Again")],
        json!({}),
    )
    .unwrap();
    let m = d.manuscript().unwrap();
    let token = CancellationToken::new();
    let format = Format::Docx;
    let mut o = ExportOptions::default();
    let err = m
        .export_with(format, &o, &token, |p| {
            if p.stage == Stage::Export && p.completed == 1 {
                token.cancel();
            }
        })
        .unwrap_err();
    assert!(matches!(err, Error::Cancelled));
    let token = CancellationToken::new();
    o.max_bytes = 32;
    assert!(matches!(m.export_with(format, &o, &token, |_| {}), Err(Error::Limit(_))));
    o.max_bytes = 1 << 20;
    o.word.export_id = Some("a\nb".into());
    assert!(matches!(m.export_with(format, &o, &token, |_| {}), Err(Error::Configuration(_))));
    assert_eq!(m.export(format).unwrap().bytes, m.export(format).unwrap().bytes);
}
#[test]
fn every_fragment_address_has_exact_utf16_width() {
    let mut source = String::new();
    for i in 0..110 {
        source.push_str(&format!("{i}: **é** and 🦉, אבג, A\u{301}, [日](https://example.org/{i}) and $a_2$.\n\n"));
    }
    let parts = xml(&write(&Document::markdown(source), Format::DocxSemantic, &ExportOptions::default()));
    let map = decode(&parts);
    let fs = map["fragments"].as_array().unwrap();
    assert_eq!(fs.len(), 110);
    assert_eq!(fs[36]["id"], "10");
    for f in fs {
        let n = f["text"].as_str().unwrap().encode_utf16().count();
        let runs = f["m"].as_array().unwrap();
        assert!(runs.len().is_multiple_of(2));
        let mapped = runs.as_chunks::<2>().0.iter().map(|p| p[1].as_u64().unwrap() as usize).sum::<usize>();
        assert_eq!(n, mapped);
        assert_eq!(f["atoms"][0]["at"], n - 2);
    }
}
