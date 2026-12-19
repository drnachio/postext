#![cfg(all(feature = "pdf", feature = "raster"))]

use postext_engine::{CONFIG_VERSION, CancellationToken, Engine, Error, ExportOptions, Format, OpenOptions, Snapshot};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PLATE: &str = r##"<path fill="#1653b6" stroke="red" stroke-width="1" d="M0 0h90v90H0z"/>"##;
fn illustration(svg: &str, markdown: &str, config: Value) -> Snapshot {
    let manifest = json!({"name":"Pictures","id":"pics","version":2,"configVersion":CONFIG_VERSION,
        "resources":[{"id":"map","kind":"svg","file":"resources/map.svg","typeId":"figure",
            "width":200,"height":100}],"config":config,
        "chapters":[{"file":"p.md","title":"Test"}]});
    let source = format!(r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 100">{svg}</svg>"#);
    let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
        ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
        ("p.md".into(), Arc::from(markdown.as_bytes())),
        ("resources/map.svg".into(), Arc::from(source.into_bytes())),
    ]);
    let doc = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FONT).unwrap();
    engine.compose(&doc).unwrap()
}

#[test]
fn one_drawing_has_per_placement_semantics_and_no_pixel_allocation() {
    let view = illustration(PLATE, "![North](map.svg)\n\n:::pagebreak\n\n![Sur](map.svg)", json!({}));
    let options = ExportOptions { max_pixels: 1, ..Default::default() };
    let p = view.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
    assert_eq!(p.bytes, view.export(Format::Pdf).unwrap().bytes);
    assert!(!p.diagnostics.iter().any(|d| d.code == "pdfRasterizedSvg"));
    let text = String::from_utf8_lossy(&p.bytes);
    assert_eq!(text.matches("/Subtype /Form ").count(), 1);
    assert!(!text.contains("/Subtype /Image"));
    assert_eq!(text.matches("/S /Figure ").count(), 2);
    assert_eq!(text.matches("/Placement /Block").count(), 2);
    assert_eq!(text.matches("/O /Layout /BBox [").count(), 2);
    assert!(text.contains("/Alt <FEFF004E006F007200740068>"));
    assert!(text.contains("/Alt <FEFF005300750072>"));
}

#[test]
fn gradients_soft_masks_and_isolated_overlap_stay_vector() {
    let art = r##"
      <defs>
        <linearGradient id="l"><stop stop-color="red" stop-opacity=".2"/>
          <stop offset=".35" stop-color="green"/><stop offset="1" stop-color="blue"/></linearGradient>
        <radialGradient id="r"><stop stop-color="white"/><stop offset="1" stop-color="black"/></radialGradient>
        <mask id="m"><rect width="200" height="100" fill="url(#r)"/></mask>
        <clipPath id="c"><circle cx="80" cy="50" r="44"/></clipPath>
      </defs>
      <g mask="url(#m)" clip-path="url(#c)" opacity=".75" style="mix-blend-mode: multiply">
        <path d="M0 0h180v100H0z" fill="url(#l)"/>
        <ellipse cx="70" cy="40" rx="40" ry="19" fill="none" stroke="url(#r)" stroke-width="4"/>
      </g>"##;
    let v = illustration(art, "![Sun](map.svg)", json!({}));
    let result = v.export(Format::Pdf).unwrap();
    let pdf = String::from_utf8_lossy(&result.bytes);
    for marker in
        ["/ShadingType 2", "/ShadingType 3", "/FunctionType 3", "/SMask", "/Group << /S /Transparency", "/BM /Multiply"]
    {
        assert!(pdf.contains(marker), "missing {marker}");
    }
    assert!(!pdf.contains("/Subtype /Image"));
    assert_eq!(result.bytes, v.export(Format::Pdf).unwrap().bytes);
}

#[test]
fn raster_fallback_is_whole_bounded_and_reported() {
    let svg = format!(
        r##"{PLATE}<defs><filter id="f"><feGaussianBlur stdDeviation="3"/></filter></defs>
        <g filter="url(#f)">{PLATE}</g>"##
    );
    let view = illustration(&svg, "![Fog](map.svg)", json!({}));
    let limited = ExportOptions { max_pixels: 1, ..Default::default() };
    assert!(matches!(view.export_with(Format::Pdf, &limited, &CancellationToken::new(), |_| {}), Err(Error::Limit(_))));
    let p = view.export(Format::Pdf).unwrap();
    let text = String::from_utf8_lossy(&p.bytes);
    assert!(text.contains("/Subtype /Image"));
    assert!(!text.contains("/Subtype /Form "));
    assert_eq!(p.diagnostics.iter().filter(|d| d.code == "pdfRasterizedSvg").count(), 1);
}

#[test]
fn opaque_targets_preserve_geometry_or_reject_alpha_in_strict_mode() {
    let svg = format!(r#"<g opacity=".5">{PLATE}</g>"#);
    let config =
        |conflict: &str| json!({"pdfGeneration":{"conformance":["pdfa-1b"],"archive":{"onConflict":conflict}}});
    let v = illustration(&svg, "![Light](map.svg)", config("error"));
    assert!(matches!(v.export(Format::Pdf), Err(Error::Export(_))));
    let v = illustration(&svg, "![Light](map.svg)", config("warn"));
    let p = v.export(Format::Pdf).unwrap();
    assert!(p.diagnostics.iter().any(|d| d.code == "pdfaTransparency"));
    let text = String::from_utf8_lossy(&p.bytes);
    assert!(!text.contains("/SMask") && !text.contains("/S /Transparency"));
    let v = illustration(PLATE, "![Light](map.svg)", config("error"));
    assert!(String::from_utf8_lossy(&v.export(Format::Pdf).unwrap().bytes).contains("/Subtype /Form "));
}

#[test]
fn svg_text_reuses_book_fonts_and_its_own_local_resources() {
    let simple = r#"<text x="20" y="60" font-family="EB Garamond" font-size="32">Luz</text>"#;
    let v = illustration(simple, "![Lamp](map.svg)", json!({}));
    let p = v.export(Format::Pdf).unwrap();
    let pdf = String::from_utf8_lossy(&p.bytes);
    assert!(!p.diagnostics.iter().any(|d| d.code == "pdfOutlinedSvgText" || d.code == "pdfRasterizedSvg"));
    assert!(pdf.contains("/Font << /F"));
    assert_eq!(pdf.matches("/Subtype /Type0 ").count(), 1);
    let complex =
        r#"<text x="20" y="60" font-family="EB Garamond" font-size="32" fill="none" stroke="blue">Luz</text>"#;
    let v = illustration(complex, "![Lamp](map.svg)", json!({}));
    let p = v.export(Format::Pdf).unwrap();
    assert!(p.diagnostics.iter().any(|d| d.code == "pdfOutlinedSvgText"));
    assert!(!p.diagnostics.iter().any(|d| d.code == "pdfRasterizedSvg"));
}
