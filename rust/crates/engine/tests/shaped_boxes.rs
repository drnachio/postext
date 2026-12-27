//! Tables with round corners, pictures cut in nine and boxes whose sides
//! and corners differ, in every output.
#![cfg(feature = "publication")]
use postext_engine::{Chapter, Engine, Format, OpenOptions, Snapshot, quality::SliceAxis};
use serde_json::{Value, json};

const ART: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="60" height="30" viewBox="0 0 60 30"><rect width="60" height="30" fill="#00ff00"/><path d="M0 0H10V10H0ZM50 0H60V10H50ZM0 20H10V30H0ZM50 20H60V30H50Z" fill="#ff0000"/><path d="M10 0H30V10H10ZM10 20H30V30H10Z" fill="#0000ff"/></svg>"##;

fn mm(value: f64) -> Value {
    json!({"value":value,"unit":"mm"})
}
fn ink(hex: &str) -> Value {
    json!({"hex":hex})
}
fn view(markdown: &str, mut config: Value, resources: Value) -> Snapshot {
    config["page"] = json!({"sizePreset":"custom","width":mm(100.),"height":mm(100.),"dpi":72,
            "margins":{"top":mm(10.),"bottom":mm(10.),"left":mm(10.),"right":mm(10.)}});
    config["layout"] = json!({"layoutType":"single"});
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    engine
        .register_font("Open Sans", &include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf")[..])
        .unwrap();
    let manifest = json!({"version":1,"id":"shapes","name":"Shapes","locale":"en",
        "configVersion":postext_engine::CONFIG_VERSION,"markdown":"one.md","config":config,"resources":resources});
    let files = [("ring.svg".into(), ART.as_bytes().into())].into();
    let doc = OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], files).unwrap();
    engine.compose(&doc).unwrap()
}
fn file(view: &Snapshot, format: Format) -> String {
    String::from_utf8_lossy(&view.export(format).unwrap().bytes).into_owned()
}
fn part(view: &Snapshot, format: Format, name: &str) -> String {
    let files = postext_compress::unzip(&view.export(format).unwrap().bytes, 16 << 20).unwrap().into_iter();
    files
        .filter(|f| String::from_utf8_lossy(&f.name).contains(name))
        .map(|f| String::from_utf8(f.data).unwrap())
        .collect()
}

fn table(rules: &str, radius: f64) -> Snapshot {
    let cell = |row: usize, column: usize| json!({"content":format!("{row}{column}"),"isHeader":row == 0});
    let rows: Vec<Value> = (0..3).map(|r| (0..2).map(|c| cell(r, c)).collect()).collect();
    view(
        "See :ref{id=t}.",
        json!({"tableStyle":{"rules":rules,"borderRadius":mm(radius),"borderWidth":mm(1.),"borderColor":ink("#0000ff"),
            "headerBackground":ink("#ff0000"),"bodyBackground":ink("#00ff00")}}),
        json!([{"id":"t","typeId":"table","kind":"table","createdAt":1,"table":{"model":{"rows":rows}}}]),
    )
}

#[test]
fn a_round_table_cuts_its_fills_and_rounds_its_frame() {
    let plain = file(&table("grid", 0.), Format::Svg);
    let round = file(&table("grid", 5.), Format::Svg);
    assert_eq!(round.matches("<clipPath").count(), plain.matches("<clipPath").count() + 2);
    // Word keeps the inner rules in the cells and draws the rest.
    let xml = part(&table("grid", 5.), Format::DocxFacsimile, "word/document.xml");
    assert!(!xml.contains("w:shd") && xml.contains("cubicBezTo"));
    assert_eq!(xml.matches(r#"<w:top w:val="single""#).count(), 4);
    let xml = part(&table("grid", 0.), Format::DocxFacsimile, "word/document.xml");
    assert_eq!(xml.matches(r#"<w:top w:val="single""#).count(), 6);
    assert!(xml.contains("w:shd") && !xml.contains("cubicBezTo"));
}

fn frame(edges: &str, inset: f64) -> Snapshot {
    let px = json!({"value":inset,"unit":"px"});
    view(
        "Bees.",
        json!({"header":{"enabled":true,"elements":[{"kind":"image","id":"ring","resourceId":"f","fit":"slice",
            "slice":{"top":px,"right":px,"bottom":px,"left":px,"edges":edges},
            "placement":{"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":mm(10.),"y":mm(20.)},
                "size":{"width":mm(80.),"height":mm(60.)}}}]}}),
        json!([{"id":"f","typeId":"figure","kind":"svg","createdAt":1,"altText":"Ring","svg":{"fileId":"ring.svg","width":60,"height":30}}]),
    )
}

#[test]
fn a_picture_cut_in_nine_keeps_its_corners() {
    let view = frame("stretch", 10.);
    assert!(view.slice_notices().unwrap().is_empty());
    let xml = part(&view, Format::DocxFacsimile, "word/document.xml");
    assert_eq!(xml.matches("<pic:pic").count(), 9);
    // One of the nine says what it is, in its anchor and in its picture.
    assert_eq!(xml.matches(r#"descr="Ring""#).count(), 2);
    let xml = part(&view, Format::Idml, "Spread");
    assert_eq!(xml.matches("<Link ").count(), 9);
}

/// A box whose corners, sides and fill all differ, with a tab of its own.
#[test]
fn a_box_is_drawn_with_its_own_corners_and_sides() {
    let style = json!([{"id":"card","borderRadius":{"topLeft":mm(5.),"topRight":mm(1.),"bottomRight":mm(0.),"bottomLeft":mm(3.)},
        "background":{"kind":"linear","angle":60,"stops":[{"offset":0,"color":ink("#ddeeff")},{"offset":1,"color":ink("#ffeecc")}]},
        "border":{"enabled":true,"color":ink("#aa3300"),"width":mm(0.5),
            "sides":{"top":{"width":mm(1.)},"left":{"color":ink("#1177aa")},"right":{"enabled":false}}},
        "label":{"position":"top-left","joined":true,"height":mm(6.),"paddingX":mm(3.),"inset":mm(12.),"fillet":mm(1.)}}]);
    let text = ":::callout{type=\"card\" label=\"Hive\"}\nBees fly over the garden.\n:::\n";
    let view = view(text, json!({"calloutStyles":style}), json!([]));
    let paint = &view.page(0).unwrap().fragments.iter().find_map(|f| f.callout.as_ref()).unwrap().paint;
    // The fill and one path for each of the two colours.
    assert_eq!(paint.shapes.len(), 3);
    let svg = file(&view, Format::Svg);
    for item in ["<linearGradient", "#aa3300", "#1177aa"] {
        assert!(svg.contains(item), "{item}");
    }
    let xml = part(&view, Format::DocxFacsimile, "word/document.xml");
    for item in ["<a:gradFill", r#"val="AA3300""#, r#"val="1177AA""#] {
        assert!(xml.contains(item), "{item}");
    }
    let xml = part(&view, Format::Idml, "Spreads/Spread_");
    for item in ["R=170 G=51 B=0", "R=17 G=119 B=170"] {
        assert!(xml.contains(item), "{item}");
    }
}

fn placed(x: f64, y: f64, width: f64, height: f64) -> Value {
    json!({"anchor":{"to":"trim","edge":"top-left"},"offset":{"x":mm(x),"y":mm(y)},"size":{"width":mm(width),"height":mm(height)}})
}

/// A page with one frame, whose style names no colour of its own.
fn sheet(frame: Value, fence: &str) -> Snapshot {
    let mut whole = json!({"name":"box","style":"card","width":mm(50.),"height":mm(30.),
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":mm(20.),"y":mm(20.)}}});
    frame.as_object().unwrap().iter().for_each(|(k, v)| whole[k] = v.clone());
    let config = json!({
        "colorPalette":[{"id":"main-color","name":"Main","value":{"hex":"#118833","model":"hex"}},
            {"id":"soft","name":"Soft","value":{"hex":"#ccddee","model":"hex"}}],
        "calloutStyles":[{"id":"card","background":{"hex":"#000000","paletteId":"soft"},"stripe":{"enabled":true,"side":"left"},
            "borderRadius":mm(2.),"border":{"enabled":true,"width":mm(0.5),"color":ink("#aa3300")},"label":{"position":"top-left"}}],
        "frameLooks":[{"id":"night","background":ink("#112233"),"body":{"color":ink("#fefefe")}}],
        "pageTemplates":[{"id":"poster","area":"trim","frames":[whole]}]});
    let text = format!(
        "::::page{{template=poster{fence}}}\n:::frame{{slot=box label=\"Hive\" title=\"Bees\"}}\nThey fly.\n:::\n::::\n"
    );
    view(&text, config, json!([]))
}
fn surfaces(view: &Snapshot) -> Vec<String> {
    let sheet = view.page(0).unwrap().composed.as_ref().unwrap();
    sheet.frames[0].panel.as_ref().unwrap().surfaces.iter().map(|s| s.paint.fill.hex()).collect()
}

#[test]
fn a_frame_takes_the_colours_of_the_palette() {
    // The background follows its entry, and the stripe and the tab the
    // main colour of the book.
    assert_eq!(surfaces(&sheet(json!({}), "")), ["#ccddee", "#118833", "#118833"]);
    let own = sheet(json!({}), " palette=\"main-color=#771177 soft=#fedcba\"");
    assert_eq!(surfaces(&own), ["#fedcba", "#771177", "#771177"]);
}

#[test]
fn a_look_changes_the_box_of_a_frame() {
    let look = json!({"look":{"background":ink("#ffeedd"),"stripe":{"color":ink("#0000ff")},
        "border":{"color":ink("#00ff00")},"label":{"background":ink("#ff0000")}}});
    let view = sheet(look, "");
    assert_eq!(surfaces(&view), ["#ffeedd", "#0000ff", "#ff0000"]);
    let sheet = view.page(0).unwrap().composed.as_ref().unwrap();
    let paint = &sheet.frames[0].panel.as_ref().unwrap().surfaces[0].paint;
    assert_eq!(paint.line().unwrap().0.hex(), "#00ff00");
}

#[test]
fn every_output_draws_the_box_of_a_frame() {
    let view = sheet(json!({"rotate":30}), "");
    let xml = part(&view, Format::DocxFacsimile, "word/document.xml");
    for item in ["CCDDEE", "AA3300", "118833", ">Hive<", ">Bees<", r#"rot="1800000""#] {
        assert!(xml.contains(item), "{item}");
    }
    let xml = part(&view, Format::Idml, "Spreads/Spread_");
    for item in ["Color/Soft", "R=170 G=51 B=0", "Color/Main"] {
        assert!(xml.contains(item), "{item}");
    }
    let stories = part(&view, Format::Idml, "Stories/");
    assert!(stories.contains("Hive") && stories.contains("Bees"));
}

#[test]
fn a_box_of_a_running_head_keeps_its_border() {
    let header = json!([{"kind":"box","id":"band","placement":placed(20., 2., 40., 6.),
            "style":{"borderColor":ink("#aa3300"),"borderWidth":mm(0.5),"borderRadius":mm(2.)}},
        {"kind":"text","id":"head","content":"Hives","placement":placed(22., 3., 30., 4.)}]);
    let view = view("Bees.", json!({"header":{"enabled":true,"elements":header}}), json!([]));
    let xml = part(&view, Format::DocxFacsimile, "word/document.xml");
    assert!(xml.contains(r#"prst="roundRect""#) && xml.contains("AA3300"));
    // The head is written once, without an empty box in its place.
    assert_eq!(xml.matches("RunningHead").count(), 1);
    let xml = part(&view, Format::Idml, "Spread");
    assert!(xml.contains("R=170 G=51 B=0"));
}

#[test]
fn insets_without_room_are_reported() {
    let view = frame("stretch", 20.);
    let [notice] = &view.slice_notices().unwrap()[..] else { panic!() };
    assert_eq!(notice.axis, SliceAxis::Y);
    assert_eq!((notice.element.as_deref(), &*notice.resource, notice.page), (Some("ring"), "f", 0));
    assert_eq!((notice.insets_mm, notice.available_mm), (14.1, 10.6));
}

#[cfg(feature = "raster")]
mod ink {
    use super::*;
    use postext_engine::{CancellationToken, Color, ExportOptions, publication::Rasterizer};

    /// Colours at points given in millimetres.
    fn at<const N: usize>(view: &Snapshot, points: [(f64, f64); N]) -> [[u8; 3]; N] {
        let options = ExportOptions { dpi: 254., paper: Color::WHITE, ..Default::default() };
        let sheet = Rasterizer::new(view).render(&options, &CancellationToken::new()).unwrap();
        if let Ok(dir) = std::env::var("POSTEXT_SHOW") {
            let name = std::thread::current().name().unwrap_or("page").replace(':', "-");
            let mut out = format!(
                "P7\nWIDTH {}\nHEIGHT {}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n",
                sheet.width, sheet.height
            )
            .into_bytes();
            out.extend(&sheet.rgba);
            std::fs::write(format!("{dir}/{name}.pam"), out).unwrap();
        }
        points.map(|(x, y)| {
            let i = (((y * 10.) as u32 * sheet.width + (x * 10.) as u32) * 4) as usize;
            [0, 1, 2].map(|k| sheet.rgba[i + k])
        })
    }
    const WHITE: [u8; 3] = [255; 3];
    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    #[test]
    fn round_corners_show_the_page() {
        for rules in ["grid", "outer", "horizontal", "booktabs", "none"] {
            let view = table(rules, 4.);
            let page = view.page(0).unwrap();
            let bounds = page.fragments.iter().find_map(|f| match f.object.as_deref()? {
                postext_engine::vdt::Object::Table(t) => Some(t.bounds),
                _ => None,
            });
            let b = bounds.unwrap();
            let mm = |v: f64| v / 72. * 25.4;
            let (x, y) = (mm(b.x), mm(b.y));
            let [corner, near, fill] = at(&view, [(x + 0.7, y + 0.7), (x + 1.5, y + 2.6), (x + 2.6, y + 2.2)]);
            assert_eq!(corner, WHITE, "{rules}");
            assert_eq!(fill, RED, "{rules}");
            assert_ne!(near, WHITE, "{rules}");
        }
    }

    #[test]
    fn a_thick_border_keeps_its_round_edge() {
        let style = json!([{"id":"card","borderRadius":mm(2.),"background":ink("#00ff00"),
            "border":{"enabled":true,"color":ink("#0000ff"),"width":mm(5.)}}]);
        let view = view(":::callout{type=\"card\"}\nBees.\n:::\n", json!({"calloutStyles":style}), json!([]));
        assert_eq!(at(&view, [(10.3, 10.3), (12., 12.), (10.5, 14.)]), [WHITE, BLUE, BLUE]);
    }

    #[test]
    fn a_picture_repeats_between_its_corners() {
        // One unit of the picture is a pixel at 72 dpi.
        let u = 25.4 / 72.;
        // The header is measured from the margins.
        let (x, y) = (20., 20.);
        let points = [(5., 5.), (12., 5.), (28., 5.), (33., 5.), (47., 5.), (52., 5.), (222., 5.), (5., 75.)];
        let shown = at(&frame("repeat", 10.), points.map(|(a, b)| (x + a * u, y + b * u)));
        assert_eq!(shown, [RED, BLUE, BLUE, GREEN, GREEN, BLUE, RED, GREEN]);
    }
}
