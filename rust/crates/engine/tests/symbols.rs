//! The document chooses its cascade without changing other sessions.
//! All examples retain the same registered bytes, including aliases.
use postext_engine::{Chapter, Command, Document, Engine, Error, FontFallback, FontLibrary, Snapshot, vdt::LineRole};
use serde_json::{Value, json};
use std::sync::Arc;
const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const HEBREW: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/OpenSans-400.ttf");

fn engine(extra: usize) -> Engine {
    let mut e = Engine::new();
    let data: Arc<[u8]> = Arc::from(HEBREW);
    e.register_font("Book", LATIN).unwrap();
    e.register_font("Incidental", data.clone()).unwrap();
    for i in 0..extra {
        e.register_font(format!("other{i}").as_str(), LATIN).unwrap();
    }
    e.register_font("Chosen", data).unwrap();
    e
}
fn case(symbol: Option<&str>, primary: &str, cap: Value, text: &str) -> Document {
    let config = json!({"layout":{"layoutType":"single"},"header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":primary,"hyphenation":{"enabled":false}},
        "paragraphStyles":[{"id":"start","fontFamily":primary,"fontWeight":400,"dropCap":cap}],
        "symbolFont":symbol});
    let source = format!(":::paragraphs{{style=start}}\n{text}\n:::");
    Document::book("Garden", "en", vec![Chapter::new("x.md", "Chapter", source.as_str())], config).unwrap()
}
fn letter(v: &Snapshot) -> &str {
    let (_, line) = v.page(0).unwrap().lines().find(|(_, l)| l.role == LineRole::Initial).unwrap();
    let face = v.fonts().get(line.line.runs[0].font).unwrap();
    let list = v.display_list(0).unwrap();
    assert!(
        list.commands
            .iter()
            .any(|cmd| matches!(cmd,Command::Glyphs(g) if g.text==line.text() && std::ptr::eq(g.face,face)))
    );
    &face.descriptor().family
}
fn missing(v: &Snapshot) -> bool {
    v.diagnostics().iter().any(|d| d.code == "missing-glyphs")
}

#[test]
fn the_document_symbol_family_precedes_an_identical_registered_alias() {
    for extra in [0, 8] {
        let e = engine(extra);
        let document = case(Some("  Chosen  "), "Book", json!({}), "שָׁלוֹם and good morning to everyone in the garden.");
        let chosen = e.compose(&document).unwrap();
        assert_eq!(chosen.fonts().symbol_family(), Some("Chosen"));
        assert_eq!(letter(&chosen), "Chosen");
        assert!(!missing(&chosen));
        assert!(
            chosen
                .pages()
                .flat_map(|p| p.lines())
                .flat_map(|(_, l)| l.line.runs.iter())
                .all(|r| { &*chosen.fonts().get(r.font).unwrap().descriptor().family != "Incidental" })
        );
        let other = e.compose(&case(None, "Book", json!({}), "שלום and good morning.")).unwrap();
        assert_eq!(letter(&other), "Incidental");
        assert_eq!(letter(&chosen), "Chosen");
        assert!(other.fonts().symbol_family().is_none());
        assert!(e.fonts().symbol_family().is_none());
    }
}

#[test]
fn declared_coverage_and_strict_errors_apply_to_the_initial_alone() {
    for extra in [0, 8] {
        let mut e = engine(extra);
        let doc = case(None, "Book", json!({}), "ש A morning in the garden.");
        let mut old = e.session(doc.clone()).unwrap();
        e.set_font_fallback(FontFallback::Declared);
        let proof = e.compose(&doc).unwrap();
        assert_eq!(letter(&proof), "Book");
        assert!(missing(&proof));
        let full = old.compose().unwrap();
        assert_eq!(letter(&full), "Incidental");
        assert!(!missing(&full));
        assert_eq!(full.fonts().fallback(), FontFallback::Registered);
        assert_eq!(proof.fonts().fallback(), FontFallback::Declared);
        e.options_mut().strict_fonts = true;
        assert!(matches!(e.compose(&doc), Err(Error::MissingFont(_))));
        let with = e.compose(&case(Some("Chosen"), "Book", json!({}), "ש A morning in the garden.")).unwrap();
        assert_eq!(letter(&with), "Chosen");
        assert!(!missing(&with));
        assert!(
            matches!(e.compose(&case(Some("Chosen"),"Book",json!({"fontFamily":"Unavailable"}),"Hello world.")),Err(Error::MissingFont(f)) if f=="Unavailable")
        );
    }
}

#[test]
fn declared_proofs_reject_a_missing_stack_and_report_substitutions() {
    for extra in [0, 8] {
        let mut e = engine(extra);
        e.set_font_fallback(FontFallback::Declared);
        let none = case(None, "Absent", json!({}), "Text in the book.");
        assert!(matches!(e.compose(&none),Err(Error::MissingFont(name)) if name=="Absent"));
        let named = case(Some("Chosen"), "Absent", json!({}), "Text in the book.");
        let v = e.compose(&named).unwrap();
        assert_eq!(letter(&v), "Chosen");
        assert!(v.diagnostics().iter().any(|d| d.code == "font-substitution"));
        e.options_mut().strict_fonts = true;
        assert!(matches!(e.compose(&named), Err(Error::MissingFont(_))));
    }
    let mut fonts = FontLibrary::new();
    fonts.set_fallback(FontFallback::Declared);
    fonts.add_fallbacks(engine(0).fonts());
    assert_eq!(fonts.fallback(), FontFallback::Declared);
    assert_eq!(fonts.len(), 3);
}

#[test]
fn requested_uses_registered_fonts_only_for_an_unavailable_text_stack() {
    for extra in [0, 8] {
        let mut e = engine(extra);
        e.set_font_fallback(FontFallback::Requested);
        let proof = |name, symbol| e.compose(&case(symbol, name, json!({}), "ש A garden.")).unwrap();
        let available = proof("Book", None);
        assert!(missing(&available));
        assert_eq!(letter(&available), "Book");
        let with_symbol = proof("Book", Some("Chosen"));
        assert!(!missing(&with_symbol));
        assert_eq!(letter(&with_symbol), "Chosen");
        let absent = proof("Absent", None);
        assert!(!missing(&absent));
        assert_eq!(letter(&absent), "Incidental");
        assert!(absent.diagnostics().iter().any(|d| d.code == "font-substitution"));
        e.options_mut().strict_fonts = true;
        assert!(matches!(e.compose(&case(None, "Absent", json!({}), "Hello.")), Err(Error::MissingFont(_))));
    }
}
