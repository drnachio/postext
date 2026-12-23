//! Shared inputs for a page-wide and a column-sized designed heading.
use postext_engine::{Chapter, Document, Engine, ExportOptions, FontDescriptor, Metadata, OpenOptions, Result};
use serde_json::{Value, json};
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PNG: &[u8] = include_bytes!("../../../../../packages/postext-idml/corpus/pictures/lamp.png");
pub fn fixture() -> Value {
    serde_json::from_str(include_str!("../../../../migration/openers/publication.json")).unwrap()
}
pub fn book(span: &str, v: &Value) -> Result<(Engine, Document)> {
    let mut e = Engine::new();
    let face: Arc<[u8]> = Arc::from(FACE);
    // The title benchmark uses regular metrics for every weight.
    // The print check can also use and embed the actual OFL bold face.
    let bold: Option<Arc<[u8]>> = (v["trueBold"] == true)
        .then(|| Arc::from(include_bytes!("../../../../../packages/postext-cli/fonts/EBGaramond-700.ttf").as_slice()));
    for family in ["EB Garamond", "Open Sans", "serif", "monospace"] {
        for weight in [400, 600, 700] {
            for italic in [false, true] {
                let mut descriptor = FontDescriptor::new(family).style(weight, italic);
                // Only grant redistribution to the actual OFL face, never a metric alias.
                let variant = bold.as_ref().filter(|_| family == "EB Garamond" && weight == 700 && !italic);
                descriptor.redistributable = (family == "EB Garamond" && weight == 400 && !italic) || variant.is_some();
                e.register_font(descriptor, variant.unwrap_or(&face).clone())?;
            }
        }
    }
    if let Some(family) = v["config"]["bodyText"]["fontFamily"].as_str() {
        let data: Option<&[u8]> = match family {
            "IBM Plex Sans Arabic" => Some(include_bytes!(
                "../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf"
            )),
            "IBM Plex Sans Hebrew" => Some(include_bytes!(
                "../../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansHebrew-Regular.ttf"
            )),
            _ => None,
        };
        if let Some(face) = data {
            let mut descriptor = FontDescriptor::new(family);
            descriptor.redistributable = true;
            e.register_font(descriptor, face)?;
        }
    }
    let mut manifest = json!({"name":v["title"],"version":1,"id":"survey","locale":v["language"],
        "configVersion":postext_engine::CONFIG_VERSION, "markdown":"body.md","config":v["config"],"resources":v["resources"]});
    manifest["config"]["headings"]["levels"][0]["span"] = v["firstSpan"].as_str().unwrap_or(span).into();
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("body.md", "", v["markdown"].as_str().unwrap())],
        [("lamp.png".into(), Arc::from(PNG))].into_iter().collect(),
    )?;
    Ok((e, doc))
}

pub fn options(v: &Value, file: &str) -> ExportOptions {
    let field = |k: &str| v[k].as_str().unwrap().to_string();
    #[cfg_attr(not(feature = "pdf"), allow(unused_mut))]
    let mut o = ExportOptions {
        page: 0,
        dpi: 72.,
        embed_fonts: file.ends_with(".pdf") || file == "embedded.docx",
        metadata: Metadata {
            title: field("title"),
            identifier: field("identifier"),
            language: v["outputLocale"].as_str().map_or_else(|| field("language"), String::from),
            creators: vec![field("author")],
            modified: field("date"),
            ..Default::default()
        },
        ..Default::default()
    };
    #[cfg(feature = "pdf")]
    if let Some(standards) = match file {
        "ua1.pdf" => Some(["pdfa-2u", "pdfua-1"]),
        "ua2.pdf" => Some(["pdfa-4", "pdfua-2"]),
        _ => None,
    } {
        o.pdf.conformance = Some(standards.map(String::from).to_vec());
    }
    o
}
