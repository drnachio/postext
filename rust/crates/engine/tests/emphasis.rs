//! Exercise the public typography and painter with the same four faces.
use postext_engine::{
    Brush, Chapter, Color, Command, Document, Edit, Emphasis, Engine, FontDescriptor, Path, Snapshot, Styles,
};
use serde_json::{Value, json};

fn engine() -> Engine {
    let mut e = Engine::new();
    for (weight, italic, bytes) in [
        (400, false, &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..]),
        (400, true, &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf")[..]),
        (700, false, &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700.ttf")[..]),
        (700, true, &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-700i.ttf")[..]),
    ] {
        e.register_font(FontDescriptor::new("EB Garamond").style(weight, italic), bytes).unwrap();
    }
    e
}
fn book(input: &str, mode: &str, italic: bool) -> Document {
    let config = json!({"header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"textAlign":"left","emphasis":mode,"hyphenation":{"enabled":false},
          "boldColor":{"model":"hex","hex":"#233445"},"italicColor":{"model":"hex","hex":"#385978"}},
        "calloutStyles":[{"id":"card","body":{"italic":italic}}]});
    Document::book("Words", "en", vec![Chapter::new("chapter.md", "", input)], config).unwrap()
}

fn words(v: &Snapshot) -> Vec<(String, u16, bool, Color)> {
    let mut out = vec![];
    for (_, l) in v.pages().flat_map(|p| p.lines()) {
        for r in l.line.runs.iter().filter(|r| !r.space) {
            let selected = v.fonts().get(r.font).unwrap().descriptor();
            assert_eq!((r.weight, r.italic), (selected.weight, selected.italic));
            out.push((l.text()[r.text.clone()].into(), r.weight, r.italic, r.color));
        }
    }
    out
}

#[test]
fn the_slant_depends_on_the_base_and_strong_emphasis_keeps_its_ink() {
    let e = engine();
    let input = ":::callout{type=\"card\"}\nOne *Two* **Three** ***Four***\n:::";
    let strong = Color::rgb(0x23, 0x34, 0x45);
    let emphasis = Color::rgb(0x38, 0x59, 0x78);
    for base in [true, false] {
        for (mode, slant, weight, ink) in [
            ("italic", !base, 400, emphasis),
            ("bold", base, 700, strong),
            ("color", base, 400, emphasis),
            ("overline", base, 400, emphasis),
        ] {
            let v = e.compose(&book(input, mode, base)).unwrap();
            assert_eq!(
                words(&v),
                [
                    ("One".into(), 400, base, Color::BLACK),
                    ("Two".into(), weight, slant, ink),
                    ("Three".into(), 700, base, strong),
                    ("Four".into(), 700, slant, strong),
                ],
                "{mode}, italic {base}"
            );
            assert_eq!(
                v.pages().flat_map(|p| p.lines()).flat_map(|(_, l)| l.line.overlines()).count(),
                if mode == "overline" { 2 } else { 0 }
            );
        }
    }
}

#[test]
fn the_language_default_is_independent_of_paragraph_direction() {
    for (lang, emphasis, quote) in [
        ("ar", Emphasis::Bold, false),
        ("az-Arab", Emphasis::Bold, false),
        ("fa", Emphasis::Bold, false),
        ("pa-PK", Emphasis::Bold, false),
        ("ur", Emphasis::Bold, false),
        ("ks-Aran", Emphasis::Italic, true),
        ("ar-Latn", Emphasis::Italic, true),
        ("he", Emphasis::Italic, true),
        ("az", Emphasis::Italic, true),
    ] {
        for value in [Value::Null, json!("auto"), json!("unknown")] {
            let s = Styles::resolve(&json!({"direction":"ltr","bodyText":{"emphasis":value}}), lang).unwrap();
            assert_eq!(s.body.emphasis, emphasis, "{lang}");
            assert_eq!(s.quote.text.italic, quote, "{lang}");
            assert_eq!(s.note.emphasis, emphasis);
        }
    }
    let s = Styles::resolve(&json!({"bodyText":{"emphasis":"color","blockquote":{"italic":true}}}), "ur").unwrap();
    assert_eq!(s.quote.emphasis, Emphasis::Color);
    assert!(s.quote.text.italic);
}

#[test]
fn rules_span_intervening_spaces_and_are_included_in_a_cropped_paint() {
    let e = engine();
    let source = "A *brief passage* and *another*.";
    let mut session = e.session(book(source, "overline", false)).unwrap();
    let v = session.compose().unwrap();
    let (_, line) = v.page(0).unwrap().lines().next().unwrap();
    let rules = line.line.overlines().collect::<Vec<_>>();
    assert_eq!(rules.len(), 2);
    let first = rules[0];
    assert!(first.start > 0. && first.length > 30.);
    assert!(first.start + first.length < rules[1].start);
    let range = first.bounds(&line.line).translate(line.origin());
    assert!(range.y < line.baseline());
    assert!(line.ink_bounds().unwrap().y <= range.y);
    let display = v.display_region(0, range).unwrap();
    assert!(display.commands.iter().any(|c| matches!(c,Command::Path(Path::Rule(a,b),Brush::Stroke(color,stroke))
        if (a.x-range.x).abs()<1e-10 && (a.y-range.center().y).abs()<1e-10 &&
        (b.x-range.right()).abs()<1e-10 && *color==first.color && *stroke==first.thickness)));
    let at = source.find("brief").unwrap();
    let changed = session.edit(Edit::new(&v, 0, at..at + 5, "longer")).unwrap().snapshot;
    assert!(changed.pages().eq(e.compose(changed.document()).unwrap().pages()));
    let updated = changed.page(0).unwrap().lines().next().unwrap().1.line.overlines().next().unwrap();
    assert_ne!(first.length, updated.length);
    assert_eq!(line.line.overlines().next(), Some(first));
}

#[test]
fn paint_over_some_letters_keeps_the_kerning_of_the_word() {
    let e = engine();
    let width = |v: &Snapshot| v.page(0).unwrap().lines().next().unwrap().1.line.advance;
    let plain = width(&e.compose(&book("AVATAR, To.", "italic", false)).unwrap());
    for (input, expected) in [
        ("A:underline[VAT]AR, ~~T~~o.", vec![("A", 0), ("VAT", 1), ("AR,", 0), ("T", 2), ("o.", 0)]),
        ("AV:mark[AT]AR, :mark[To].", vec![("AV", 0), ("AT", 0), ("AR,", 0), ("To", 0), (".", 0)]),
    ] {
        let v = e.compose(&book(input, "italic", false)).unwrap();
        assert!((width(&v) - plain).abs() < 1e-9, "{input}");
        let (_, l) = v.page(0).unwrap().lines().next().unwrap();
        let runs: Vec<_> = l.line.runs.iter().filter(|r| !r.space).collect();
        let found: Vec<_> =
            runs.iter().map(|r| (&l.text()[r.text.clone()], u8::from(r.underline) + 2 * u8::from(r.strike))).collect();
        assert_eq!(found, expected);
        for pair in l.line.runs.windows(2) {
            assert!((pair[0].start + pair[0].advance - pair[1].start).abs() < 1e-9);
        }
    }
}
