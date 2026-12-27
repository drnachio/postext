//! Emphasis that starts or ends inside a link and goes on past its edge. The
//! links are read first, as in 1.x.
use postext_engine::{Parser, Source};
use serde_json::{Value, json};

/// The runs of a text: their words, marks and address. Every character is
/// also at its place in the source.
fn read(md: &str) -> Vec<(String, String, Option<String>)> {
    let config = json!({"bodyText": {"markdown": "gfm", "plusUnderline": true}});
    let chapter = Parser::new().read(0, &Source::new(md), &config).unwrap();
    let block = chapter.block(0).unwrap();
    let start = chapter.range(0).unwrap().start.utf16;
    let source: Vec<u16> = md.encode_utf16().collect();
    let units: Vec<u16> = block.text.value.encode_utf16().collect();
    for (i, unit) in units.iter().enumerate() {
        let at = start + block.text.original(i).unwrap();
        assert!(source[at] == *unit || *unit == 32 && source[at] == 10, "unit {i} of {md:?} is not at {at}");
    }
    let mut from = 0;
    let runs = block.text.spans.iter().map(|s| {
        let words = String::from_utf16(&units[from..s.range.end]).unwrap();
        from = s.range.end;
        let m = &s.marks;
        let marks = [(m.bold, 'b'), (m.italic, 'i'), (m.strike, 's'), (m.underline, 'u')];
        let marks = marks.iter().filter(|m| m.0).map(|m| m.1).collect();
        (words, marks, s.hyperlink().map(str::to_owned))
    });
    runs.collect()
}

#[track_caller]
fn same(md: &str, runs: &[(&str, &str, u8)]) {
    let link = |n: u8| (n > 0).then(|| format!("https://{n}.org"));
    let runs: Vec<_> = runs.iter().map(|&(t, m, n)| (t.to_owned(), m.to_owned(), link(n))).collect();
    assert_eq!(read(md), runs, "{md}");
}

#[test]
fn emphasis_goes_on_after_the_link_that_opens_it() {
    same("[a *b](https://1.org) c*", &[("a ", "", 1), ("b", "i", 1), (" c", "i", 0)]);
    same("[a **b](https://1.org) c** d", &[("a ", "", 1), ("b", "b", 1), (" c", "b", 0), (" d", "", 0)]);
    same("[a _b](https://1.org) c_ d", &[("a ", "", 1), ("b", "i", 1), (" c", "i", 0), (" d", "", 0)]);
    same("[a ~~b](https://1.org) c~~", &[("a ", "", 1), ("b", "s", 1), (" c", "s", 0)]);
    same("[a ++b](https://1.org) c++", &[("a ", "", 1), ("b", "u", 1), (" c", "u", 0)]);
    same("[*a*](https://1.org)[*b](https://2.org) c*", &[("a", "i", 1), ("b", "i", 2), (" c", "i", 0)]);
}

#[test]
fn emphasis_ends_inside_a_link() {
    same("*a [b*](https://1.org) c", &[("a ", "i", 0), ("b", "i", 1), (" c", "", 0)]);
    same("[*a](https://1.org) and [b*](https://2.org)", &[("a", "i", 1), (" and ", "i", 0), ("b", "i", 2)]);
    let nested = [("x ", "b", 0), ("a ", "b", 1), ("b", "bi", 1), (" c", "bi", 0), (" y", "b", 0)];
    same("**x [a *b](https://1.org) c* y**", &nested);
}

#[test]
fn marks_of_an_address_close_nothing() {
    let read = |md: &str| {
        let runs = read(md);
        runs.iter().map(|r| format!("{}|{}", r.0, r.1)).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(read("*see [x](http://a.org/*) now* end"), "see |i x|i  now|i  end|");
    assert_eq!(read("_see [x](https://a.org/A_(b)) now_ end"), "see |i x|i  now|i  end|");
}

#[test]
fn a_mark_alone_in_a_link_is_text() {
    same("[Sgr A*](https://1.org) and *b*", &[("Sgr A*", "", 1), (" and ", "", 0), ("b", "i", 0)]);
    same("[a *b](https://1.org) c", &[("a *b", "", 1), (" c", "", 0)]);
}

#[test]
fn places_stay_exact_after_addresses_and_line_ends() {
    let far = "é😀 [ñ *😀b](https://1.org \"title\") c😀* [d **e][r]\nf** g\n\n[r]: https://2.org";
    let runs = read(far);
    let words: Vec<_> = runs.iter().map(|r| (&*r.0, &*r.1, r.2.is_some())).collect();
    let expected = [
        ("é😀 ", "", false),
        ("ñ ", "", true),
        ("😀b", "i", true),
        (" c😀", "i", false),
        (" ", "", false),
        ("d ", "", true),
        ("e", "b", true),
        (" f", "b", false),
        (" g", "", false),
    ];
    assert_eq!(words, expected);
}

#[test]
fn long_texts_are_read_in_linear_time() {
    // Without a limit on the work these would take minutes.
    for part in ["[a *b](https://1.org) c* ", "[a *b](u) ", "*a [b*](u) [", "[a *", "[a *b](u) $x ", "[a *b](u("] {
        let md = part.repeat(400_000 / part.len());
        let chapter = Parser::new().read(0, &Source::new(md.as_str()), &Value::Null).unwrap();
        assert_eq!(chapter.len(), 1);
    }
}
