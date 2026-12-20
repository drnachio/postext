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

#[test]
fn matching_keeps_registration_order_slant_and_weight_precedence() {
    let mut fonts = FontLibrary::new();
    let data: Arc<[u8]> = LATIN.into();
    for i in 0..53 {
        fonts.register(format!("Other {i}"), data.clone()).unwrap();
    }
    for (family, weight, italic, bytes) in [
        ("Essay", 600, false, LATIN),
        ("ESSAY", 400, false, LATIN),
        ("Essay", 600, false, HEAVY),
        ("EsSaY", 200, true, LATIN),
        ("Essay", 800, true, HEAVY),
        ("Árbol", 500, false, LATIN),
    ] {
        fonts.register(FontDescriptor::new(family).style(weight, italic), bytes).unwrap();
    }
    for family in ["Essay", " ESSAY ", "\"eSSay\"", "\u{2002}'essay' ", "Other 52", "missing", "Árbol", "árbol"] {
        for weight in [0, 1, 199, 200, 300, 399, 400, 500, 599, 600, 700, 800, 900, 1000, u16::MAX] {
            for italic in [true, false] {
                let expected = fonts
                    .iter()
                    .filter(|(_, face)| {
                        face.descriptor().family.eq_ignore_ascii_case(family.trim().trim_matches(['\'', '"']))
                    })
                    .min_by_key(|(_, face)| {
                        let d = face.descriptor();
                        (d.italic != italic, d.weight.abs_diff(weight))
                    })
                    .map(|(id, _)| id);
                assert_eq!(fonts.select(family, weight, italic), expected, "{family} {weight} {italic}");
            }
        }
    }
}

#[test]
fn repeated_fallback_names_leave_room_for_the_last_distinct_script() {
    use postext_engine::{Composer, Styles};
    let mut fonts = FontLibrary::new();
    for family in ["West", "Extra", "Latin", "Ignored"] {
        fonts.register(family, LATIN).unwrap();
    }
    let east = fonts.register("East", JAPANESE).unwrap();
    let other = fonts.register("Also East", JAPANESE).unwrap();
    let mut style = (*Styles::for_document(&Document::markdown("text")).unwrap().body).clone();
    style.text.family = "West".into();
    style.text.fallback =
        ["west", "Missing", "Extra", "'EXTRA'", "Latin", "West", "East", "Also East"].map(Arc::from).into();
    let mut worker = Composer::new(fonts);
    let p = worker.plain("A 日本語", &style, 1000.).unwrap();
    assert!(!p.substituted);
    assert!(p.lines[0].runs.iter().any(|r| r.font == east));
    assert!(!p.lines[0].runs.iter().any(|r| r.font == other));
    style.text.family = "Missing".into();
    assert!(worker.plain("A 日本語", &style, 1000.).unwrap().substituted);
}

#[test]
fn supplementary_words_keep_the_registered_fallback_and_scalar_clusters() {
    use postext_engine::{Composer, Styles};
    let mut fonts = FontLibrary::new();
    let first = fonts.register("Latin", LATIN).unwrap();
    let second = fonts
        .register(
            "Books",
            &include_bytes!(
                "../../../../packages/postext-pdf/src/__tests__/fixtures/color/noto-emoji-colrv1-subset.ttf"
            )[..],
        )
        .unwrap();
    assert!(!fonts.get(first).unwrap().covers('📚'));
    assert!(fonts.get(second).unwrap().covers('📚'));
    let mut style = (*Styles::for_document(&Document::markdown("text")).unwrap().body).clone();
    style.text.family = "Latin".into();
    style.text.fallback = [Arc::from("Books")].into();
    let mut worker = Composer::new(fonts);
    for text in ["A 📚 guide", "A guide📚book", "A 📚📚 book"] {
        let p = worker.plain(text, &style, 1000.).unwrap();
        assert_eq!(p.lines.len(), 1);
        let line = &p.lines[0];
        assert_eq!(line.text.as_ref(), text);
        assert_eq!(line.missing_glyphs(), 0);
        let marks = line
            .runs
            .iter()
            .filter(|r| r.font == second)
            .flat_map(|r| line.run_glyphs(r).unwrap())
            .map(|g| g.source_start..g.source_end)
            .collect::<Vec<_>>();
        let expected = text
            .match_indices('📚')
            .map(|(i, _)| {
                let at = text[..i].encode_utf16().count() as u32;
                at..at + 2
            })
            .collect::<Vec<_>>();
        assert_eq!(marks, expected);
    }
}
