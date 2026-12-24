use super::Spelled;

fn words(locale: &str, style: &str, n: u32) -> String {
    Spelled::parse(style).unwrap().format(n, locale)
}

#[test]
fn the_document_language_spells_the_counter() {
    for (locale, style, n, expected) in [
        ("en-GB", "Ordinal", 21, "Twenty-first"),
        ("es", "ordinal", 28, "vigesimoctavo"),
        ("es", "words-f", 21_000, "veintiuna mil"),
        ("fr", "words", 280, "deux cent quatre-vingts"),
        ("fr", "ordinal", 1000, "millième"),
        ("it", "words", 183, "centottantatré"),
        ("de", "Ordinal-n", 1, "Erstes"),
        ("de-CH", "words", 32, "zweiunddreissig"),
        ("ca", "ordinal-f", 21, "vint-i-unena"),
        ("pt", "words", 1016, "mil e dezesseis"),
        ("pt-PT", "words", 1016, "mil e dezasseis"),
        ("el", "ORDINAL", 21, "ΕΙΚΟΣΤΟ ΠΡΩΤΟ"),
        ("ru", "Ordinal", 1, "Первая"),
        ("uk", "ordinal", 121, "сто двадцять перший"),
        ("bg", "words", 1210, "хиляда двеста и десет"),
        ("ar", "ordinal-feminine", 1001, "الحادية بعد الألف"),
        ("ar", "ordinal-classical", 200, "المائتان"),
        ("ja", "ordinal", 101, "第百一"),
        ("nl", "words", 101, "one hundred one"),
    ] {
        assert_eq!(words(locale, style, n), expected, "{locale} {style} {n}");
    }
}

#[test]
fn a_number_past_the_words_stays_in_digits() {
    assert_eq!(words("es", "ordinal", 1000), "1000");
    assert_eq!(words("en", "ordinal", 1000), "one thousandth");
    assert_eq!(words("ar", "words", 100_000), "100000");
    assert_eq!(words("en", "words", 0), "");
    assert!(Spelled::parse("words-plural").is_none());
    assert!(Spelled::parse("wOrds").is_none());
}
