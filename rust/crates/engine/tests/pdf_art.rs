#![cfg(all(feature = "pdf", feature = "raster"))]

use postext_engine::{CONFIG_VERSION, CancellationToken, Engine, Error, ExportOptions, Format, OpenOptions, Snapshot};
use serde_json::{Value, json};
use std::{collections::BTreeMap, sync::Arc};
#[path = "pdf/streams.rs"]
mod streams;

const FONT: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const PLATE: &str = r##"<path fill="#1653b6" stroke="red" stroke-width="1" d="M0 0h90v90H0z"/>"##;
const BOLD: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf");

fn illustration(svg: &str, markdown: &str, config: Value) -> Snapshot {
    pictured(svg, markdown, config, &[])
}

fn pictured(svg: &str, markdown: &str, config: Value, fonts: &[(&str, &'static [u8])]) -> Snapshot {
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
    for &(family, bytes) in fonts {
        engine.register_font(family, bytes).unwrap();
    }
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

#[test]
fn words_of_a_picture_find_the_faces_by_the_names_of_the_book() {
    let word = |family: &str, weight: u16| {
        format!(r#"<text x="20" y="60" font-family="{family}" font-weight="{weight}" font-size="32">Luz</text>"#)
    };
    let live = |svg: &str, fonts: &[(&str, &'static [u8])]| {
        let v = pictured(svg, "![Lamp](map.svg)", json!({}), fonts);
        let p = v.export(Format::Pdf).unwrap();
        (!p.diagnostics.iter().any(|d| d.code == "pdfOutlinedSvgText"), p.bytes)
    };
    assert!(live(&word("Meadow", 400), &[("Meadow", FONT)]).0);
    assert!(live(&word("EB Garamond", 700), &[("EB Garamond", BOLD)]).0);
    // A face inside the picture serves the families that the book lacks.
    let data = base64::Engine::encode(&base64::engine::general_purpose::STANDARD, BOLD);
    let rule = format!("<style>@font-face{{font-family:'Own';src:url(data:font/ttf;base64,{data})}}</style>");
    let own = live(&(rule + &word("Own", 400)), &[]).1;
    assert_ne!(own, live(&word("Own", 400), &[]).1);
}

/// A figure in one ink prints on the plate of that ink, at the strength of
/// each of its colors. Its reading copy shows the tints.
#[test]
fn one_ink_reaches_its_own_plate() {
    let ink =
        json!({"hex":"#1a7f5c","model":"spot","spot":{"name":"PANTONE 7727 C","tint":100,"cmyk":{"c":90,"y":70}}});
    let art = r##"<path fill="#000" d="M0 0h90v90H0z"/><path fill="white" d="M0 0h50v90H0z"/>
        <path fill="#808080" d="M0 0h20v90H0z"/><path d="M0 0h10v9H0z"/>"##;
    let set = |single: bool| {
        let look = json!({"diagramStyle":{"singleInk":single,"inkColor":ink}});
        illustration(art, "![Sun](map.svg)", look)
    };
    let pdf = |v: &Snapshot| {
        let mut options = ExportOptions::default();
        options.pdf.color_space = Some(postext_engine::publication::pdf::ColorSpace::Cmyk);
        let profile = include_bytes!("../../../../apps/web/public/icc/fogra39.icc");
        options.pdf.output_profile = Some(profile.as_slice().into());
        let out = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
        let mut text = String::new();
        streams::visit(&out.bytes, |s| text.push_str(s));
        text
    };
    let printed = pdf(&set(true));
    for tint in ["/S0 cs 1 scn", "/S0 cs 0 scn", "/S0 cs 0.4"] {
        assert!(printed.contains(tint), "{tint}");
    }
    // A shape without a paint of its own keeps its default black.
    assert_eq!(printed.matches("/S0 cs").count(), 3);
    assert!(!pdf(&set(false)).contains("/S0 cs"));
    let page = String::from_utf8_lossy(&set(true).export(Format::Svg).unwrap().bytes).into_owned();
    use base64::Engine as _;
    let marked = page.split("data:image/svg+xml;base64,").skip(1).any(|part| {
        let data = &part[..part.find('"').unwrap()];
        let bytes = base64::engine::general_purpose::STANDARD.decode(data).unwrap();
        String::from_utf8(bytes).unwrap().contains("data-postext-single-ink=\"#1a7f5c\"")
    });
    assert!(marked);
}

#[test]
fn a_package_holds_no_picture_that_asks_for_a_file_outside() {
    let text = "# One\n\n![Map](map.svg)";
    let far = illustration(r#"<image href="https://example.com/a.png" width="9" height="9"/>"#, text, json!({}));
    for format in [Format::EpubFixed, Format::Epub] {
        let Err(Error::Unsupported(message)) = far.export(format) else { panic!("{format:?}") };
        assert!(message.ends_with(": resources/map.svg"), "{message}");
    }
    // A browser loads nothing for a picture of a page.
    far.export(Format::Html).unwrap();
    let near = illustration(&format!("<style>@media print{{path{{fill:red}}}}</style>{PLATE}"), text, json!({}));
    near.export(Format::EpubFixed).unwrap();
}

fn exported_figure(v: &Snapshot, cmyk: bool) -> (String, String) {
    let mut options = ExportOptions::default();
    if cmyk {
        options.pdf.color_space = Some(postext_engine::publication::pdf::ColorSpace::Cmyk);
        let profile = include_bytes!("../../../../apps/web/public/icc/fogra39.icc");
        options.pdf.output_profile = Some(profile.as_slice().into());
    }
    let out = v.export_with(Format::Pdf, &options, &CancellationToken::new(), |_| {}).unwrap();
    assert!(!out.diagnostics.iter().any(|d| d.code == "pdfRasterizedSvg"));
    let mut content = String::new();
    streams::visit(&out.bytes, |s| content.push_str(s));
    (String::from_utf8_lossy(&out.bytes).into_owned(), content)
}

#[test]
fn svg_named_inks_and_their_tints_stay_local_to_the_paints_that_name_them() {
    let svg = r##"<rect width="20" height="40" fill="#e4002b icc-named-color(PANTONE, &quot;Red, deep&quot;)"/>
    <rect x="20" width="20" height="40" fill="#e4002b" />
    <rect x="40" width="20" height="40" fill="#00a3e0" data-spot="Cool blue" data-spot-tint="60%"/>
    <path d="M80 0V40" fill="none" stroke="#e4002b" data-spot="Dark red" data-spot-tint=".25"/>
    <path d="M100 0V40" style="stroke:#00a3e0 icc-named-color(P, 'Cool blue', 15)"/>
    <path d="M120 0V40" stroke="#00a3e0" data-spot="To process"/>"##;
    let settings = json!({"print":{"inks":[
        {"name":"Warm red","aliases":["Red, deep","Dark red"],"cmyk":{"c":5,"m":80,"y":50,"k":10}},
        {"name":"To process","output":"process"}]}});
    let view = illustration(svg, "![Colour chart](map.svg)", settings);
    let (screen, normal) = exported_figure(&view, false);
    assert!(!screen.contains("/Separation"));
    assert_eq!(normal.matches(&format!("{} 0 {} rg", 228. / 255., 43. / 255.)).count(), 2, "{normal}");
    let (file, content) = exported_figure(&view, true);
    assert_eq!(file.matches("[/Separation /Warm#20red ").count(), 1);
    assert_eq!(file.matches("[/Separation /Cool#20blue ").count(), 1);
    assert!(!file.contains("/To#20process") && !file.contains("/Dark#20red"));
    assert!(file.contains("/C1 [0.05 0.8 0.5 0.1]"));
    assert_eq!(content.matches("/S0 cs 1 scn").count(), 1, "{content}");
    assert!(content.contains("/S0 CS 0.25 SCN"), "{content}");
    assert!(content.contains("/S1 cs 0.6 scn"), "{content}");
    assert!(content.contains("/S1 CS 0.15 SCN"), "{content}");
    assert_eq!(content.matches(" scn\n").count(), 2);
    assert_eq!(content.matches(" SCN\n").count(), 2);
}

#[test]
fn svg_named_ink_uses_the_existing_plate_and_keeps_real_colours_on_the_screen() {
    let source = r##"<style>.brand{fill:#151515 icc-named-color(P,"Navy",35%)}</style>
      <rect width="20" height="20" class="brand"/>
      <rect width="20" height="20" x="30" fill="#000000"/>
      <rect width="20" height="20" x="60" fill="#000001"/>
      <rect width="20" height="20" x="90" fill="#0033a0"/>
      <g fill="#234" data-spot="Navy"><rect x="120" width="20" height="20"/></g>
      <defs><rect id="unused" width="2" height="2" fill="#333" data-spot="Unused"/></defs>"##;
    let swatch = json!({"hex":"#0033a0","model":"spot","spot":{"name":"Navy","tint":80,"cmyk":{"c":100,"m":66,"k":2}}});
    let view = |print: Value| {
        illustration(
            source,
            "![Logo](map.svg)",
            json!({
                "diagramStyle":{"singleInk":false,"inkColor":swatch},"print":print
            }),
        )
    };
    let illustration = view(json!({}));
    let (file, content) = exported_figure(&illustration, true);
    assert_eq!(file.matches("[/Separation /Navy ").count(), 1);
    assert!(!file.contains("/Unused"));
    assert!(file.contains("/C1 [1 0.66 0 0.02]"));
    for tint in ["0.35", "0.8", "1"] {
        assert!(content.contains(&format!("/S0 cs {tint} scn")), "{content}");
    }
    assert_eq!(content.matches("/S0 cs ").count(), 3, "{content}");
    let (file, content) = exported_figure(&view(json!({"plates":{"inks":["Black","Navy"]}})), true);
    assert!(file.contains("[/Separation /Navy /DeviceCMYK"));
    assert!(content.contains(" cs 0.35 scn"), "{content}");

    let page = String::from_utf8(illustration.export(Format::Svg).unwrap().bytes).unwrap();
    use base64::Engine as _;
    let image = page.split("data:image/svg+xml;base64,").nth(1).unwrap().split('"').next().unwrap();
    let xml = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(image).unwrap()).unwrap();
    assert!(xml.contains("fill:#151515") && !xml.contains("icc-named-color("), "{xml}");
}

#[test]
fn unnamed_process_icc_paints_draw_their_rgb_fallback_on_screen() {
    let plain = r##"<rect fill="#da356b" x="10" width="90" height="100"/>"##;
    let icc = r##"<rect fill="#da356b icc-color(id, 0, 0.3, 0.1, 0)" x="10" width="90" height="100"/>"##;
    let draw = |svg| illustration(svg, "![Chart](map.svg)", json!({}));
    let (a, b) = (draw(plain), draw(icc));
    for space in [false, true] {
        assert_eq!(exported_figure(&a, space).1, exported_figure(&b, space).1);
    }
    assert_eq!(a.export(Format::Png).unwrap().bytes, b.export(Format::Png).unwrap().bytes);
}

#[test]
fn svg_spot_attributes_follow_computed_styles_including_inherited_no_fill() {
    let svg = r##"<style>.red {fill:#e4002b} .skip {fill:none; stroke:#e4002b;} .blue {fill:#00a3e0 !important}</style>
    <rect width="20" height="40" class="red" data-spot="Ruby"/>
    <g style="fill:none;stroke:#e4002b;stroke-width:2"><rect x="20" width="20" height="40" data-spot="Ruby"/></g>
    <g class="skip"><rect x="40" width="20" height="40" data-spot="Sapphire"/></g>
    <rect x="60" width="20" height="40" class="blue" data-spot="Sapphire"/>
    <rect x="80" width="20" height="40" class="red" style="fill:#00a3e0" data-spot="Sapphire"/>
    <g style="fill:#00a3e0"><rect x="100" width="20" height="40" data-spot="Sapphire"/></g>
    <rect x="120" width="20" height="40" style="fill:#e4002b icc-named-color(P,'Ruby') !important"/>"##;
    let v = illustration(svg, "![Styles](map.svg)", json!({}));
    let (_, screen) = exported_figure(&v, false);
    assert_eq!(screen.matches(&format!("{} 0 {} rg", 228. / 255., 43. / 255.)).count(), 2, "{screen}");
    let (file, press) = exported_figure(&v, true);
    assert_eq!(file.matches("[/Separation /Ruby ").count(), 1);
    assert_eq!(file.matches("[/Separation /Sapphire ").count(), 1);
    assert_eq!(press.matches("1 scn").count(), 5, "{press}");
    assert_eq!(press.matches("1 SCN").count(), 2, "{press}");
}
