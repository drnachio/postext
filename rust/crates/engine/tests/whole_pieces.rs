//! Code, formulas, references and calls of notes are read before emphasis,
//! as in 1.x. A mark inside one of them closes nothing outside it.
use postext_engine::{Inline, Parser, Source, markup::Text};
use serde_json::{Value, json};

/// The runs of a text, each with a letter for what it is.
fn runs(text: &Text) -> String {
    let units: Vec<u16> = text.value.encode_utf16().collect();
    let runs = text.spans.iter().map(|s| {
        let kind = match &s.role {
            Inline::Code => "code",
            Inline::Math(_) => "math",
            Inline::Footnote(_) => "note",
            Inline::Reference(_) => "ref",
            Inline::Mark(name) => &**name,
            _ => "",
        };
        let marks = [(s.marks.bold, 'b'), (s.marks.italic, 'i'), (s.marks.strike, 's')];
        let marks: String = marks.iter().filter(|m| m.0).map(|m| m.1).collect();
        let words = if matches!(kind, "math" | "note" | "ref") { vec![] } else { units[s.range.clone()].to_vec() };
        let words = String::from_utf16(&words).unwrap();
        format!("{words}|{kind}{marks}")
    });
    runs.collect::<Vec<_>>().join(" ")
}

fn body(raw: &str) -> String {
    let chapter = Parser::new().read(0, &Source::new(raw), &json!({"bodyText":{"markdown":"gfm"}})).unwrap();
    runs(&chapter.block(0).unwrap().text)
}

#[test]
fn a_mark_in_a_piece_does_not_close_one_before_it() {
    for (raw, expected) in [
        ("x^n and $y^2$ z", "x^n and | |math  z|"),
        ("x^n and `y^2` z", "x^n and | y^2|code  z|"),
        ("x~n and $y~2$ z", "x~n and | |math  z|"),
        ("*a $b*c$ d* e", "a |i |mathi  d|i  e|"),
        ("*a `b**c` d* e", "a |i b**c|codei  d|i  e|"),
        ("**a `b**c` d** e", "a |b b**c|codeb  d|b  e|"),
        ("_a `b_c` d_ e", "a |i b_c|codei  d|i  e|"),
        ("~~a `b~~c` d~~ e", "a |s b~~c|codes  d|s  e|"),
        ("***a `b*c` d*** e", "a |bi b*c|codebi  d|bi  e|"),
        (":mark[[a *b*](https://1.org)] c", "a | b|i  c|"),
        (":mark[*a `b*c` d*] c", "a |marki b*c|codei  d|marki  c|"),
    ] {
        assert_eq!(body(raw), expected, "{raw}");
        assert_eq!(runs(&Parser::cell(raw, &Value::Null)), expected, "{raw}");
    }
    assert_eq!(body("x^n and :ref{id=\"a^b\"} z"), "x^n and | |ref  z|");
}

#[test]
fn a_call_is_read_before_a_raised_text() {
    assert_eq!(body("x^n and text[^n] z\n\n[^n]: Note."), "x^n and text| |note  z|");
    assert_eq!(body("[^n] and [^n] z\n\n[^n]: Note."), "|note  and | |note  z|");
    // A cell has no calls, and there the marks are those of the text.
    assert_eq!(runs(&Parser::cell("x^n and text[^n] z", &Value::Null)), "x| n and text[|sup n] z|");
    // What only looks like a call is a link.
    let cell = Parser::cell("*a [^n](https://1.org) b*", &Value::Null);
    assert_eq!(&*cell.value, "a ^n b");
    assert_eq!(cell.spans.iter().find_map(|s| s.hyperlink()), Some("https://1.org"));
}

#[test]
fn a_raised_text_does_not_cross_emphasis() {
    assert_eq!(body("x^n *y^2* z"), "x^n | y^2|i  z|");
    assert_eq!(body("x~n **y~2** z"), "x~n | y~2|b  z|");
    // A star that opens nothing is one more sign.
    assert_eq!(body("x^n *y^ z"), "x| n *y|sup  z|");
}

#[test]
fn a_tilde_between_digits_is_a_range() {
    assert_eq!(body("SO~4~2 and H~2~O"), "SO~4~2 and H| 2|sub O|");
    assert_eq!(body("a~1~2~b~"), "a~1~2| b|sub");
}

#[test]
fn many_pieces_are_read_in_linear_time() {
    let start = std::time::Instant::now();
    for piece in ["*a $b*c$ ", "$5 *a ", "^a `b^", "[^n *a `", ":ref{*", "![*a", "<a*b> _", "^a *b", "^a^ *b_c "] {
        for config in [json!({}), json!({"bodyText":{"markdown":"gfm"}})] {
            let raw = piece.repeat(4000);
            Parser::new().read(0, &Source::new(&*raw), &config).unwrap();
            Parser::cell(&raw, &config);
        }
    }
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
