use postext_engine::language::BreakKind;
use postext_engine::{Hyphenation, Languages, Offset};
use unicode_segmentation::UnicodeSegmentation;

#[test]
fn passage_rules_and_unmodified_spelling() {
    let mut lang = Languages::new();
    let rules = Hyphenation::default();
    for (locale, text, divided) in [
        ("en-US", "office handwriting o’clock", "of-fice hand-writ-ing o’clock"),
        ("ca", "l’alba ciència", "l’al-ba cièn-cia"),
        ("uk", "п’ятниця", "п’я-тни-ця"),
        ("ru", "объявление семья", "объ-яв-ле-ние се-мья"),
        ("en-GB", "كتابEnglish", "كتابEnglish"),
        ("ar", "writing", "writing"),
        ("ca", "ca\u{ad}talana", "ca-talana"),
    ] {
        let actual = lang.hyphenate(text, locale, &rules).unwrap();
        assert_eq!(actual.replace('\u{ad}', "-"), divided, "{locale} {text}");
    }
}

#[test]
fn named_exceptions_have_scope_and_priority() {
    let mut languages = Languages::new();
    let mut rules = Hyphenation::default();
    rules.exception(None, "office");
    rules.exception(None, "hand-writing");
    rules.exception(Some("en-US"), "of-fi-ce");
    rules.protect_name("Typography");
    let input = "Office handwriting Typography  \r\n\toffice hand\u{ad}writing";
    assert_eq!(
        languages.hyphenate(input, "en-gb", &rules).unwrap().replace('\u{ad}', "-"),
        "Office hand-writing Typography  \r\n\toffice hand-writing"
    );
    assert_eq!(
        languages.hyphenate(input, "en", &rules).unwrap().replace('\u{ad}', "-"),
        "Of-fi-ce hand-writing Typography  \r\n\tof-fi-ce hand-writing"
    );
    rules.protect_capitals = true;
    assert_eq!(languages.hyphenate("Distribution", "en", &rules).unwrap(), "Distribution");
}

#[test]
fn segmentation_reports_both_units_and_protects_graphemes() {
    let mut languages = Languages::new();
    let breaks = languages.word_breaks("🌱ภาษาไทยเป็นภาษาที่สวยงาม").unwrap();
    assert_eq!(breaks[0], Offset { utf8: 16, utf16: 6 });
    assert_eq!(breaks.iter().map(|p| p.utf16).collect::<Vec<_>>(), [6, 9, 13, 17, 20]);
    for text in ["ไทยภาษาไทย", "A🌱e\u{301}字\u{ad}字", "ab\u{ad}cd\r\nनमस्ते", "🇨🇦👩🏿‍🚀\u{a0}🫖", "ខ្មែរ មនុស្ស မြန်မာစာ"]
    {
        let lines = languages.line_breaks(text).unwrap();
        assert_eq!(lines.last().unwrap().kind, BreakKind::Mandatory);
        assert_eq!(lines.last().unwrap().at, Offset::len_of(text));
        let boundaries: Vec<_> = text.grapheme_indices(true).map(|(i, g)| i + g.len()).collect();
        for b in lines {
            assert!(boundaries.contains(&b.at.utf8));
            assert_eq!(b.at, Offset::len_of(&text[..b.at.utf8]));
        }
    }
}

#[test]
fn language_tables_can_be_shared_by_workers() {
    let mut languages = Languages::new();
    let dictionary = languages.dictionary("de").unwrap().unwrap();
    let mut worker = languages.clone();
    std::thread::spawn(move || {
        let same = worker.dictionary("de-AT").unwrap().unwrap();
        assert!(std::sync::Arc::ptr_eq(&dictionary, &same));
        assert!(!same.points("Veröffentlichung").is_empty());
    })
    .join()
    .unwrap();
}

#[test]
fn a_typed_space_does_not_detach_a_repetition_mark() {
    let mut languages = Languages::new();
    for (word, mark) in [("ใด", "ๆ"), ("ອື່ນ", "ໆ"), ("ល្អ", "ៗ")] {
        let text = format!("{word} {mark} {word}\n{mark}");
        let at = |s: &str| Offset::len_of(s);
        let breaks = languages.line_breaks(&text).unwrap();
        assert!(!breaks.iter().any(|b| b.at == at(&format!("{word} "))), "{text:?} {breaks:?}");
        assert!(breaks.iter().any(|b| b.at == at(&format!("{word} {mark} "))));
        assert!(breaks.iter().any(|b| b.at == at(&format!("{word} {mark} {word}\n"))));
    }
}
