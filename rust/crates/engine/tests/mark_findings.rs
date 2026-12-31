//! What a book reports about the names and marks of its text. The expected
//! values are those of the engine of 1.x for the same text.
use postext_engine::{Chapter, Document, Engine};
use serde_json::{Value, json};

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

/// The offsets, the page and the other fields of the findings of a kind.
fn same(kind: &str, text: &str, config: Value, expected: Value) {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let doc = Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], config).unwrap();
    let book = engine.compose(&doc).unwrap();
    let found: Vec<_> = book
        .findings()
        .into_iter()
        .filter(|f| f.kind() == kind)
        .map(|f| {
            assert!(!f.message().is_empty());
            let d = f.details.as_object().unwrap();
            let rest =
                d.iter().filter(|(k, _)| !matches!(k.as_str(), "kind" | "sourceStart" | "sourceEnd" | "pageIndex"));
            let mut row = vec![d["sourceStart"].clone(), d["sourceEnd"].clone()];
            row.push(d.get("pageIndex").cloned().unwrap_or_default());
            row.extend(rest.map(|(_, v)| v.clone()));
            Value::from(row)
        })
        .collect();
    assert_eq!(Value::from(found), expected, "{text}");
}

#[test]
fn attributes_have_names_in_plain_letters() {
    let check = |text: &str, expected: Value| same("attributeKeyInvalid", text, json!({}), expected);
    check("# T {作者=x}\n\nText.\n", json!([[5, 7, 0, "作者"]]));
    check("# T {हिंदी=x}\n\nText.\n", json!([]));
    check("T :ref{año=1 id=\"é=1\"} and `x` :chip[a\\]b]{ñ＝2}.\n", json!([[7, 10, 0, "año"], [43, 44, 0, "ñ"]]));
    check("$$\nx {ñ=1}\n$$\n", json!([]));
}

#[test]
fn a_name_is_given_once_in_a_chapter() {
    let check = |text: &str, expected: Value| same("duplicateAnchor", text, json!({}), expected);
    check("# Uno {#a}\n\nText [word]{#a} more.\n", json!([[17, 27, 0, "a"]]));
    check("# U {#a}\n\n## Dos {#a}\n", json!([[10, 20, 0, "a"]]));
    check("# U {#a}\n\n## Dos {id=a}\n", json!([[10, 22, 0, "a"]]));
    check("# U {#a}\r\n\r\n## 🦉 {name=Doe #a draft}\r\n", json!([[12, 30, 0, "a"]]));
    check("# U {#a}\n\n## Dos {sort=1 id=\"a\" z=1}\n", json!([[10, 30, 0, "a"]]));
    check("$$\nx \\label{e}\n$$\n\n$$\ny \\label{e}\n$$\n", json!([[24, 33, 0, "e"]]));
    let listing = "```js {#c callouts}\nx; // (1)\n```\n\n1. One\n";
    check(
        &format!("{listing}\nText.\n\n{listing}"),
        json!([[70, 70, 0, "c"], [70, 70, 0, "c-1"], [88, 88, 0, "c-1-item"]]),
    );
    check(&format!("{listing}\nText.\n\n{listing}").replace(" callouts", ""), json!([]));
}

#[test]
fn an_index_mark_needs_words() {
    let check = |text: &str, expected: Value| same("indexMarkInvalid", text, json!({}), expected);
    check("# T\n\nText with :index{main=true} mark.\n", json!([[15, 32, 0]]));
    check("Text :index[]{term=\"!\"} and :index{sub=x} and :index[a].\n", json!([[5, 23, 0]]));
}

#[test]
fn images_the_book_cannot_set_are_reported() {
    let check = |text: &str, expected: Value| same("gfmImageUnresolved", text, json!({}), expected);
    check(
        "![Alt](missing/pic.png \"Title\")\n\nText.\n",
        json!([[0, 31, 0, "missing/pic.png", "gfm-image-b08c86ce1f"]]),
    );
    check("Text.\n\n![A [b] \\] c](a\\_b.png){#one}\n", json!([[7, 36, null, "a_b.png", "one"]]));
    let within = |text: &str, expected: Value| same("gfmInlineImage", text, json!({}), expected);
    within("# T\n\nSee ![x](a.png) now.\n", json!([[9, 20, 0, "a.png"]]));
    within("- ![x](<a.png> \"T\")\n- \\![x](b) `![x](c)` ![a [b]](d)\n", json!([[2, 19, 0, "a.png"]]));
    within("`ñ` ![x](a.png)\n", json!([[4, 15, 0, "a.png"]]));
    let none = json!({"markdown": {"compat": "none"}});
    same("gfmInlineImage", "See ![x](a.png) now.\n", none, json!([]));
}

#[test]
fn references_are_read_and_looked_up() {
    same(
        "unknownResourceId",
        "See @fig:nope here, a formula $a^{2}$ and more.",
        json!({}),
        json!([[4, 13, 0, "fig:nope", "ref"]]),
    );
    let block = "\n\n:::references\n- id: known\n  title: T\n:::\n";
    let cited = |text: &str, expected: Value| {
        same("unknownCitationKey", &format!("{text}{block}"), json!({}), expected);
    };
    cited("# T\n\nText [@ghost].", json!([[10, 18, 0, "ghost"]]));
    cited("Text @handle and [see @known; @doe] and @o [p. 3].", json!([[17, 35, 0, "doe"], [40, 49, 0, "o"]]));
    let read = |body: &str, expected: Value| {
        same("referencesUnreadable", &format!("Text.\n\n{body}\n"), json!({}), expected);
    };
    let text = ":::references{format=bibtex}\n@book{, title={X}}\n:::";
    read(text, json!([[7, 7 + text.len(), null, "@book without a key"]]));
    let text = ":::references{format=BibTeX}\n@book{k, title}\n:::";
    read(text, json!([[7, 7 + text.len(), null, "@book{k: field title without ="]]));
    read(":::references{format=ris}\nTY  - JOUR\n:::", json!([]));
    read(":::references\n:::", json!([]));
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let text = "Text.\n\n:::references\n{\"references\": {\"a\": 1}}\n:::\n";
    let doc = Document::book("Test", "en", vec![Chapter::new("0.md", "Chapter", text)], json!({})).unwrap();
    let list = engine.compose(&doc).unwrap().findings();
    let f = list.iter().find(|f| f.kind() == "referencesUnreadable").unwrap();
    assert!(f.details["message"].as_str().unwrap().starts_with("unreadable csl-json references: "));
}

#[test]
fn words_of_the_glossary_without_their_mark_are_reported() {
    let terms =
        "\n\n:::terms\nkern:\n  term: kerning\npdf:\n  short: PDF/UA\nno:\n  term: text\n  check: no\nx: words\n:::\n";
    let config = json!({"glossary": {"checks": {"unmarkedUse": true}}});
    let check = |text: &str, expected: Value| {
        same("glossaryUnmarkedUse", &format!("{text}{terms}"), config.clone(), expected);
    };
    check("# T\n\nA kerning x.", json!([[7, 14, 0, "kern", "kerning"]]));
    check(
        "Kerning, KERNING, kernings and PDF/UAs in the text: words.",
        json!([[0, 7, 0, "kern", "Kerning"], [18, 26, 0, "kern", "kernings"], [31, 38, 0, "pdf", "PDF/UAs"]]),
    );
    check(
        "# Kerning\n\nKerning\n---\n\n`kerning` [kerning](x) $kerning$ :gls{kern} kerning_x 日kerning本",
        json!([[
            "# Kerning\n\nKerning\n---\n\n`kerning` [kerning](x) $kerning$ :gls{kern} kerning_x 日"
                .encode_utf16()
                .count(),
            "# Kerning\n\nKerning\n---\n\n`kerning` [kerning](x) $kerning$ :gls{kern} kerning_x 日kerning"
                .encode_utf16()
                .count(),
            0,
            "kern",
            "kerning"
        ]]),
    );
    same("glossaryUnmarkedUse", &format!("A kerning.{terms}"), json!({}), json!([]));
}

#[test]
fn entries_of_the_glossary_have_one_name_each() {
    let check = |text: &str, expected: Value| same("glossary", text, json!({}), expected);
    check(
        "Text.\n\n:::terms\na:\n  term: A\n:::\n\n:::terms\n- id: a\n  term: B\n- term: C\n:::\n",
        json!([[34, 74, null, "duplicateId", "a"], [34, 74, null, "noId"]]),
    );
    check("Text.\n\n:::terms\nonly words\n:::\n", json!([[7, 30, null, "unreadable", "not a map of entries"]]));
}
