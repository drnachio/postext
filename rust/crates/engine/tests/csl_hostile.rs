//! Styles, works and citations that no publication has. The processor gives
//! a result or an error for each one, and never one of its own signs.
#![cfg(feature = "csl")]
use postext_engine::citations::csl::{Cite, Cluster, Options, Output, Processor, locales, styles};
use serde_json::{Map, Value, json};

/// Numbers that are the same in every run.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % sides
    }
    fn of<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.roll(all.len())]
    }
}
const FIELDS: &[&str] = &[
    "title",
    "volume",
    "page",
    "issue",
    "edition",
    "locator",
    "URL",
    "DOI",
    "publisher",
    "container-title",
    "note",
    "citation-number",
    "year-suffix",
    "first-reference-note-number",
    "number-of-volumes",
    "language",
    "event-date",
    "page-first",
    "title-short",
    "version",
    "archive",
    "citation-label",
];
const NAMES: &[&str] = &["author", "editor", "translator", "editor translator", "container-author", "reviewed-author"];
const TEXTS: &[&str] = &[
    "",
    " ",
    ".",
    "...",
    "\"",
    "“”",
    "\"a \"b\" c\"",
    "'",
    "’",
    "''",
    "<i>",
    "</i>",
    "<i><b>x</i></b>",
    "<span class=\"nocase\">",
    "a<sup>2",
    "\u{fdd1}x\u{fdd3}",
    "\u{fddf}(\u{fde0}\u{fde1}",
    "\u{fdef}",
    "\u{feff}",
    "\u{0}",
    "\u{202e}abc",
    "👩‍👩‍👧‍👦",
    "e\u{301}\u{301}",
    "ß",
    "İ",
    "ŉ",
    "ﬁ",
    "ＡＢ",
    "12-",
    "-",
    "--12",
    "1-2-3",
    "99999999999999999999-99999999999999999999999",
    "1000000000000000000001-3",
    "xxxxxxxxxxxxxxxx",
    "MMMMMMMMMMMMMMMM",
    "iiii-iix",
    "a1-b2, c3 & 4",
    "1,,2",
    "&",
    "& 3",
    "第3版",
    "「",
    "」",
    "((((",
    "))))",
    "[](",
    "§",
    "¶ 3",
    "p.",
    "p. ",
    "http://",
    "https://[",
    "javascript:x",
    "10.1/<>",
    "X.Y.Z",
    "A: b: c",
    "? ! .",
    "a?.",
    "الف",
    "א״ב",
    "J.",
    "de la",
    "Ivan IV",
    "-J.-P.-",
    ". .",
    "others",
    "и другие",
    "ー",
    "三",
    "3rd",
    "٣",
    "Ⅳ",
    "½",
    "1e400",
];

fn quoted(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        match c {
            '<' => out += "&lt;",
            '&' => out += "&amp;",
            '"' => out += "&quot;",
            '\0' => {}
            _ => out.push(c),
        }
    }
    out
}
fn attributes(d: &mut Dice) -> String {
    let mut out = String::new();
    for (name, values) in [
        ("prefix", TEXTS),
        ("suffix", TEXTS),
        ("delimiter", TEXTS),
        ("quotes", &["true"][..]),
        ("strip-periods", &["true"]),
        ("text-case", &["title", "sentence", "capitalize-all", "capitalize-first", "uppercase", "lowercase", "x"]),
        ("font-style", &["italic", "normal", "oblique"]),
        ("font-variant", &["small-caps"]),
        ("vertical-align", &["sup", "sub", "baseline"]),
        ("display", &["block", "indent", "left-margin", "right-inline"]),
    ] {
        if d.roll(7) == 0 {
            let value = if d.roll(9) == 0 { d.of(TEXTS) } else { d.of(values) };
            out += &format!(" {name}=\"{}\"", quoted(value));
        }
    }
    out
}
fn node(d: &mut Dice, depth: usize) -> String {
    let style = attributes(d);
    let kids = |d: &mut Dice| (0..d.roll(4)).map(|_| node(d, depth + 1)).collect::<String>();
    match d.roll(if depth > 5 { 5 } else { 9 }) {
        0 => format!("<text variable=\"{}\"{style}/>", d.of(FIELDS)),
        1 => format!("<text term=\"{}\"{style}/>", d.of(&["and", "ibid", "et-al", "page", "nothing", "no date", ""])),
        2 => format!("<text value=\"{}\"{style}/>", quoted(d.of(TEXTS))),
        3 => format!(
            "<number variable=\"{}\" form=\"{}\"{style}/>",
            d.of(FIELDS),
            d.of(&["roman", "ordinal", "long-ordinal", "numeric", ""])
        ),
        4 => format!("<label variable=\"{}\" plural=\"{}\"{style}/>", d.of(FIELDS), d.of(&["always", "never", ""])),
        5 => format!(
            "<date variable=\"{}\"{style}><date-part name=\"{}\" form=\"{}\" range-delimiter=\"{}\"/><date-part name=\"year\" form=\"{}\"/></date>",
            d.of(&["issued", "accessed", "original-date", "issued accessed", "title"]),
            d.of(&["day", "month", "year", "season"]),
            d.of(&["numeric", "short", "ordinal", "numeric-leading-zeros", "long"]),
            quoted(d.of(TEXTS)),
            d.of(&["short", "long"]),
        ),
        6 => {
            let substitute =
                if d.roll(2) == 0 { format!("<substitute>{}</substitute>", kids(d)) } else { String::new() };
            format!(
                "<names variable=\"{}\"{style}><name and=\"{}\" form=\"{}\" et-al-min=\"{}\" et-al-use-first=\"{}\" et-al-use-last=\"{}\" initialize-with=\"{}\" name-as-sort-order=\"{}\" delimiter-precedes-last=\"{}\"/><et-al term=\"and others\"/><label prefix=\" \"/>{substitute}</names>",
                d.of(NAMES),
                d.of(&["text", "symbol", ""]),
                d.of(&["long", "short", "count"]),
                d.of(&["0", "1", "3", "-1", "99999999999999999999", "x"]),
                d.of(&["0", "1", "2", "9", "18446744073709551615"]),
                d.of(&["true", "false"]),
                quoted(d.of(&["", ".", ". ", "\u{fdd1}", "三"])),
                d.of(&["all", "first", ""]),
                d.of(&["always", "never", "contextual", "after-inverted-name"]),
            )
        }
        7 => format!(
            "<choose><if {}=\"{}\" match=\"{}\">{}</if><else-if disambiguate=\"true\">{}</else-if><else>{}</else></choose>",
            d.of(&["variable", "is-numeric", "type", "position", "locator", "is-uncertain-date"]),
            d.of(&["title", "page issued", "book", "ibid", "near-note", "issued", "locator", ""]),
            d.of(&["any", "all", "none", "nand"]),
            kids(d),
            kids(d),
            kids(d)
        ),
        _ => format!("<group{style}>{}</group>", kids(d)),
    }
}
fn style(d: &mut Dice) -> String {
    let area = |d: &mut Dice, name: &str| {
        let sort = if d.roll(2) == 0 {
            format!(
                "<sort><key variable=\"{}\" sort=\"{}\"/><key macro=\"m\" names-min=\"{}\" names-use-first=\"1\"/></sort>",
                d.of(&["author", "issued", "citation-number", "title", "page", ""]),
                d.of(&["ascending", "descending"]),
                d.of(&["0", "1", "99999999999999"])
            )
        } else {
            String::new()
        };
        let layout = (0..1 + d.roll(4)).map(|_| node(d, 0)).collect::<String>();
        format!(
            "<{name} collapse=\"{}\" disambiguate-add-givenname=\"true\" disambiguate-add-names=\"{}\" disambiguate-add-year-suffix=\"{}\" givenname-disambiguation-rule=\"{}\" cite-group-delimiter=\"{}\" after-collapse-delimiter=\"{}\" near-note-distance=\"{}\" subsequent-author-substitute=\"{}\" subsequent-author-substitute-rule=\"{}\" second-field-align=\"{}\" entry-spacing=\"{}\">{sort}<layout{}>{layout}</layout></{name}>",
            d.of(&["citation-number", "year", "year-suffix", "year-suffix-ranged", "x"]),
            d.of(&["true", "false"]),
            d.of(&["true", "false"]),
            d.of(&["all-names", "primary-name", "by-cite", "all-names-with-initials", "x"]),
            quoted(d.of(TEXTS)),
            quoted(d.of(TEXTS)),
            d.of(&["0", "5", "99999999999999999999999"]),
            quoted(d.of(TEXTS)),
            d.of(&["complete-all", "complete-each", "partial-each", "partial-first", "x"]),
            d.of(&["flush", "margin", ""]),
            d.of(&["0", "3", "-4", "99999999999999999999"]),
            attributes(d)
        )
    };
    let m = node(d, 4);
    format!(
        "<style class=\"{}\" page-range-format=\"{}\" demote-non-dropping-particle=\"{}\"><macro name=\"m\">{m}</macro>{}{}</style>",
        d.of(&["note", "in-text"]),
        d.of(&["expanded", "minimal", "minimal-two", "chicago", "chicago-15", "chicago-16", "x"]),
        d.of(&["never", "sort-only", "display-and-sort"]),
        area(d, "citation"),
        area(d, "bibliography"),
    )
}
fn date(d: &mut Dice) -> Value {
    let part = |d: &mut Dice| match d.roll(9) {
        0 => json!(i64::MIN),
        1 => json!(i64::MAX),
        2 => json!(u64::MAX),
        3 => json!(1e300),
        4 => json!(d.of(TEXTS)),
        5 => Value::Null,
        6 => json!(-(d.roll(3000) as i64)),
        _ => json!(d.roll(2100)),
    };
    match d.roll(8) {
        0 => json!({ "raw": d.of(TEXTS) }),
        1 => json!({ "literal": d.of(TEXTS), "circa": true }),
        2 => json!(d.of(&[
            "99999999999999999999",
            "31/12/2020",
            "0/0/0",
            "2020-99-99",
            "-",
            "/",
            "2020/",
            "~2020?",
            "maio"
        ])),
        3 => json!({ "date-parts": [], "season": part(d) }),
        4 => json!({ "date-parts": [[part(d)], [part(d), part(d), part(d)]] }),
        5 => json!({ "date-parts": [[]] }),
        6 => json!([[[]]]),
        _ => json!({ "date-parts": [[part(d), part(d), part(d), part(d)]], "season": d.of(TEXTS) }),
    }
}
fn work(d: &mut Dice, id: usize) -> Value {
    let mut out = Map::new();
    out.insert("id".into(), json!(format!("w{id}")));
    out.insert("type".into(), json!(d.of(&["book", "chapter", "article-journal", "legal_case", "review", "x", ""])));
    for field in FIELDS {
        if d.roll(3) == 0 {
            let value = match d.roll(12) {
                0 => json!(d.roll(9999)),
                1 => json!([d.of(TEXTS)]),
                2 => json!({ "a": 1 }),
                _ => json!(format!("{}{}", d.of(TEXTS), d.of(TEXTS))),
            };
            out.insert((*field).into(), value);
        }
    }
    for role in ["author", "editor", "translator", "reviewed-author"] {
        if d.roll(2) == 0 {
            let person = |d: &mut Dice| match d.roll(6) {
                0 => json!({ "literal": d.of(TEXTS) }),
                1 => json!(d.of(TEXTS)),
                2 => json!({ "given": d.of(TEXTS), "suffix": d.of(TEXTS) }),
                _ => json!({ "family": d.of(TEXTS), "given": d.of(TEXTS), "non-dropping-particle": d.of(TEXTS),
                    "dropping-particle": d.of(TEXTS), "suffix": d.of(TEXTS), "comma-suffix": d.roll(2) == 0 }),
            };
            let people = (0..d.roll(5)).map(|_| person(d)).collect::<Vec<_>>();
            out.insert(role.into(), json!(people));
        }
    }
    for field in ["issued", "accessed", "original-date"] {
        if d.roll(2) == 0 {
            out.insert(field.into(), date(d));
        }
    }
    Value::Object(out)
}
fn clusters(d: &mut Dice, works: usize) -> Vec<Cluster> {
    (0..d.roll(7))
        .map(|i| Cluster {
            items: (0..d.roll(5))
                .map(|_| Cite {
                    id: format!("w{}", d.roll(works + 1)),
                    locator: d.of(TEXTS).into(),
                    label: d.of(&["", "page", "chapter", "sub verbo", "x"]).into(),
                    prefix: d.of(TEXTS).into(),
                    suffix: d.of(TEXTS).into(),
                    suppress_author: d.roll(4) == 0,
                })
                .collect(),
            narrative: d.roll(4) == 0,
            note_index: if d.roll(5) == 0 { d.roll(3) } else { i + 1 },
        })
        .collect()
}
/// The signs that the processor sets in a text do not leave it.
fn clean(out: &Output, what: &str) {
    let entries = out.bibliography.entries.iter().flat_map(|e| [&e.label, &e.body]);
    for text in out.citations.iter().chain(entries) {
        assert!(!text.plain().contains(|c| matches!(c, '\u{fdd0}'..='\u{fdef}')), "{what}: {:?}", text.plain());
    }
}
fn rounds(own: usize) -> usize {
    std::env::var("POSTEXT_CSL_ROUNDS").ok().and_then(|n| n.parse().ok()).unwrap_or(own)
}

#[test]
fn any_work_in_a_bundled_style_has_a_result() {
    let (styles, locales) = (styles().collect::<Vec<_>>(), locales().collect::<Vec<_>>());
    for seed in 1..=rounds(400) {
        let mut d = Dice((seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1);
        let (style, tag) = (d.of(&styles), d.of(&locales));
        let works = (0..1 + d.roll(8)).map(|i| work(&mut d, i)).collect::<Vec<_>>();
        let options = Options { collapse_ranges: Some(d.roll(2) == 0), unnumbered_notes: d.roll(2) == 0 };
        let processor = Processor::new(style, tag).unwrap().with_options(options);
        let clusters = clusters(&mut d, works.len());
        let out = processor.process(&works, &clusters, None).unwrap();
        assert_eq!(out.citations.len(), clusters.len());
        clean(&out, &format!("seed {seed}, {}, {tag}", style));
    }
}
#[test]
fn any_style_has_a_result_or_an_error() {
    let mut read = 0;
    let rounds = rounds(400);
    for seed in 1..=rounds {
        let mut d = Dice((seed as u64).wrapping_mul(0xd134_2543_de82_ef95) | 1);
        let xml = style(&mut d);
        let Ok(processor) = Processor::new(&xml, d.of(&["en-US", "fr-FR", "zh-CN", "ar"])) else {
            continue;
        };
        read += 1;
        let works = (0..1 + d.roll(6)).map(|i| work(&mut d, i)).collect::<Vec<_>>();
        let clusters = clusters(&mut d, works.len());
        if let Ok(out) = processor.process(&works, &clusters, None) {
            clean(&out, &format!("seed {seed}, {xml}"));
        }
    }
    assert!(read * 2 > rounds, "{read} styles of {rounds} were read");
}
fn cited(id: String) -> Cluster {
    Cluster { items: vec![Cite::new(id)], narrative: false, note_index: 1 }
}
#[test]
fn macros_that_double_at_each_step_end() {
    let macros = (0..40)
        .map(|i| {
            let next = if i == 39 {
                "<text variable=\"title\"/>".into()
            } else {
                format!("<text macro=\"m{}\"/>", i + 1).repeat(2)
            };
            format!("<macro name=\"m{i}\">{next}</macro>")
        })
        .collect::<String>();
    for area in [
        "<sort><key macro=\"m0\"/></sort><layout><text variable=\"title\"/></layout>",
        "<layout><text macro=\"m0\"/></layout>",
    ] {
        let xml = format!("<style>{macros}<citation>{area}</citation><bibliography>{area}</bibliography></style>");
        if let Ok(processor) = Processor::new(&xml, "en-US") {
            for item in [json!({ "id": "a", "title": "T" }), json!({ "id": "a" })] {
                let clusters =
                    [Cluster { items: vec![Cite::new("a"), Cite::new("a")], narrative: false, note_index: 1 }];
                assert!(processor.process(&[item], &clusters, None).is_err());
            }
        }
    }
}
#[test]
fn long_lists_and_fields_end() {
    // Eight works of one collaboration, whose lists differ at the end.
    let people = (0..200).map(|i| json!({ "family": "Kim", "given": format!("J{i}") })).collect::<Vec<_>>();
    let one = (0..200)
        .map(|i| json!({ "id": format!("w{i}"), "type": "book", "title": "T", "author": [{ "family": "Kim", "given": "J" }], "issued": { "date-parts": [[2000]] } }))
        .collect::<Vec<_>>();
    let many =
        (0..8).map(|i| json!({ "id": format!("w{i}"), "title": "T", "author": people[..200 - i] })).collect::<Vec<_>>();
    let long = vec![json!({ "id": "w0", "title": "\"a <i>b' ".repeat(1_000), "publisher": "((".repeat(1_000) })];
    for style in styles() {
        let processor = Processor::new(style, "en-US").unwrap();
        for works in [&one, &many, &long] {
            let clusters = (0..works.len()).map(|i| cited(format!("w{i}"))).collect::<Vec<_>>();
            let out = processor.process(works, &clusters, None).unwrap();
            assert_eq!(out.bibliography.entries.len(), works.len(), "{style}");
        }
    }
}
