//! Variable faces follow the weight and the size of each text, and
//! `fontVariations` names families at an instance and axis values.
use postext_engine::{CONFIG_VERSION, Document, Engine, FontDescriptor, Snapshot};
use serde_json::{Value, json};

const FLEX: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf");
const TEXT: &str = "some guns in a **mist** on *Mars*, 12.5 bears";

fn compose(body: Value, text: &str) -> Snapshot {
    let mut config = json!({"configVersion":CONFIG_VERSION,"page":{"dpi":96},"layout":{"layoutType":"single"},
        "headings":{"fontFamily":"Flex"},
        "fontVariations":[
            {"name":"Narrow","family":"Flex","axes":{"wdth":25,"wght":1000}},
            {"name":"Slanted","family":"Flex","instance":"Italic","axes":{"GRAD":999}}],
        "bodyText":{"fontFamily":"Flex","fontSize":{"value":14,"unit":"px"},"textAlign":"left"}});
    for (key, value) in body.as_object().unwrap() {
        config["bodyText"][key] = value.clone();
    }
    let mut engine = Engine::new();
    let mut face = FontDescriptor::new("Flex");
    face.redistributable = true;
    engine.register_font(face, FLEX).unwrap();
    engine.compose(&Document::markdown(text).with_config(config).unwrap()).unwrap()
}

fn width(v: &Snapshot) -> f64 {
    v.page(0).unwrap().fragments[0].lines[0].line.advance
}

/// The axes of the faces of a line, in the order of its runs.
fn axes(v: &Snapshot) -> Vec<Vec<(String, f32)>> {
    let line = &v.page(0).unwrap().fragments[0].lines[0].line;
    let mut out = vec![];
    for run in line.runs.iter().filter(|r| !r.space) {
        let face = v.fonts().get(run.font).unwrap().descriptor();
        let list = face.axes.iter().map(|(t, v)| (String::from_utf8_lossy(t).into_owned(), *v)).collect();
        if out.last() != Some(&list) {
            out.push(list);
        }
    }
    out
}

#[test]
fn a_face_is_set_at_the_weight_and_the_size_of_the_text() {
    let set = |list: &[(&str, f32)]| list.iter().map(|(t, v)| (t.to_string(), *v)).collect::<Vec<_>>();
    // The ordinary weight and size are those of the file.
    assert_eq!(axes(&compose(json!({}), TEXT))[..2], [set(&[]), set(&[("wght", 700.)])]);
    let small = axes(&compose(json!({"fontSize":{"value":9,"unit":"px"},"fontWeight":300}), TEXT));
    assert_eq!(small[0], set(&[("opsz", 9.), ("wght", 300.)]));
    // Sizes past the end of the axis have its last instance.
    let tiny = axes(&compose(json!({"fontSize":{"value":5,"unit":"px"}}), TEXT));
    assert_eq!(tiny[0], set(&[("opsz", 8.)]));
    let light = width(&compose(json!({"fontWeight":100}), "some guns"));
    let heavy = width(&compose(json!({"fontWeight":900}), "some guns"));
    assert!(heavy > light * 1.05, "{light} {heavy}");
}

#[test]
fn named_variations_keep_their_axes_and_figures() {
    let narrow = compose(json!({"fontFamily":"narrow","figureStyle":"tabular"}), TEXT);
    let first = &axes(&narrow)[0];
    assert!(first.contains(&("wdth".into(), 25.)) && first.contains(&("wght".into(), 1000.)), "{first:?}");
    let tree = narrow.document_tree();
    let font = tree["pages"][0]["columns"][0]["blocks"][0]["fontString"].as_str().unwrap();
    assert_eq!(font, "400 14px \"Flex@tnum+wdth=25+wght=1000\"");
    // The instance gives its axes, and a value out of range stays at the end.
    let slanted = &axes(&compose(json!({"fontFamily":"'Slanted', serif"}), TEXT))[0];
    assert!(slanted.contains(&("slnt".into(), -10.)) && slanted.contains(&("GRAD".into(), 150.)), "{slanted:?}");
}

#[test]
fn instances_have_the_same_identifiers_in_every_order() {
    let ids = |text: &str| {
        let v = compose(json!({}), text);
        let mut out: Vec<_> = v.fonts().instances().map(|(id, f)| (id, f.descriptor().weight)).collect();
        out.dedup();
        out
    };
    assert_eq!(ids("**some** guns\n\n# Mars"), ids("# Mars\n\n**some** guns"));
}

#[test]
fn a_css_list_is_set_in_its_first_family() {
    let list = compose(json!({"fontFamily":"\"Flex\", 'Open Sans', serif"}), TEXT);
    assert_eq!(width(&list), width(&compose(json!({}), TEXT)));
    assert!(list.diagnostics().iter().all(|d| d.code != "font-substituted"));
}

#[cfg(feature = "publication")]
#[test]
fn readers_share_one_file_and_set_its_axes() {
    use postext_engine::{ExportOptions, Format};
    let v = compose(json!({"fontFamily":"Narrow"}), &format!("# Mars\n\n{TEXT}"));
    let options = ExportOptions { embed_fonts: true, ..Default::default() };
    let html = v.export_with(Format::HtmlReflowable, &options, &Default::default(), |_| {}).unwrap();
    let html = String::from_utf8(html.bytes.to_vec()).unwrap();
    assert_eq!(html.matches("@font-face").count(), 1, "one file");
    assert!(html.contains("font-family:\"Flex\";font-weight:100 1000;"));
    assert!(html.contains("font-variation-settings:\"wdth\" 25,\"wght\" 1000;"));
    assert!(html.contains("font-variation-settings:normal;"), "titles have the family without axes");
}

#[cfg(feature = "pdf-variations")]
#[test]
fn a_pdf_has_each_instance() {
    use postext_engine::Format;
    let v = compose(json!({}), TEXT);
    let pdf = v.export(Format::Pdf).unwrap();
    let text = String::from_utf8_lossy(&pdf.bytes);
    assert!(text.matches("/Subtype /Type0 ").count() >= 2);
    assert_eq!(pdf.bytes, compose(json!({}), TEXT).export(Format::Pdf).unwrap().bytes);
}

/// Word and InDesign know a face by its family and a style. Neither knows
/// the names that this engine gives to the instances of a variable font.
#[cfg(feature = "publication")]
#[test]
fn editable_files_name_the_family_and_the_style() {
    use postext_engine::Format;
    let v = compose(json!({"fontFamily":"Narrow"}), &format!("# Mars\n\n{TEXT}"));
    let text = |format| -> String {
        let file = v.export(format).unwrap();
        let parts = postext_compress::unzip(&file.bytes, 16 << 20).unwrap();
        parts.iter().filter(|f| f.name.ends_with(b".xml")).map(|f| String::from_utf8_lossy(&f.data)).collect()
    };
    let (indesign, word) = (text(Format::Idml), text(Format::Docx));
    // A bold title, and a body at the last weight of the file.
    assert_eq!(styles(&indesign)[..2], ["Bold", "ExtraBlack"]);
    assert!(word.contains("w:ascii=\"Flex\"") && !word.contains("@wdth") && !indesign.contains("@wdth"));
}

#[cfg(feature = "publication")]
fn styles(text: &str) -> Vec<&str> {
    text.split("FontStyle=\"").skip(1).filter_map(|s| s.split('"').next()).collect()
}

#[test]
fn the_canvas_knows_which_families_follow_the_size_in_css_pixels() {
    let mut engine = Engine::new();
    engine.register_font("Flex", FLEX).unwrap();
    let compose = |dpi| {
        let config = json!({
            "page":{"dpi":dpi},
            "fontVariations":[
                {"name":"Book","family":"Flex","axes":{"opsz":12}},
                {"name":"Narrow","family":"Flex","axes":{"wdth":75}}
            ],
            "bodyText":{"fontFamily":"Flex","fontSize":{"value":40,"unit":"pt"}},
            "headings":{"fontFamily":"Narrow"}
        });
        engine.compose(&Document::markdown("Hamburgefonts\n\n# Hamburgefonts").with_config(config).unwrap()).unwrap()
    };
    let v = compose(300);
    assert_eq!(v.document_tree()["opticalFonts"], json!(["Flex", "Flex@wdth=75"]));
    assert!(axes(&v).iter().flatten().any(|(tag, size)| tag == "opsz" && (*size - 53.3).abs() < 0.001));
    assert!(compose(96).document_tree().get("opticalFonts").is_none());
}

#[cfg(feature = "publication")]
#[test]
fn idml_reports_only_the_axes_that_the_named_style_cannot_represent() {
    use postext_engine::Format;
    let export = |family: &str, text: &str| compose(json!({"fontFamily":family}), text).export(Format::Idml).unwrap();
    let narrow = export("Narrow", "some guns in a mist\n\nsome more");
    let lost = narrow.diagnostics.iter().filter(|d| d.code == "idml.font.instance").collect::<Vec<_>>();
    assert_eq!(lost.len(), 1, "{:?}", narrow.diagnostics);
    let at = &lost[0].details.as_ref().unwrap();
    assert_eq!(at["family"], "Roboto Flex");
    assert_eq!(at["style"], "ExtraBlack");
    assert_eq!(at["axes"], json!([{"tag":"wdth","requested":25.0,"exported":100.0}]));
    let exact = export("Flex", "some guns in a **mist**");
    assert!(!exact.diagnostics.iter().any(|d| d.code == "idml.font.instance"));
    let parts = postext_compress::unzip(&exact.bytes, 16 << 20).unwrap();
    let stories = parts
        .iter()
        .filter(|f| f.name.starts_with(b"Stories/"))
        .map(|f| String::from_utf8_lossy(&f.data))
        .collect::<String>();
    assert!(stories.contains("FontStyle=\"Bold\""), "{stories}");
    assert!(!stories.contains("Flex@"));
}
