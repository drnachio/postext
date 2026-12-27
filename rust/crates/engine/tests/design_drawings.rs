//! Paths, gradients and compositing of designed elements, in every output.
#![cfg(feature = "publication")]
use postext_engine::{Document, Engine, Format, Snapshot, vdt::RunningKind};
use serde_json::Value;

fn view(name: &str) -> Snapshot {
    let cases: Value = serde_json::from_str(include_str!("../../../migration/openers/chapter-rules.json")).unwrap();
    let case = cases["cases"].as_array().unwrap().iter().find(|c| c["key"] == name).unwrap();
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    engine
        .register_font("Open Sans", &include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf")[..])
        .unwrap();
    let doc = Document::markdown(case["markdown"].as_str().unwrap()).with_config(case["config"].clone()).unwrap();
    engine.compose(&doc).unwrap()
}

fn file(view: &Snapshot, format: Format) -> String {
    String::from_utf8_lossy(&view.export(format).unwrap().bytes).into_owned()
}

/// The parts of a package whose path contains a word.
fn part(view: &Snapshot, format: Format, name: &str) -> String {
    let files = postext_compress::unzip(&view.export(format).unwrap().bytes, 16 << 20).unwrap().into_iter();
    files
        .filter(|f| String::from_utf8_lossy(&f.name).contains(name))
        .map(|f| String::from_utf8(f.data).unwrap())
        .collect()
}

#[test]
fn a_page_keeps_its_drawings_as_vectors() {
    let view = view("furniture path gradients");
    let drawings = view.page(0).unwrap().running.iter().filter(|e| e.kind == RunningKind::Drawing);
    assert_eq!(drawings.count(), 5);
    let svg = file(&view, Format::Svg);
    assert!(svg.contains("<linearGradient") && svg.contains("<radialGradient"));
    let groups = file(&self::view("furniture path groups"), Format::Svg);
    assert!(groups.contains("mix-blend-mode:multiply"));
    let mixed = file(&self::view("furniture path compositing"), Format::Svg);
    assert!(mixed.contains("<mask") && mixed.contains(r#"clip-rule="evenodd""#));
}

#[cfg(feature = "pdf")]
#[test]
fn a_print_file_shades_and_mixes() {
    let gradients = file(&view("furniture path gradients"), Format::Pdf);
    assert!(gradients.contains("/ShadingType 2") && gradients.contains("/ShadingType 3"));
    let mixed = file(&view("furniture path compositing"), Format::Pdf);
    assert!(mixed.contains("/BM /Multiply") && mixed.contains("/SMask"));
}

#[cfg(feature = "raster")]
#[test]
fn a_mask_lets_the_page_through_where_its_gradient_is_clear() {
    use postext_engine::{CancellationToken, Color, ExportOptions, publication::Rasterizer};
    let ink = |hex: &str| serde_json::json!({"hex": hex});
    let config = serde_json::json!({"header":{"elements":[{"kind":"box","id":"b","style":{"backgroundColor":ink("#ff0000")},
        "mask":{"kind":"gradient","gradient":{"kind":"linear","angle":90,
            "stops":[{"offset":0,"color":ink("#00000000")},{"offset":1,"color":ink("#000000")}]}},
        "placement":{"anchor":{"to":"page","edge":"top-left"},
            "size":{"width":{"value":40,"unit":"mm"},"height":{"value":10,"unit":"mm"}}}}]}});
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    let view = engine.compose(&Document::markdown("One line.").with_config(config).unwrap()).unwrap();
    let options = ExportOptions { dpi: 72., paper: Color::WHITE, ..Default::default() };
    let sheet = Rasterizer::new(&view).render(&options, &CancellationToken::new()).unwrap();
    let green = |x: u32| sheet.rgba[((14 * sheet.width + x) * 4 + 1) as usize];
    assert!(green(1) > 248 && (110..146).contains(&green(56)) && green(111) < 8, "{:?}", [1, 56, 111].map(green));
}

#[test]
fn an_office_file_gets_editable_shapes() {
    let word = |name| part(&view(name), Format::DocxFacsimile, "word/document.xml");
    let xml = word("furniture path gradients");
    for item in
        [r#"<a:gradFill rotWithShape="1"><a:gsLst><a:gs pos="10000">"#, r#"<a:lin ang="5400000""#, r#"path="circle""#]
    {
        assert!(xml.contains(item), "{item}");
    }
    let xml = word("furniture path groups");
    // A dash of 2 pt on a line of 1.5 pt.
    assert!(xml.contains(r#"cap="sq""#) && xml.contains(r#"<a:ds d="133333" sp="133333"/>"#));
    let xml = part(&view("furniture path groups"), Format::Idml, "MasterSpread");
    assert!(xml.contains(r#"StrokeDashAndGap="2 2" EndCap="ProjectingEndCap""#));
}

/// The decoration of a page template lies under the frames, except what asks
/// to go over them.
#[test]
fn a_template_decorates_under_and_over_its_frames() {
    let laid = view("decoration: under and over the frames");
    let order = |text: &str, items: [&str; 3]| {
        let at = items.map(|item| text.find(item).unwrap_or_else(|| panic!("{item}")));
        assert!(at.is_sorted(), "{items:?} {at:?}");
    };
    order(&file(&laid, Format::Svg), ["#ccddee", "bees", "#118855"]);
    order(&part(&laid, Format::DocxFacsimile, "word/document.xml"), ["CCDDEE", "bees", "118855"]);
    // The pages of an IDML file name their stories and hold their boxes.
    let spread = part(&laid, Format::Idml, "Spreads/Spread_");
    order(&spread, ["R=204 G=221 B=238", "<TextFrame", "R=17 G=136 B=85"]);
}

/// An empty frame leaves its lines to the page. One with text keeps them
/// under its words.
#[test]
fn a_frame_is_ruled_with_and_without_text() {
    let laid = view("decoration: ruled lines of an empty and a filled frame");
    let page = laid.page(0).unwrap();
    let frames = &page.composed.as_ref().unwrap().frames;
    let lines = frames.iter().map(|f| f.panel.as_ref().map_or(0, |p| p.surfaces.len()));
    assert_eq!(lines.collect::<Vec<_>>(), [5, 0]);
    let svg = file(&laid, Format::Svg);
    assert_eq!(svg.matches("#7e98ab").count(), 10);
}
