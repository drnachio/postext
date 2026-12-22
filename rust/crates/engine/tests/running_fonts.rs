//! Running text uses the same in-process registry as the body (#2534).
use postext_engine::{
    Document, Edit, Engine, Error, FontDescriptor, FontFallback, Snapshot,
    quality::RunningFontProblem as Problem,
    vdt::{Decoration, DecorationSource},
};
use serde_json::{Value, json};

const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf");
const ARABIC: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/bidi/IBMPlexSansArabic-Regular.ttf");

fn engine() -> Engine {
    let mut engine = Engine::new();
    for weight in [400, 600, 700] {
        engine.register_font(FontDescriptor::new("Open Sans").style(weight, false), LATIN).unwrap();
    }
    for weight in [400, 700] {
        engine.register_font(FontDescriptor::new("Wide").style(weight, false), ARABIC).unwrap();
    }
    engine
}

fn settings(locale: &str) -> Value {
    json!({"locale":locale,"layout":{"layoutType":"single"},
          "bodyText":{"fontFamily":"Wide","hyphenation":{"enabled":false}},
          "headings":{"fontFamily":"Wide"}})
}

fn slot(family: &str, content: &str) -> Value {
    json!({"elements":[{"kind":"text","id":"title","content":content,"fontFamily":family,"fontWeight":600}]})
}

fn sample(config: Value, text: &str) -> Document {
    Document::markdown(text).with_config(config).unwrap()
}

fn face(doc: &Snapshot, index: usize, header: bool) -> (&str, u16) {
    let page = doc.page(index).unwrap();
    let line = page
        .decorations
        .iter()
        .zip(page.decoration_sources.iter())
        .find_map(|(d, s)| {
            let Decoration::Text(t) = d else { return None };
            (matches!(s, DecorationSource::Header(_)) == header).then_some(&t.line)
        })
        .unwrap();
    assert_eq!(line.missing_glyphs(), 0);
    let r = &line.runs[0];
    let d = doc.fonts().get(r.font).unwrap().descriptor();
    (d.family.as_ref(), d.weight)
}

#[test]
fn factory_uses_language_and_actual_string_before_measuring() {
    let mut engine = engine();
    engine.set_font_fallback(FontFallback::Declared);
    engine.options_mut().strict_fonts = true;
    for (locale, title, heading, footer) in [
        ("en", "Book", ("Open Sans", 600), ("Open Sans", 600)),
        ("en", "درس", ("Wide", 700), ("Open Sans", 600)),
        ("ko", "Book", ("Wide", 700), ("Wide", 700)),
    ] {
        let text = format!("# {title}\n\nOne.\n\n:::pagebreak\n\nTwo.");
        let doc = engine.compose(&sample(settings(locale), &text)).unwrap();
        assert_eq!(face(&doc, 1, true), heading);
        assert_eq!(face(&doc, 1, false), footer);
        assert_eq!(doc.running_font_issues().count(), 0);
    }
    let mut cfg = settings("en");
    cfg["headings"]["fontFamily"] = "Open Sans".into();
    let doc = engine.compose(&sample(cfg, "---\ntitle: درس\n---\n\n# Book\n\nOne.")).unwrap();
    assert_eq!(face(&doc, 0, true), ("Wide", 400));
}

#[test]
fn printed_overrides_preserve_the_request_and_first_physical_page() {
    let mut cfg = settings("en");
    cfg["header"] = slot("Open Sans", "درس درس");
    cfg["header"]["elements"][0]["parity"] = "even".into();
    let text = "One.\n\n:::pagebreak\n\nTwo.\n\n:::pagebreak\n\nThree.\n\n:::pagebreak\n\nFour.";
    let engine = engine();
    let book = sample(cfg, text);
    let mut session = engine.session(book.clone()).unwrap();
    let doc = session.compose().unwrap();
    let issues = doc.running_font_issues().collect::<Vec<_>>();
    assert_eq!(issues.len(), 1);
    let (page, issue) = issues[0];
    assert_eq!(page, 1);
    assert_eq!(issue.source, DecorationSource::Header(Some("title".into())));
    assert_eq!(issue.problem, Problem::Fallback);
    assert_eq!(issue.family.as_ref(), "Open Sans");
    assert_eq!(issue.missing_glyphs, 0);
    assert_eq!(doc.fonts().get(issue.resolved).unwrap().descriptor().family.as_ref(), "Wide");
    assert_eq!(issue.characters.len(), 3);
    for c in "درس".chars() {
        assert!(issue.characters.contains(&c));
    }
    assert_eq!(doc.pages().map(|p| p.running_font_issues.len()).collect::<Vec<_>>(), [0, 1, 0, 1]);
    let diagnostics = doc.diagnostics().iter().filter(|w| w.code == "glyphFallback").collect::<Vec<_>>();
    assert_eq!(diagnostics.len(), 1);
    assert_eq!(diagnostics[0].page, Some(1));
    assert!(diagnostics[0].source.is_none());
    let edit = session.edit(Edit::new(&doc, 0, 0..1, "o")).unwrap();
    let clean = engine.compose(&book.replace(0, 0..1, "o").unwrap()).unwrap();
    assert!(edit.snapshot.pages().eq(clean.pages()));
    assert_eq!(edit.snapshot.diagnostics(), clean.diagnostics());
}

#[test]
fn zeros_survive_non_bmp_offsets_and_block_strict_publication() {
    let mut cfg = settings("en");
    cfg["footer"] = slot("Open Sans", "A🦭B🦭C");
    let book = sample(cfg.clone(), "Body.");
    let mut engine = engine();
    engine.set_font_fallback(FontFallback::Declared);
    let doc = engine.compose(&book).unwrap();
    let (page, issue) = doc.running_font_issues().next().unwrap();
    assert_eq!((page, issue.problem, issue.missing_glyphs), (0, Problem::Missing, 2));
    assert_eq!(&*issue.characters, &['🦭']);
    assert!(doc.diagnostics().iter().any(|w| w.code == "missing-glyphs" && w.page == Some(0)));
    engine.options_mut().strict_fonts = true;
    assert!(matches!(engine.compose(&book), Err(Error::MissingFont(_))));
    cfg["footer"]["elements"][0]["parity"] = "even".into();
    assert_eq!(engine.compose(&sample(cfg, "Body.")).unwrap().running_font_issues().count(), 0);
}

#[test]
fn face_resolution_is_distinct_from_missing_glyphs() {
    let mut cfg = settings("en");
    cfg["header"] = slot("Wide", "Title");
    cfg["footer"] = slot("Unavailable", "1");
    let mut engine = engine();
    let book = sample(cfg, "Body.");
    let doc = engine.compose(&book).unwrap();
    let found = doc.running_font_issues().map(|(_, i)| i.problem).collect::<Vec<_>>();
    assert_eq!(found, [Problem::Face, Problem::Family]);
    assert!(doc.diagnostics().iter().any(|w| w.code == "running-font"));
    assert!(!doc.diagnostics().iter().any(|w| w.code == "missing-glyphs"));
    engine.options_mut().strict_fonts = true;
    assert!(matches!(engine.compose(&book), Err(Error::MissingFont(_))));
}

#[test]
fn korean_header_spaces_keep_their_shaped_advances_in_the_display_list() {
    use postext_engine::paint::Command;
    const KR: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-sans-kr-running.ttf");
    let mut engine = engine();
    engine.register_font(FontDescriptor::new("Noto Sans KR").style(700, false), KR).unwrap();
    for (mode, title, width, count) in [
        ("host", "첫 번째 장", 33.072, 6),
        ("document", "첫 번째 장", 33.072, 6),
        ("host", "첫\u{a0}번째\u{a0}장", 33.072, 6),
        ("document", "첫\u{a0}번째\u{a0}장", 33.920, 6),
        ("document", "AV To office", 44.592, 10),
    ] {
        let cfg = json!({
           "locale":"ko","bodyText":{"fontFamily":"Open Sans","shapingLanguage":mode},
           "header":{"elements":[{"kind":"text","id":"title","content":title,"fontFamily":"Noto Sans KR",
                "fontWeight":700,"fontSize":{"unit":"pt","value":8}}]},"footer":{"elements":[]}
        });
        let doc = engine.compose(&sample(cfg, "Text.")).unwrap();
        assert_eq!(doc.running_font_issues().count(), 0);
        let mut text = String::new();
        let mut advance = 0.;
        let mut glyphs = 0;
        for cmd in doc.display_list(0).unwrap().commands {
            if let Command::Glyphs(letters) = cmd
                && letters.face.descriptor().family.as_ref() == "Noto Sans KR"
            {
                text.push_str(letters.text);
                glyphs += letters.glyphs.len();
                advance += letters.glyphs.iter().map(|g| g.advance).sum::<f64>();
            }
        }
        let pt = advance * 72. / doc.styles().page.dpi;
        assert_eq!(text, title);
        assert_eq!(glyphs, count);
        assert!((pt - width).abs() < 1e-6, "{mode} {title} measured {pt} instead of {width}");
    }
}

#[test]
fn a_cell_can_charge_a_separate_advance_and_paint_the_contextual_glyph() {
    use postext_engine::{OpenOptions, ShapeOptions, Typesetter};
    use std::{collections::BTreeMap, sync::Arc};
    const KR: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-sans-kr-running.ttf");
    let mut engine = Engine::new();
    let font = FontDescriptor::new("Korean").style(700, false);
    engine.register_font(font.clone(), KR).unwrap();
    let mut worker = Typesetter::default();
    let face = worker.register_font(font, KR).unwrap();
    let mut shape = |tag: &str, text: &str| {
        let opts = ShapeOptions { language: tag.into(), ..Default::default() };
        worker.shape(face, text, &opts).unwrap().last().unwrap().id
    };
    let default = shape("en-US", "한지.");
    let local = shape("ko-KR", "한지.");
    assert_ne!(default, local);
    assert_eq!(local, shape("ko_kr", "한지."));
    assert_eq!(default, shape("ko", "."));
    for (locale, rule, mode, source, width, glyph) in [
        (None, None, "document", "한지.", 17.320, default),
        (None, Some("keep-all"), "document", "한지.", 17.320, default),
        (Some("ko_kr"), None, "document", "한지.", 17.328, local),
        (Some("ko"), Some("normal"), "document", "한지.", 17.320, local),
        (Some("ko"), None, "host", "한지.", 17.320, default),
        (None, None, "document", ":::paragraphs{lang=ko}\n한지.\n:::", 17.320, local),
        (None, Some("keep-all"), "document", ":::paragraphs{lang=ko}\n한지.\n:::", 17.328, local),
    ] {
        let mut cfg = json!({"header":{"elements":[]},"footer":{"elements":[]},
            "bodyText":{"fontFamily":"Korean","fontWeight":700,"shapingLanguage":mode}});
        if let Some(locale) = locale {
            cfg["locale"] = locale.into();
        }
        if let Some(rule) = rule {
            cfg["cjk"] = json!({"wordBreak":rule});
        }
        let m = json!({"version":2,"id":"kr","name":"Ink","locale":"ko","configVersion":29,
            "chapters":[{"file":"k.md","title":"한지"}],"config":cfg});
        let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
            ("preset.json".into(), Arc::from(serde_json::to_vec(&m).unwrap())),
            ("k.md".into(), Arc::from(source.as_bytes())),
        ]);
        let book = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
        let view = engine.compose(&book).unwrap();
        let line = &view.page(0).unwrap().fragments[0].lines[0].line;
        let pt = line.advance * 72. / view.styles().page.dpi;
        assert!((pt - width).abs() < 1e-6, "{locale:?} {rule:?} {mode} {source} {pt}");
        assert_eq!(line.glyphs.last().unwrap().id, glyph);
        assert_eq!(line.text.as_ref(), "한지.");
    }
}
