//! The icon of a label tab and pictures painted in one color.
#![cfg(feature = "publication")]
#[cfg(all(feature = "pdf", feature = "raster"))]
use postext_engine::vdt::HeadingContent;
use postext_engine::{Chapter, Engine, Format, OpenOptions, Snapshot};
use serde_json::{Value, json};

const RING: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24"><circle cx="12" cy="12" r="11"/><circle cx="12" cy="12" r="6" fill="#ffcc00"/></svg>"##;
/// A red disc of eight pixels on nothing.
#[rustfmt::skip]
const DISC: &[u8] = &[0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0x00, 0x00, 0x00, 0x0d, 0x49, 0x48, 0x44, 0x52, 0x00, 0x00, 0x00, 0x08, 0x00, 0x00, 0x00, 0x08, 0x08, 0x06, 0x00, 0x00, 0x00, 0xc4, 0x0f, 0xbe, 0x8b, 0x00, 0x00, 0x00, 0x1c, 0x49, 0x44, 0x41, 0x54, 0x78, 0xda, 0x63, 0x60, 0x20, 0x16, 0x9c, 0x90, 0x93, 0xfb, 0x8f, 0x8c, 0xf1, 0x4a, 0x62, 0x28, 0xa2, 0x83, 0x02, 0x82, 0x8e, 0xc4, 0x07, 0x00, 0x2a, 0x27, 0x40, 0x61, 0x51, 0x81, 0x1a, 0x09, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4e, 0x44, 0xae, 0x42, 0x60, 0x82];

fn view(markdown: &str, mut config: Value) -> Snapshot {
    let mm = |v: f64| json!({"value":v,"unit":"mm"});
    config["page"] = json!({"sizePreset":"custom","width":mm(100.),"height":mm(100.),"dpi":144,
        "margins":{"top":mm(10.),"bottom":mm(10.),"left":mm(10.),"right":mm(10.)}});
    config["layout"] = json!({"layoutType":"single"});
    let mut engine = Engine::new();
    engine
        .register_font("EB Garamond", &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..])
        .unwrap();
    engine
        .register_font("Open Sans", &include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf")[..])
        .unwrap();
    let manifest = json!({"version":1,"id":"icons","name":"Icons","locale":"en",
        "configVersion":postext_engine::CONFIG_VERSION,"markdown":"one.md","config":config,"resources":[
            {"id":"ring","typeId":"figure","kind":"svg","createdAt":1,"svg":{"fileId":"ring.svg","width":24,"height":24}},
            {"id":"sign","typeId":"figure","kind":"svg","createdAt":1,"svg":{"fileId":"sign.svg","width":60,"height":20},
                "caption":"A :icon[ring]{resource=ring color=#aa3300} and :icon[ring]{resource=ring} too."},
            {"id":"disc","typeId":"figure","kind":"bitmap","createdAt":1,
                "bitmap":{"fileId":"disc.png","format":"png","width":8,"height":8}}]});
    let files = [
        ("ring.svg".into(), RING.as_bytes().into()),
        ("sign.svg".into(), RING.replace("24", "20").into_bytes().into()),
        ("disc.png".into(), DISC.into()),
    ]
    .into();
    let doc = OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], files).unwrap();
    engine.compose(&doc).unwrap()
}
fn boxed(label: Value, icon: Value) -> Snapshot {
    view(
        ":::callout{type=\"x\" label=\"Hive\"}\nBees fly over the garden.\n:::\n",
        json!({"calloutStyles":[{"id":"x","label":label,"icon":icon}]}),
    )
}
fn tab(icon: Value) -> Value {
    json!({"position":"top-left","offset":{"value":14,"unit":"pt"},"icon":icon,"color":{"hex":"#ffffff"},
        "background":{"hex":"#223388"},"rule":{"enabled":true,"width":{"value":2,"unit":"px"}}})
}
#[cfg(all(feature = "pdf", feature = "raster"))]
fn file(view: &Snapshot, format: Format) -> String {
    String::from_utf8_lossy(&view.export(format).unwrap().bytes).into_owned()
}
fn part(view: &Snapshot, format: Format, name: &str) -> Vec<Vec<u8>> {
    let files = postext_compress::unzip(&view.export(format).unwrap().bytes, 16 << 20).unwrap().into_iter();
    files.filter(|f| String::from_utf8_lossy(&f.name).contains(name)).map(|f| f.data).collect()
}

#[test]
fn an_icon_inside_widens_the_tab_and_one_beside_moves_the_rule() {
    let lay = |icon: Value| {
        let view = boxed(tab(icon), Value::Null);
        let callout = view.page(0).unwrap().fragments.iter().find_map(|f| f.callout.clone()).unwrap();
        let tab = callout.label.clone().unwrap();
        let mark = callout.art.as_ref().map(|a| a.elements[0].bounds);
        (tab.bounds, tab.line.advance_bounds(), tab.rule.unwrap().0, mark)
    };
    let (bounds, words, rule, _) = lay(json!({}));
    assert_eq!(rule.x, bounds.right());
    let (inside, moved, _, mark) = lay(json!({"resourceId":"ring","placement":"inside"}));
    let mark = mark.unwrap();
    assert!((inside.width - bounds.width - (moved.x - words.x)).abs() < 1e-6 && moved.x > words.x);
    assert!((mark.x - words.x).abs() < 1e-6 && mark.right() < moved.x);
    assert!((mark.center().y - inside.center().y).abs() < 1e-6);
    let (beside, same, after, mark) = lay(json!({"kind":"shape"}));
    let mark = mark.unwrap();
    assert_eq!((beside, same.x), (bounds, words.x));
    assert!(mark.x > bounds.right() && (after.x - mark.right()).abs() < 1e-6);
}

#[test]
#[cfg(all(feature = "pdf", feature = "raster"))]
fn a_drawing_takes_its_one_color_in_every_output() {
    let view = boxed(tab(json!({"resourceId":"ring","tint":{"hex":"#aa3300"}})), Value::Null);
    let elements = |v: &Snapshot| {
        let c = v.page(0).unwrap().fragments.iter().find_map(|f| f.callout.clone()).unwrap();
        c.art.as_ref().unwrap().elements.to_vec()
    };
    let HeadingContent::Image(img) = &elements(&view)[0].content else { panic!() };
    assert_eq!(img.tint.unwrap().css_hex(), "#aa3300");
    let words = boxed(tab(json!({"resourceId":"ring","tint":true,"color":{"hex":"#00ff00"}})), Value::Null);
    let HeadingContent::Image(img) = &elements(&words)[0].content else { panic!() };
    assert_eq!(img.tint.unwrap().css_hex(), "#ffffff");

    let pdf = file(&view, Format::Pdf);
    assert!(!pdf.contains("/SMask") && !pdf.contains("/ImageMask"));
    let svgs = part(&view, Format::DocxFacsimile, ".svg");
    assert!(!svgs.is_empty());
    for svg in svgs.iter().map(|s| String::from_utf8_lossy(s)) {
        assert!(svg.contains("#aa3300") && !svg.contains("#ffcc00"), "{svg}");
    }
}

#[test]
#[cfg(all(feature = "pdf", feature = "raster"))]
fn a_bitmap_is_a_stencil_in_print() {
    let icon = json!({"kind":"resource","resourceId":"disc","color":{"hex":"#0000ff"},"tint":true});
    let view = boxed(Value::Null, icon);
    assert!(file(&view, Format::Pdf).contains("/ImageMask true"));
    let png = &part(&view, Format::DocxFacsimile, ".png")[0];
    assert_ne!(png.as_slice(), DISC);
}

#[test]
fn a_symbol_in_a_caption_takes_the_color_it_names() {
    let view = view("See :ref{#sign}.\n\n::resource{id=\"sign\"}", json!({}));
    let images = part(&view, Format::Epub, ".svg");
    let tinted = images.iter().filter(|s| String::from_utf8_lossy(s).contains("#aa3300")).count();
    // The figure, the symbol in its own colors and the one in red.
    assert_eq!((images.len(), tinted), (3, 1));
}
