//! Shared inputs for a page-wide and a column-sized designed heading.
use postext_engine::{Chapter, Document, Engine, ExportOptions, FontDescriptor, Metadata, OpenOptions, Result};
use serde_json::{Value, json};
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PNG: &[u8] = include_bytes!("../../../../../packages/postext-idml/corpus/pictures/lamp.png");
pub fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../../migration/openers/publication.json")).unwrap()
}
/// Independent inputs for Word returns. No positions or exchange
/// data from either original writer enter the composer.
pub fn samples(words: bool) -> Vec<(String, Value)> {
    let base = fixture();
    if !words {
        return vec![("page".into(), base.clone()), ("column".into(), base)];
    }
    let cases: std::collections::BTreeMap<String, Value> =
        serde_json::from_str(include_str!("../../../../migration/openers/figure-words.json")).unwrap();
    cases
        .into_iter()
        .map(|(name, row)| {
            let mut v = base.clone();
            v["markdown"] = row["markdown"].clone();
            let art = &mut v["resources"][0];
            art["caption"] = "Catalog entry.".into();
            art["note"] = "Catalog note.".into();
            art["bitmap"]["height"] = 64.into();
            art["placement"] = json!({"position":row["position"]});
            (name, v)
        })
        .collect()
}

pub fn book(span: &str, v: &Value) -> Result<(Engine, Document)> {
    let mut e = Engine::new();
    let face: Arc<[u8]> = Arc::from(FACE);
    for family in ["EB Garamond", "Open Sans", "serif", "monospace"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                let mut descriptor = FontDescriptor::new(family).style(weight, italic);
                // Only grant redistribution to the actual OFL face, never a metric alias.
                descriptor.redistributable = family == "EB Garamond" && weight == 400 && !italic;
                e.register_font(descriptor, face.clone())?;
            }
        }
    }
    let mut manifest = json!({"name":v["title"],"version":1,"id":"survey","locale":v["language"],
        "configVersion":postext_engine::CONFIG_VERSION, "markdown":"body.md","config":v["config"],"resources":v["resources"]});
    manifest["config"]["headings"]["levels"][0]["span"] = span.into();
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("body.md", "", v["markdown"].as_str().unwrap())],
        [("lamp.png".into(), Arc::from(PNG))].into_iter().collect(),
    )?;
    Ok((e, doc))
}

pub fn options(v: &Value, file: &str) -> ExportOptions {
    let field = |k: &str| v[k].as_str().unwrap().to_string();
    let mut o = ExportOptions {
        page: 0,
        dpi: 72.,
        embed_fonts: file.ends_with(".pdf") || file == "embedded.docx",
        metadata: Metadata {
            title: field("title"),
            identifier: field("identifier"),
            language: field("language"),
            creators: vec![field("author")],
            modified: field("date"),
            ..Default::default()
        },
        ..Default::default()
    };
    if let Some(standards) = match file {
        "ua1.pdf" => Some(["pdfa-2u", "pdfua-1"]),
        "ua2.pdf" => Some(["pdfa-4", "pdfua-2"]),
        _ => None,
    } {
        o.pdf.conformance = Some(standards.map(String::from).to_vec());
    }
    o
}
