use postext_engine::{Document, Error, FontDescriptor, FontLibrary, RunDirection, ShapeOptions, Typesetter};
use serde_json::{Value, json};
use std::sync::Arc;

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const HEAVY: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf");
const ARABIC: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const VARIABLE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/variable/roboto-flex-subset.ttf");
const JAPANESE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");

#[test]
fn shared_data_keeps_snapshot_and_worker_identity() {
    let mut fonts = FontLibrary::new();
    let data: Arc<[u8]> = LATIN.into();
    let regular = fonts.register("Garamond", data.clone()).unwrap();
    let previous = fonts.clone();
    let bold = fonts.register(FontDescriptor::new("Garamond").style(700, false), HEAVY).unwrap();
    assert_eq!(previous.len(), 1);
    assert_eq!(fonts.len(), 2);
    assert_eq!(fonts.select("garamond", 600, false), Some(bold));
    assert_eq!(fonts.select("garamond", 400, false), Some(regular));
    assert!(Arc::ptr_eq(previous.get(regular).unwrap().bytes(), &data));
    assert_eq!(fonts.register("Garamond", data.clone()).unwrap(), regular);
    assert!(fonts.get(regular).unwrap().covers('x'));
    assert!(!fonts.get(regular).unwrap().covers('宇'));
    assert!(previous.get(bold).is_none());
    let mut worker = Typesetter::new(previous);
    assert!(worker.has_glyph(regular, 'A').unwrap());
    assert!(worker.has_glyph(bold, 'A').is_err());
    worker.clear_cache();
    assert!(worker.has_glyph(regular, 'A').unwrap());
}

#[test]
fn integer_glyphs_match_both_published_kernels() {
    let mut worker = Typesetter::default();
    let font = worker.register_font("EB Garamond", LATIN).unwrap();
    for reference in [
        include_str!("../../../migration/baseline/boundary-wasm.json"),
        include_str!("../../../migration/baseline/boundary-native.json"),
    ] {
        let data: Value = serde_json::from_str(reference).unwrap();
        let text = data["text"].as_str().unwrap();
        let shaped = worker.shape(font, text, &ShapeOptions::default()).unwrap();
        let actual: Vec<_> = shaped
            .iter()
            .map(|g| {
                json!({
                    "gid":g.id,"cluster":g.cluster,"xAdvance":g.x_advance,"yAdvance":g.y_advance,
                    "xOffset":g.x_offset,"yOffset":g.y_offset
                })
            })
            .collect();
        assert_eq!(data["glyphs"], json!(actual));
        let options = ShapeOptions { features: vec![(*b"liga", 0)], ..Default::default() };
        assert!(worker.shape(font, text, &options).unwrap().len() > shaped.len());
    }
}

#[test]
fn vertical_and_rtl_runs_have_real_font_clusters() {
    let mut t = Typesetter::default();
    let ar = t.register_font("Amiri", ARABIC).unwrap();
    let ja = t.register_font("Japanese", JAPANESE).unwrap();
    let rtl = ShapeOptions { language: "ar".into(), direction: RunDirection::RightToLeft, ..Default::default() };
    let run = t.shape(ar, "السلام", &rtl).unwrap();
    assert!(run.iter().any(|g| g.id != 0));
    assert!(run.windows(2).all(|p| p[0].cluster >= p[1].cluster));
    let ttb = ShapeOptions { direction: RunDirection::TopToBottom, language: "ja".into(), ..Default::default() };
    let vertical = t.shape(ja, "。、日本語", &ttb).unwrap();
    assert!(vertical.iter().any(|g| g.id != 0 && g.y_advance < 0));
    assert_ne!(vertical, t.shape(ja, "。、日本語", &ShapeOptions::default()).unwrap());
}

#[test]
fn woff2_faces_round_trip_without_a_host() {
    let book = Document::from_bundle(include_bytes!("../../../../docs/examples/open-bundle/lantern.postext")).unwrap();
    let mut library = FontLibrary::new();
    for f in book.fonts() {
        let id = library
            .register(FontDescriptor::new(f.family.as_str()).style(f.weight, f.italic), book.file(&f.file).unwrap())
            .unwrap();
        let face = library.get(id).unwrap();
        assert!(face.metrics().glyphs > 0);
        assert!(face.open().is_ok());
        assert!(!face.bytes().starts_with(b"wOF2"));
    }
    assert!(library.len() >= 3);
}

#[test]
fn malformed_fonts_and_variable_instances_are_isolated() {
    let mut t = Typesetter::default();
    for bad in [&[][..], b"wOF2", b"ttcf000000"] {
        assert!(matches!(t.register_font("bad", bad), Err(Error::InvalidFont(_))));
    }
    assert!(t.register_font(FontDescriptor::new("G").axis(*b"wght", 700.), LATIN).is_err());
    assert!(t.register_font(FontDescriptor::new("VF").axis(*b"wght", f32::NAN), VARIABLE).is_err());
    assert!(t.fonts().is_empty());
    let thin = t.register_font(FontDescriptor::new("VF").axis(*b"wght", 100.), VARIABLE).unwrap();
    let heavy = t.register_font(FontDescriptor::new("VF").axis(*b"wght", 900.), VARIABLE).unwrap();
    assert_ne!(thin, heavy);
    let initial = t.shape(thin, "AVATAR", &ShapeOptions::default()).unwrap();
    let _ = t.shape(heavy, "AVATAR", &ShapeOptions::default()).unwrap();
    assert_eq!(initial, t.shape(thin, "AVATAR", &ShapeOptions::default()).unwrap());
}

#[test]
#[cfg(feature = "bundled-fonts")]
fn register_faces_without_guessing_from_file_names() {
    use postext_engine::{FontDescriptor, FontLibrary};
    for (_, face) in FontLibrary::bundled().unwrap().iter() {
        let read = FontDescriptor::inspect(face.bytes().clone(), 0).unwrap();
        let expected = face.descriptor();
        assert_eq!(read.family, expected.family);
        assert_eq!(read.weight, expected.weight);
        assert_eq!(read.italic, expected.italic);
        assert!(!read.redistributable);
        assert!(FontDescriptor::inspect(face.bytes().clone(), 1).is_err());
    }
    assert!(FontDescriptor::inspect(&b"bad"[..], 0).is_err());
}

#[test]
#[cfg(feature = "bundled-fonts")]
fn fallback_libraries_only_add_complete_missing_families() {
    use postext_engine::{FontDescriptor, FontLibrary};
    let defaults = FontLibrary::bundled().unwrap();
    let mut app = FontLibrary::new();
    let bytes = defaults.iter().next().unwrap().1.bytes().clone();
    let primary = app.register(FontDescriptor::new("eb GARAmond").style(350, false), bytes).unwrap();
    app.add_fallbacks(&defaults);
    app.add_fallbacks(&defaults);
    assert_eq!(app.len(), 6);
    assert_eq!(app.select("EB Garamond", 700, true), Some(primary));
    assert!(app.select("Open Sans", 700, true).is_some());
    assert_eq!(defaults.len(), 9);
}

#[test]
fn concurrent_workers_share_the_registration_but_keep_their_own_plans() {
    let mut library = FontLibrary::new();
    let bytes: Arc<[u8]> = LATIN.into();
    let weak = Arc::downgrade(&bytes);
    let id = library.register("Latin", bytes).unwrap();
    let ready = Arc::new(std::sync::Barrier::new(4));
    let handles: Vec<_> = (0..4)
        .map(|i| {
            let mut t = Typesetter::new(library.clone());
            let ready = ready.clone();
            std::thread::spawn(move || {
                ready.wait();
                let text = "office affine AVATAR";
                let options = ShapeOptions { features: vec![(*b"liga", i % 2)], ..Default::default() };
                let run = t.shape(id, text, &options).unwrap();
                t.clear_cache();
                assert_eq!(run, t.shape(id, text, &options).unwrap());
                run
            })
        })
        .collect();
    drop(library);
    let runs: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert_eq!(runs[0], runs[2]);
    assert_eq!(runs[1], runs[3]);
    assert!(runs[0].len() > runs[1].len());
    assert!(weak.upgrade().is_none());
}

#[test]
fn the_vertical_axis_uses_the_cjk_ink_in_the_resolved_face() {
    // hb-shape --show-extents for 中 gives top 840, height -919
    // and 1000 units per em in this subset. Halfway rounds up.
    let mut fonts = FontLibrary::new();
    let sans = fonts
        .register(
            "Sans",
            include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-sans-sc-language.ttf")
                .as_slice(),
        )
        .unwrap();
    let latin = fonts.register("Garamond", LATIN).unwrap();
    assert_eq!(fonts.get(sans).unwrap().central_baseline(), 0.381);
    assert_eq!(fonts.get(latin).unwrap().central_baseline(), 0.38);
}
