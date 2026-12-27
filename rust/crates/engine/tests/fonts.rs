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
fn publication_weights_cover_css_boundaries_slant_and_stable_duplicates() {
    use postext_engine::FontMatching;
    let mut fonts = FontLibrary::new();
    fonts.set_matching(FontMatching::Css);
    let add = |fonts: &mut FontLibrary, cut, italic, bytes: &'static [u8]| {
        fonts.register(FontDescriptor::new("Test").style(cut, italic), bytes).unwrap()
    };
    let normal = add(&mut fonts, 400, false, LATIN);
    let medium = add(&mut fonts, 500, false, LATIN);
    let bold = add(&mut fonts, 700, false, HEAVY);
    let light = add(&mut fonts, 200, false, LATIN);
    let slanted = add(&mut fonts, 900, true, HEAVY);
    let duplicate = add(&mut fonts, 700, false, LATIN);
    assert_ne!(bold, duplicate);
    for (weight, want) in [
        (0, light),
        (399, light),
        (400, normal),
        (401, medium),
        (450, medium),
        (500, medium),
        (501, bold),
        (600, bold),
        (700, bold),
        (u16::MAX, bold),
    ] {
        assert_eq!(fonts.select("Test", weight, false), Some(want), "{weight}");
        assert_eq!(fonts.select("Test", weight, true), Some(slanted), "{weight}");
    }
    let mut subset = FontLibrary::new();
    subset.set_matching(FontMatching::Css);
    let below = add(&mut subset, 300, true, LATIN);
    add(&mut subset, 510, true, HEAVY);
    assert_eq!(subset.select("Test", 500, false), Some(below));
    assert_eq!(subset.select("Test", 400, false), Some(below));
    assert_eq!(subset.select("Unknown", 400, false), None);
}

#[test]
fn publication_policy_survives_private_faces_and_an_edit_without_changing_previous_sessions() {
    use postext_engine::{Edit, Engine, FontMatching, OpenOptions, Snapshot};
    use std::collections::BTreeMap;
    let preset = json!({"name":"Private book","version":1,"id":"edition","locale":"en","markdown":"a.md",
        "config":{"header":{"elements":[]},"footer":{"elements":[]},
            "bodyText":{"fontFamily":"Book","fontWeight":600}},
        "fonts":[{"name":"Book","variants":[{"weight":500,"file":"medium.ttf"},{"weight":700,"file":"bold.ttf"}]}]});
    let provider = BTreeMap::from([
        ("preset.json".to_owned(), Arc::<[u8]>::from(preset.to_string().into_bytes())),
        ("a.md".to_owned(), Arc::from("Body text.".as_bytes())),
        ("medium.ttf".to_owned(), Arc::from(LATIN)),
        ("bold.ttf".to_owned(), Arc::from(HEAVY)),
    ]);
    let doc = OpenOptions::default().from_provider(Arc::new(provider)).unwrap();
    let mut engine = Engine::new();
    engine.register_font(FontDescriptor::new("Book").style(600, false), LATIN).unwrap();
    let mut old = engine.session(doc.clone()).unwrap();
    engine.set_font_matching(FontMatching::Css);
    let mut publication = engine.session(doc.clone()).unwrap();
    engine.set_font_matching(FontMatching::Nearest);
    let first = old.compose().unwrap();
    let print = publication.compose().unwrap();
    let selected = |view: &Snapshot| {
        let sub = view.face_substitutions().into_iter().next().unwrap();
        assert_eq!(sub.weight, 600);
        view.fonts().get(sub.resolved).unwrap().descriptor().weight
    };
    assert_eq!(selected(&first), 500);
    assert_eq!(selected(&print), 700);
    let edited = publication.edit(Edit::new(&print, 0, 0..1, "S")).unwrap();
    assert_eq!(selected(&edited.snapshot), 700);
    assert_eq!(selected(&first), 500);
    assert_eq!(selected(&engine.compose(&doc).unwrap()), 500);
    engine.set_font_matching(FontMatching::Css);
    let clean = engine.compose(&doc.replace(0, 0..1, "S").unwrap()).unwrap();
    assert!(edited.snapshot.pages().eq(clean.pages()));
    assert_eq!(edited.snapshot.diagnostics(), clean.diagnostics());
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

fn large_library() -> FontLibrary {
    let mut fonts = FontLibrary::new();
    for family in ["EB Garamond", "Latin 1", "Latin 2", "Latin 3", "Latin 4"] {
        fonts.register(family, LATIN).unwrap();
    }
    fonts
}

#[test]
fn seven_families_shape_together_after_the_inline_prefix_in_any_emphasis() {
    use postext_engine::{Composer, Styles, WritingMode};
    let mut fonts = large_library();
    macro_rules! font {
        ($name:literal,$file:literal) => {
            fonts
                .register(
                    $name,
                    &include_bytes!(concat!("../../../../packages/postext-pdf/src/__tests__/fixtures/", $file, ".ttf"))
                        [..],
                )
                .unwrap()
        };
    }
    let supplementary = [
        fonts.register("Arabic", ARABIC).unwrap(),
        font!("Hebrew", "bidi/IBMPlexSansHebrew-Regular"),
        font!("Indic", "indic/noto-serif-devanagari-subset"),
        font!("Thai", "thai/noto-serif-thai-subset"),
        fonts.register("Japanese", JAPANESE).unwrap(),
        font!("Books", "color/noto-emoji-colrv1-subset"),
    ];
    let mut style = (*Styles::for_document(&Document::markdown("text")).unwrap().body).clone();
    style.text.family = "EB Garamond".into();
    style.text.size = 24.;
    style.hyphenate = false;
    let mut worker = Composer::new(fonts.clone());
    let text = "One السلام שלום नमस्ते ทย あいう 📚";
    let p = worker.plain(text, &style, 265.).unwrap();
    for id in supplementary {
        assert!(p.lines.iter().flat_map(|l| l.runs.iter()).any(|run| run.font == id));
    }
    for (mode, source, family) in [
        (WritingMode::Horizontal, "السلام السلام السلام السلام", "Arabic"),
        (WritingMode::Horizontal, "שלום שלום שלום שלום", "Hebrew"),
        (WritingMode::VerticalRl, "あいう。あいう。あいう。", "Japanese"),
        (WritingMode::Horizontal, "A 📚 and another 📚", "Books"),
        (WritingMode::Horizontal, text, "Arabic"),
    ] {
        for (weight, italic) in [(400, false), (700, true)] {
            style.writing = mode;
            style.text.weight = weight;
            style.text.italic = italic;
            let mut first = style.clone();
            first.text.fallback = vec![Arc::from(family)].into();
            let late = worker.plain(source, &style, 110.).unwrap();
            let early = worker.plain(source, &first, 110.).unwrap();
            assert!(late.lines.iter().all(|l| l.missing_glyphs() == 0), "{source}");
            assert_eq!(late, early, "{source}");
        }
    }
}

#[test]
fn registration_and_requested_alias_order_invalidate_resolved_coverage() {
    use postext_engine::{Composer, Styles};
    let mut worker = Composer::new(large_library());
    let mut style = (*Styles::for_document(&Document::markdown("text")).unwrap().body).clone();
    style.text.family = "EB Garamond".into();
    let source = "السلام";
    let missing = worker.plain(source, &style, 500.).unwrap();
    assert!(missing.lines[0].missing_glyphs() > 0);
    let bytes: Arc<[u8]> = ARABIC.into();
    let one = worker.typesetter().register_font("Arabic", bytes.clone()).unwrap();
    let covered = worker.plain(source, &style, 500.).unwrap();
    assert!(covered.lines[0].runs.iter().all(|r| r.font == one));
    assert_eq!(covered.lines[0].missing_glyphs(), 0);
    let two = worker.typesetter().register_font("Alias", bytes).unwrap();
    let bold = worker.typesetter().register_font(FontDescriptor::new("ALIAS").style(700, false), ARABIC).unwrap();
    assert_eq!(covered, worker.plain(source, &style, 500.).unwrap());
    style.text.fallback = ["Missing", " 'aLIas' ", "Arabic"].map(Arc::from).into();
    let alias = worker.plain(source, &style, 500.).unwrap();
    assert!(alias.lines[0].runs.iter().all(|r| r.font == two));
    worker.clear_cache();
    assert_eq!(alias, worker.plain(source, &style, 500.).unwrap());
    style.text.weight = 600;
    // Arabic letters stand upright in a slanted text.
    style.text.italic = true;
    let emphatic = worker.plain(source, &style, 500.).unwrap();
    assert!(emphatic.lines[0].runs.iter().all(|r| r.font == bold));
    style.text.family = "Unknown".into();
    let remaining = worker.plain("A \u{0378} and السلام", &style, 500.).unwrap();
    assert!(remaining.substituted);
    assert_eq!(remaining.lines[0].missing_glyphs(), 1);
}

#[test]
fn edits_keep_late_glyphs_selections_and_original_marker_geometry() {
    use postext_engine::{Chapter, Edit, Engine, Position, Selection, Snapshot, vdt::LineRole};
    let mut fonts = large_library();
    let east = fonts.register("Japanese", JAPANESE).unwrap();
    let other = fonts.register("Arabic", ARABIC).unwrap();
    let books = fonts
        .register(
            "Books",
            &include_bytes!(
                "../../../../packages/postext-pdf/src/__tests__/fixtures/color/noto-emoji-colrv1-subset.ttf"
            )[..],
        )
        .unwrap();
    let e = Engine::with_fonts(fonts);
    let source = "- ABC 📚 あいう end";
    let config = json!({
        "layout":{"layoutType":"single"},
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","hyphenation":{"enabled":false}},
        "unorderedLists":{"bulletChar":"あ"}
    });
    let d = Document::book("Words", "en", vec![Chapter::new("one.md", "", source)], config).unwrap();
    let mut session = e.session(d).unwrap();
    let before = session.compose().unwrap();
    fn get(view: &Snapshot, role: LineRole) -> &postext_engine::PlacedLine {
        view.page(0).unwrap().fragments.iter().flat_map(|f| f.lines.iter()).find(|l| l.role == role).unwrap()
    }
    let marker = get(&before, LineRole::Marker);
    assert_eq!(marker.text(), "あ");
    assert_eq!(marker.line.runs[0].font, east);
    let start = source.find('あ').unwrap();
    let span = |n| Selection::new(Position::new(0, start), Position::new(0, start + n));
    let old = span("あいう".len());
    let update = session.edit(Edit::new(&before, 0, start..start + "あいう".len(), "السلام")).unwrap();
    let next = &update.snapshot;
    assert!(!update.damage.is_empty());
    let fresh = e.compose(session.document()).unwrap();
    assert_eq!(get(&fresh, LineRole::Body), get(next, LineRole::Body));
    assert_eq!(marker, get(next, LineRole::Marker));
    for (view, selection, content, id) in [(&before, old, "あいう", east), (next, span("السلام".len()), "السلام", other)]
    {
        let body = get(view, LineRole::Body);
        assert!(body.line.runs.iter().any(|r| r.font == id));
        assert!(body.line.runs.iter().any(|r| r.font == books));
        assert_eq!(body.line.missing_glyphs(), 0);
        let offset = view.document().chapter(0).unwrap().source.at_byte(start).unwrap();
        assert_eq!(offset.utf16, source[..start].encode_utf16().count());
        assert_eq!(view.selected_source(selection, "").unwrap(), content);
        let marks = view.highlights(&[selection]).unwrap();
        assert!(!marks.is_empty());
        assert!(marks.iter().all(|h| h.source.start.utf16 >= offset.utf16
            && h.source.end.utf16 <= offset.utf16 + content.encode_utf16().count()));
    }
}

#[test]
fn a_base_and_its_mark_must_use_the_same_face_in_the_solver_and_final_run() {
    use postext_engine::{Composer, Styles};
    let mut fonts = FontLibrary::new();
    for family in ["Primary", "Second", "Third", "Fourth"] {
        fonts.register(family, ARABIC).unwrap();
    }
    let latin = fonts.register("Complete", LATIN).unwrap();
    let mut worker = Composer::new(fonts);
    let mut style = (*Styles::for_document(&Document::markdown("text")).unwrap().body).clone();
    style.text.family = "Primary".into();
    let mut direct = style.clone();
    direct.text.family = "Complete".into();
    for base in ["A\u{0300}", "A\u{0300}\u{0301}", "A\u{0300}A\u{0300}", "A\u{0300}\u{0300}\u{0300}"] {
        let p = worker.plain(base, &style, 400.).unwrap();
        let other = worker.plain(base, &direct, 400.).unwrap();
        assert_eq!(p.lines[0].runs.len(), 1);
        assert_eq!(p.lines[0].runs[0].font, latin);
        assert_eq!(p.lines[0].missing_glyphs(), 0);
        assert_eq!(p.lines[0].natural, other.lines[0].natural, "{base}");
        assert_eq!(p.lines[0].glyphs, other.lines[0].glyphs, "{base}");
    }
}

#[test]
fn a_file_that_names_an_open_licence_may_be_handed_on() {
    use postext_engine::FontDescriptor;
    let named = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf").as_slice();
    assert!(FontDescriptor::new("Garamond").with_stated_licence(named).redistributable);
    // The same file without the words of its licence.
    let mut silent = named.to_vec();
    let utf16 = |s: &str| s.encode_utf16().flat_map(u16::to_be_bytes).collect::<Vec<u8>>();
    for words in ["scripts.sil.org/OFL", "openfontlicense.org", "SIL Open Font License"] {
        for words in [utf16(words), words.as_bytes().to_vec()] {
            let places: Vec<_> =
                (0..=silent.len() - words.len()).filter(|&i| silent[i..].starts_with(&words)).collect();
            places.into_iter().for_each(|i| silent[i + 1] = b'x');
        }
    }
    assert!(!FontDescriptor::new("Garamond").with_stated_licence(silent).redistributable);
    assert!(!FontDescriptor::new("Garamond").with_stated_licence(&b"bad"[..]).redistributable);
}

#[test]
#[cfg(feature = "publication")]
fn a_closed_family_is_left_out_of_every_file_or_set_in_its_fallback() {
    use postext_engine::{Document, Engine, FontDescriptor, Format};
    use serde_json::json;
    let data = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
    let mut engine = Engine::new();
    for family in ["Mine", "Open", "Open Sans"] {
        let mut face = FontDescriptor::new(family);
        face.redistributable = true;
        engine.register_font(face, &data[..]).unwrap();
    }
    for (family, fallback, code) in [("Mine", None, "font-withheld"), ("Lost", Some("Open"), "fontStandIn")] {
        let mut own = json!({"name": family, "variants": [], "redistributable": false});
        own["fallback"] = fallback.into();
        let config = json!({"bodyText": {"fontFamily": family}, "customFonts": [own]});
        let view = engine.compose(&Document::markdown("Water.").with_config(config).unwrap()).unwrap();
        let html = view.export(Format::HtmlReflowable).unwrap();
        let mut told = view.diagnostics().iter().chain(html.diagnostics.iter());
        assert!(told.any(|d| d.code == code), "{family}");
        assert!(!view.diagnostics().iter().any(|d| d.code == "missing-font"), "{family}");
        let text = String::from_utf8(html.bytes).unwrap();
        assert_eq!(text.contains(&format!("@font-face{{font-family:\"{family}\"")), fallback.is_some(), "{family}");
        let word = view.export(Format::Docx).unwrap().diagnostics;
        let code = if fallback.is_some() { "fontStoodIn" } else { "fontWithheld" };
        assert!(word.iter().any(|d| d.code == code), "{family} {word:?}");
    }
}
