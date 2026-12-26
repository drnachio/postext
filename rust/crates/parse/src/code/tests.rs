use super::{Kind::*, *};

fn check(lang: Language, src: &str, expected: &[(&str, Kind)]) {
    let mut runs = Vec::new();
    lang.scan(src, &mut runs);
    let mut last = 0;
    let actual: Vec<_> = runs
        .iter()
        .map(|t| {
            let text = &src[last..t.end];
            last = t.end;
            (text, t.kind)
        })
        .collect();
    assert_eq!(actual, expected);
    assert_eq!(last, src.len());
}

#[test]
fn classification_retains_non_ascii_and_malformed_markup() {
    check(
        Language::Html,
        "<a 👋𐐷",
        &[("<", Punctuation), ("a", Keyword), (" ", Plain), ("👋", Punctuation), ("𐐷", Punctuation)],
    );
    check(
        Language::Html,
        "<!--α\n-->&amp;&x",
        &[("<!--α\n-->", Comment), ("&amp;", Number), ("&", Plain), ("x", Plain)],
    );
    check(
        Language::Markdown,
        "  > **_🦀_**",
        &[
            ("  ", Plain),
            (">", Comment),
            (" ", Plain),
            ("**", Operator),
            ("_", Operator),
            ("🦀", Plain),
            ("_", Operator),
            ("**", Operator),
        ],
    );
    check(
        Language::Console,
        "PS > dir\n猫\n>>>",
        &[("PS > dir", Prompt), ("\n", Plain), ("猫", Output), ("\n", Plain), (">>>", Prompt)],
    );
}

#[test]
fn ordered_alternatives_and_partial_literals() {
    check(
        Language::JavaScript,
        "a>//:β 12.5nF",
        &[("a", Plain), (">//:", Operator), ("β ", Plain), ("12", Number), (".", Punctuation), ("5nF", Plain)],
    );
    check(Language::Json, "\"x:y:z", &[("\"x:y:z", String)]);
    check(
        Language::Json,
        "\"$schema\": \"https://a.b/c.json\", // d",
        &[
            ("\"$schema\"", Variable),
            (":", Punctuation),
            (" ", Plain),
            ("\"https://a.b/c.json\"", String),
            (",", Punctuation),
            (" ", Plain),
            ("// d", Comment),
        ],
    );
    check(
        Language::Python,
        "r\"\"\"a\nb\"\"\" self",
        &[("r\"\"\"a\nb\"\"\"", String), (" ", Plain), ("self", Variable)],
    );
    check(
        Language::Shell,
        "echo $x # ok",
        &[("echo", Function), (" ", Plain), ("$x", Variable), (" ", Plain), ("# ok", Comment)],
    );
    check(
        Language::Sql,
        "SELECT 'it''s', \"猫\"",
        &[
            ("SELECT", Keyword),
            (" ", Plain),
            ("'it''s'", String),
            (",", Punctuation),
            (" ", Plain),
            ("\"猫\"", Variable),
        ],
    );
    check(Language::Css, "--ink: #fee", &[("--ink", Variable), (":", Punctuation), (" ", Plain), ("#fee", Number)]);
}

#[test]
fn staging_returns_utf16_ends_and_reuses_storage_after_invalid_input() {
    let mut result = TokenBuffer::default();
    let input = "XML<a 👋>".as_bytes();
    assert_eq!(result.classify(input, 3, input.len()).unwrap(), [5, 1, 8, 2, 1, 3, 0, 5, 8, 6, 8]);
    for (bytes, lang, total) in [
        (&b"bad"[..], 3, 3),
        (input, 4, 3),
        (input, 3, usize::MAX),
        (input, 3, input.len() - 2),
        (&b"js\xff"[..], 2, 3),
    ] {
        assert!(result.classify(bytes, lang, total).is_none());
    }
    assert_eq!(result.classify(b"ts", 2, 2).unwrap(), [0]);
    assert_eq!(result.classify(b"tsfalse!", 2, 7).unwrap(), [1, 5, Number as u32]);
}

#[test]
fn every_unicode_input_has_a_complete_reusable_partition() {
    let mut seed = 0x75ee6c02u32;
    let mut source = std::string::String::new();
    let mut out = Vec::new();
    let alphabet = b"\n\t{}:><!#()[]|@+-=~01234E.BbxY _,'\"/\x60\\$";
    for i in 0..512 {
        source.clear();
        for _ in 0..i % 157 {
            seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
            let high = seed >> 8;
            let c = if seed.is_multiple_of(5) {
                char::from_u32(high % 0x110000).unwrap_or('λ')
            } else {
                char::from(alphabet[high as usize % alphabet.len()])
            };
            source.push(c);
        }
        for name in ["TS", "json5", "pY3", "Zsh", "shell-session", "less", "vue", "md", "postgresql"] {
            Language::from_name(name).unwrap().scan(&source, &mut out);
            let mut start = 0;
            for t in &out {
                assert!(start < t.end && source.is_char_boundary(t.end));
                start = t.end;
            }
            assert_eq!(start, source.len());
        }
    }
}

#[test]
fn long_unclosed_constructs_advance_without_recursive_backtracking() {
    let mut runs = Vec::new();
    for (language, s) in [
        (Language::Css, "-".repeat(100_000)),
        (Language::Markdown, "[".repeat(100_000)),
        (Language::Python, "0".repeat(100_000) + "x"),
    ] {
        language.scan(&s, &mut runs);
        assert_eq!(runs.last().unwrap().end, s.len());
        assert_eq!(runs.len(), 1);
    }
}
