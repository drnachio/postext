//! Formulas read aloud against the words of Postext 1.x, in each of its
//! languages. migration/math-speech-reference.mjs writes the reference.
#![cfg(feature = "publication")]
use postext_compress::{inflate_raw, unzip};
use postext_engine::{
    CONFIG_VERSION, Chapter, Engine, Format, OpenOptions, Snapshot,
    math::{Formula, SpeechStyle},
};
use serde_json::{Value, json};

const FORMULAS: &str = include_str!("math_reference/formulas.ndjson");
const WORDS: &[u8] = include_bytes!("math_speech/words.bin");

fn style(name: &str) -> SpeechStyle {
    if name == "clearspeak" { SpeechStyle::ClearSpeak } else { SpeechStyle::MathSpeak }
}
fn say(tex: &str, locale: &str, name: &str) -> Option<String> {
    Formula::parse(tex, false).unwrap().spoken(locale, style(name))
}

#[test]
fn formulas_are_said_as_in_the_reference() {
    let formulas: Vec<_> = FORMULAS
        .lines()
        .map(|l| {
            let v: Value = serde_json::from_str(l).unwrap();
            Formula::inspect(v[0].as_str().unwrap(), v[1] == 1).ok()
        })
        .collect();
    let (length, packed) = WORDS.split_first_chunk().unwrap();
    let words = String::from_utf8(inflate_raw(packed, u32::from_le_bytes(*length) as usize).unwrap()).unwrap();
    let mut lines = words.split('\n');
    let mut wrong = vec![];
    let (mut sets, mut said) = (0, 0);
    while let Some(head) = lines.next() {
        let (locale, name) = head.split_once(' ').unwrap();
        sets += 1;
        for formula in &formulas {
            let want = lines.next().unwrap();
            let mine = formula.as_ref().and_then(|f| f.spoken(locale, style(name))).unwrap_or_default();
            said += usize::from(!want.is_empty());
            if mine != want {
                let tex = formula.as_ref().map_or("", |f| f.tex());
                wrong.push(format!("{head}: {tex}\n  1.x: {want}\n  own: {mine}"))
            }
        }
    }
    assert!(wrong.is_empty(), "{} differ:\n{}", wrong.len(), wrong[..wrong.len().min(20)].join("\n"));
    assert_eq!((sets, said), (14, 14_076));
}

#[test]
fn a_locale_takes_the_words_of_its_language() {
    let tex = r"\frac{a}{b}+x^2";
    assert_eq!(say(tex, "en", "clearspeak").unwrap(), "a over b plus x squared");
    assert_eq!(say(tex, "en-GB", "clearspeak"), say(tex, "en", "clearspeak"));
    assert_eq!(say(tex, "ES_mx", "mathspeak"), say(tex, "es", "mathspeak"));
    assert_eq!(say(tex, "no", "mathspeak"), say(tex, "nb", "mathspeak"));
    // Only English has ClearSpeak.
    assert_eq!(say(tex, "fr", "clearspeak"), say(tex, "fr", "mathspeak"));
    assert_ne!(say(tex, "en", "clearspeak"), say(tex, "en", "mathspeak"));
    for locale in ["ru", "eng", "", "ja"] {
        assert_eq!(say(tex, locale, "mathspeak"), None, "{locale}");
    }
}

#[test]
fn a_sign_of_two_units_takes_the_particle_of_the_original() {
    assert_eq!(say("😀=n", "ko", "mathspeak").unwrap(), "😀 은 n");
}

#[test]
fn a_formula_of_any_depth_is_said_or_named_by_its_tex() {
    let deep = |n: usize| format!("{}x{}", r"\sqrt{".repeat(n), "}".repeat(n));
    assert!(say(&deep(12), "en", "mathspeak").unwrap().contains("Nested11"));
    for n in [60, 200, 1000] {
        let said = Formula::parse(&deep(n), false).map(|f| f.spoken("de", SpeechStyle::MathSpeak));
        assert!(!said.is_ok_and(|s| s.is_some_and(|s| s.is_empty())));
    }
    // Rows that nest in the tree and not in the source.
    for part in [r"\int f dx", r"\sin ", "a/", "x+x-", "f(", "x!", "-", r"\sum "] {
        say(&format!("{}x", part.repeat(4_000)), "en", "clearspeak");
        say(&format!("{}x", part.repeat(300)), "fr", "mathspeak");
    }
    let long = vec!["x"; 5_000].join("+");
    say(&long, "en", "clearspeak").unwrap();
}

fn book(markdown: &str, locale: &str, math: Value) -> Snapshot {
    let mut engine = Engine::new();
    let face = &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..];
    engine.register_font("EB Garamond", face).unwrap();
    let manifest = json!({"version":1,"id":"text","name":"Text","locale":locale,"configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":{"math":math}});
    let chapters = vec![Chapter::new("one.md", "", markdown)];
    let doc = OpenOptions::default().from_parts(manifest, chapters, Default::default()).unwrap();
    engine.compose(&doc).unwrap()
}
/// All the text of a publication, and whether it told of formulas.
fn written(view: &Snapshot, format: Format) -> (String, bool) {
    let out = view.export(format).unwrap();
    let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
    let all = match unzip(&out.bytes, 0) {
        Ok(parts) => parts.iter().map(|p| text(&p.data)).collect(),
        Err(_) => text(&out.bytes),
    };
    (all, out.diagnostics.iter().any(|d| d.code.contains("speech")))
}
const TEXT: &str = "Then $x^2$.\n\n$$\\frac{a}{b}$$\n";

#[test]
fn a_book_to_read_has_the_words_beside_the_drawing_or_as_its_name() {
    let speech = json!({"altText":"speech"});
    for format in [Format::Html, Format::Epub, Format::EpubFixed] {
        let (page, told) = written(&book(TEXT, "en", speech.clone()), format);
        assert!(page.contains("alttext=\"x squared\"") && page.contains("alttext=\"a over b\""), "{format:?}");
        assert!(page.contains("<annotation encoding=\"application/x-tex\">x^2</annotation>") && !told);
        if format != Format::Html {
            assert!(page.contains(">describedMath<") && page.contains(">MathML<"), "{format:?}");
        }
    }
    let only = json!({"altText":"speech","output":{"epub":"svg","html":"svg"},"speech":{"locale":"es"}});
    for format in [Format::Html, Format::Epub] {
        let (page, _) = written(&book(TEXT, "en", only.clone()), format);
        assert!(page.contains("role=\"math\" aria-label=\"x al cuadrado\""), "{format:?}");
        assert!(!page.contains("<math"));
    }
    // A letter alone is no description of it.
    assert!(!written(&book("So $x$.\n", "en", speech), Format::Epub).0.contains("describedMath"));
    let (page, _) = written(&book(TEXT, "en", json!({"altText":"tex"})), Format::Epub);
    assert!(page.contains("alttext=\"x^2\"") && !page.contains("describedMath"));
    let (page, _) = written(&book(TEXT, "en", json!({"altText":"none","output":{"epub":"svg"}})), Format::Epub);
    assert!(!page.contains("aria-label=\"x") && !page.contains("role=\"math\""));
}

#[test]
fn a_book_in_another_language_has_the_tex_and_is_told_so() {
    let view = book(TEXT, "ru", json!({"altText":"speech"}));
    assert!(written(&view, Format::Epub).0.contains("alttext=\"x^2\""));
    let notices = |view: &Snapshot| view.formula_notices().iter().map(|n| n.problem.code()).collect::<Vec<_>>();
    assert_eq!(notices(&view), ["speechUnavailable"]);
    assert!(notices(&book(TEXT, "de", json!({"altText":"speech"}))).is_empty());
    // An empty language is none, and takes that of the book.
    let view = book(TEXT, "es", json!({"altText":"speech","speech":{"locale":""}}));
    assert!(notices(&view).is_empty() && written(&view, Format::Epub).0.contains("alttext=\"x al cuadrado\""));
    // The words can be in a language that is not that of the book.
    let view = book(TEXT, "ru", json!({"altText":"speech","speech":{"locale":"fr","style":"mathspeak"}}));
    assert!(notices(&view).is_empty() && written(&view, Format::Epub).0.contains("alttext=\"x au carré\""));
}

#[cfg(feature = "course")]
#[test]
fn a_course_has_the_words_of_its_formulas() {
    let (page, told) = written(&book(TEXT, "de", json!({"altText":"speech"})), Format::Scorm);
    assert!(page.contains("alttext=\"x Quadrat\"") && !told);
}

#[cfg(feature = "pdf")]
#[test]
fn a_tagged_pdf_has_the_words_as_the_alternative() {
    let alt = |math| {
        let bytes = book(TEXT, "en", math).export(Format::Pdf).unwrap().bytes;
        let file = String::from_utf8_lossy(&bytes);
        ["x squared", "a over b", "x^2"].map(|s| {
            let hex: String = s.encode_utf16().map(|u| format!("{u:04X}")).collect();
            file.contains(&format!("/Alt <FEFF{hex}>"))
        })
    };
    assert_eq!(alt(json!({"altText":"speech"})), [true, true, false]);
    assert_eq!(alt(json!({})), [false, false, true]);
    assert_eq!(alt(json!({"altText":"none"})), [false; 3]);
}
