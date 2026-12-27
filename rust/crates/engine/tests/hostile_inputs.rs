//! Damaged projects, manuscripts, Word files, InDesign files and compact
//! documents. Each reader has to refuse them or read what is left. The files
//! and the changes come from a seed, so a failure can be read again.
#![cfg(feature = "publication")]
use postext_engine::{
    Chapter, Document, Engine, ExportOptions, Format, Limits, OpenOptions, Parser, Source,
    publication::{idml, word},
};
use postext_layout::vdt::compact;
use serde_json::json;
use std::sync::LazyLock;

#[path = "common/hostile.rs"]
mod hostile;
use hostile::{Random, damage, endure};

const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const FRAME: &[u8] = include_bytes!("../../layout/tests/data/edge.pvdt");
const IDML: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../packages/postext-idml/src/__fixtures__/");

/// Every construction of a manuscript that the parser tells from text.
const TEXT: &str = r##"---
title: "A title"
author: [One, Two]
---

# Heading {#first style="wide"}

A paragraph with *slanted*, **bold**, `code`, ~~struck~~ and $x^2_{i}$ words[^a], a [link](https://example.org "T"),
:chip[key]{style=k}, :ref{id="first"}, :ruby[base]{rt=read}, {base|one|two}, [@smith2020, p. 3] and :index[term]{term="a!b"}.

[^a]: The note, with [@jones].

:::callout{title="Box" style=plain}
- One
  - Two

    > Quoted
1. Three
2) Four

::::verse
A line
another::::
:::

| A | B |
| :-- | --: |
| 1 \| 2 | :tab |

```mermaid {caption="Flow"}
graph LR; A[One] --> B{Two}
```

~~~rust {callouts}
let y = 2; // <1>
~~~

$$
\frac{a}{\sqrt[3]{b}} \begin{matrix} 1 & 2 \\ 3 & 4 \end{matrix}
$$

:::exercise{type=fill}
1. Choose [[red|(blue)|green]]{mark=circle}.
:::

![Alt](map.svg){#map width=50%}

:::comic
panel: one
Ana: Hello! {balloon=shout}
:::

::resource{id="hours"}
:::toc{levels=2}
:::
النص العربي 漢字かな 😀
"##;
const WORDS: &[&str] = &[
    "\n",
    "\r\n",
    "\n\n",
    "    ",
    "\t",
    ":::",
    "::::",
    ":::callout\n",
    "\n:::\n",
    "```",
    "~~~",
    "$$",
    "$",
    "**",
    "*",
    "_",
    "`",
    "[",
    "]",
    "(",
    ")",
    "{",
    "}",
    "[[",
    "]]",
    "|",
    "\n| a | b |\n| - | - |\n",
    "> ",
    "- ",
    "  - ",
    "1. ",
    "# ",
    "[^a]",
    "[^a]: ",
    "[@",
    "]{",
    "{#",
    "\\",
    "\\frac{",
    "\\begin{matrix}",
    "\\left(",
    "^{",
    "_{",
    ":ref{id=",
    ":ruby[",
    ":warichu[",
    ":chip[",
    ":index[",
    ":::if{",
    "---\n",
    "<!--",
    "-->",
    "\"",
    "'",
    "=",
    "\0",
    "\u{feff}",
    "\u{202e}",
    "\u{301}",
    "\u{ad}",
    "\u{a0}",
    "\u{85}",
    "\u{3000}",
    "\u{b}",
    "\u{2028}",
    "😀",
    "漢",
    "ن",
    "&amp;",
    "<b>",
    "::::page{template=a}\n",
    "::::\n",
    ":::page\n",
    ":::figure{resource=r}\n",
    "::label[",
    "::caption[",
    "::bank[",
    "::section",
    "::resource{id=\"r\"}\n",
    ":::exercise\n",
    ":::solution\n",
    ":::verse\n",
    ":::references\n",
    ":::terms\n",
    ":::when{pdf}\n",
    ":::space\n",
];
const MARKUP: &[&str] = &[
    "<",
    ">",
    "</",
    "/>",
    "=\"",
    "\"",
    "&",
    "&amp;",
    "&#x0;",
    "&#x110000;",
    "<![CDATA[",
    "]]>",
    "<!--",
    "<?xml version=\"1.0\"?>",
    "<a>",
    "</a>",
    "<w:p>",
    "</w:p>",
    "<w:r>",
    "<w:tbl>",
    "<w:tr>",
    "<w:tc>",
    "<w:ins>",
    "w:val=\"-1\"",
    "w:val=\"99999999999\"",
    "0",
    "-1",
    "1e999",
    "NaN",
    "true",
    "null",
    "{",
    "}",
    "[",
    "]",
    ",",
    ":",
    "\\u0000",
    "../",
    "u1",
    "$ID/",
    " ",
];

fn engine() -> Engine {
    let mut e = Engine::new();
    for family in ["EB Garamond", "Open Sans"] {
        e.register_font(family, ROMAN).unwrap();
    }
    e.options_mut().max_pages = 60;
    e.options_mut().threads = 1;
    e
}
/// Far under what an application allows, so that a small file that says it
/// is a large one is refused.
fn limits() -> Limits {
    Limits { file_bytes: 8 << 20, total_bytes: 16 << 20, manifest_bytes: 2 << 20, ..Limits::default() }
}

/// A ZIP damaged from outside, or one of whose members is damaged and which
/// is then closed again with the right checksums.
fn damage_zip(random: &mut Random, data: &[u8], words: &[&str]) -> Vec<u8> {
    let mut copy = data.to_vec();
    if random.below(4) == 0 {
        damage(random, &mut copy, &[]);
        return copy;
    }
    let mut members = postext_compress::unzip(data, 64 << 20).unwrap();
    for _ in 0..=random.below(2) {
        let at = random.below(members.len());
        match random.below(12) {
            0 => drop(members.remove(at)),
            1 => {
                let name = members[random.below(members.len())].name.clone();
                members[at].name = name;
            }
            _ => damage(random, &mut members[at].data, words),
        }
        if members.is_empty() {
            break;
        }
    }
    let entries: Vec<_> = members
        .iter()
        .map(|m| postext_compress::ZipEntryInput { name: &m.name, data: &m.data, level: 1, dos_time: 0, dos_date: 0 })
        .collect();
    postext_compress::zip(&entries)
}

/// A file with text, tables, notes and formulas, written by the engine.
fn written(format: Format) -> Vec<u8> {
    let text = TEXT.split(":::comic").next().unwrap().replace("![Alt](map.svg){#map width=50%}", "");
    let doc = Document::book("Book", "en", vec![Chapter::new("a.md", "A", text)], json!({})).unwrap();
    engine()
        .compose(&doc)
        .unwrap()
        .export_with(format, &ExportOptions::default(), &Default::default(), |_| {})
        .unwrap()
        .bytes
        .to_vec()
}

fn manuscript(random: &mut Random) -> Vec<u8> {
    let mut text = TEXT.as_bytes().to_vec();
    // Often a part alone, which reaches deeper into one construction.
    if random.below(2) == 0 {
        let parts: Vec<_> = TEXT.split("\n\n").collect();
        let at = random.below(parts.len());
        text = parts[at..(at + 1 + random.below(3)).min(parts.len())].join("\n\n").into_bytes();
    }
    damage(random, &mut text, WORDS);
    text
}

/// Write damaged manuscripts for `migration/parse-host.mjs` and the example
/// `parse_probe`, whose blocks `migration/parse-diff.py` compares:
/// `POSTEXT_HOSTILE_WRITE=file cargo test … write_manuscripts -- --ignored`.
#[test]
#[ignore = "writes a file"]
fn write_manuscripts() {
    let number = |key: &str| std::env::var(key).ok().and_then(|s| s.parse::<u64>().ok());
    let first = number("POSTEXT_HOSTILE_SEED").unwrap_or(0);
    let mut lines = String::new();
    for seed in first..first + number("POSTEXT_HOSTILE_COUNT").unwrap_or(5000) {
        let text = manuscript(&mut hostile::random(seed));
        let text = String::from_utf8_lossy(&text);
        let chapter = json!({"file": seed.to_string(), "markdown": text});
        lines +=
            &json!({"file": "damaged", "request": "", "config": {"locale": "en"}, "chapters": [chapter]}).to_string();
        lines.push('\n');
    }
    // Node takes this character for the end of a line.
    let lines = lines.replace('\u{2028}', "\\u2028").replace('\u{2029}', "\\u2029");
    std::fs::write(std::env::var("POSTEXT_HOSTILE_WRITE").unwrap(), lines).unwrap();
}

#[test]
fn damaged_manuscripts() {
    let engine = engine();
    endure("manuscript", 400, 256, manuscript, move |bytes| {
        let text = String::from_utf8_lossy(bytes);
        let source = Source::new(&*text);
        let parsed = Parser::new().read(0, &source, &json!({"locale": "en"})).unwrap();
        // Whatever was read lies inside the text and in its order.
        let mut last = 0;
        for index in 0..parsed.len() {
            let range = parsed.range(index).unwrap();
            assert!(
                last <= range.start.utf8 && range.end.utf8 <= source.len().utf8 && range.start.utf8 <= range.end.utf8
            );
            assert!(source.at_byte(range.start.utf8).is_ok() && source.at_byte(range.end.utf8).is_ok());
            last = range.start.utf8;
        }
        if let Ok(doc) = Document::book("Book", "en", vec![Chapter::new("a.md", "A", &*text)], json!({})) {
            let _ = engine.compose(&doc);
        }
    });
}

#[test]
fn damaged_projects() {
    let engine = engine();
    endure(
        "project",
        300,
        256,
        |random| damage_zip(random, BOOK, MARKUP),
        move |bytes| {
            let options = OpenOptions { limits: limits(), ..OpenOptions::default() };
            let Ok(doc) = options.open(bytes.into()) else { return };
            let _ = doc.resolved_styles();
            let _ = engine.compose(&doc);
        },
    );
}

#[test]
fn damaged_word_files() {
    static FILE: LazyLock<Vec<u8>> = LazyLock::new(|| written(Format::Docx));
    LazyLock::force(&FILE);
    endure(
        "word",
        400,
        256,
        |random| damage_zip(random, &FILE, MARKUP),
        |bytes| {
            let options = word::ReadOptions { limits: limits(), xml_nodes: 200_000, ..Default::default() };
            for review_map in [true, false] {
                let options = word::ReadOptions { review_map, ..options };
                if let Ok(file) = word::WordDocument::open_with(bytes, &options, &Default::default()) {
                    let _ = file.import(&word::ImportOptions::default());
                }
            }
        },
    );
}

#[test]
fn damaged_indesign_files() {
    let mut files: Vec<_> = ["reference", "corpus/tables", "corpus/links-notes", "corpus/cjk-rtl"]
        .map(|name| std::fs::read(format!("{IDML}{name}.idml")).unwrap())
        .into();
    files.push(written(Format::Idml));
    endure(
        "indesign",
        200,
        256,
        move |random| {
            let file = random.below(files.len());
            damage_zip(random, &files[file], MARKUP)
        },
        |bytes| {
            let limits = idml::Limits {
                max_total_bytes: 32 << 20,
                max_part_bytes: 8 << 20,
                max_nodes: 200_000,
                ..Default::default()
            };
            if let Ok(doc) = idml::Document::read_with(bytes, limits, &Default::default()) {
                let _ = doc.import(&idml::import::Options::default());
            }
        },
    );
}

#[test]
fn damaged_compact_documents() {
    endure(
        "compact",
        20_000,
        64,
        |random| {
            let mut frame = FRAME.to_vec();
            damage(random, &mut frame, &[]);
            // Without its checksum the damage reaches the reader of values.
            if frame.len() > 8 && random.below(8) != 0 {
                frame[6] &= !(postext_layout::vdt::PVDT_FLAG_CHECKSUM as u8);
            }
            frame
        },
        |bytes| {
            let limits = compact::Limits { materialized_bytes: 32 << 20, ..Default::default() };
            if let Ok(frame) = compact::Frame::open_with_limits(bytes, limits) {
                for n in 0..frame.page_count().min(4) {
                    let _ = frame.page(n);
                }
                for n in 0..frame.block_count().min(4) {
                    let _ = frame.block(n);
                }
            }
            if let Ok(value) = compact::decode_with_limits(bytes, limits) {
                // What was read can be written and read again.
                let again = compact::encode(&value).unwrap();
                assert_eq!(compact::encode(&compact::decode(&again).unwrap()).unwrap(), again);
            }
        },
    );
}

/// The tables of a damaged font can name glyphs from 900 to 20. The shaper
/// takes such a range as it does in a release.
#[test]
fn ranges_of_glyphs_that_end_before_they_start() {
    let mut font = ROMAN.to_vec();
    let word = |font: &[u8], at: usize| u16::from_be_bytes([font[at], font[at + 1]]);
    let long = |font: &[u8], at: usize| u32::from_be_bytes(font[at..at + 4].try_into().unwrap()) as usize;
    let tables: Vec<_> = (0..usize::from(word(&font, 4)))
        .map(|i| 12 + 16 * i)
        .filter(|&at| [&b"GSUB"[..], b"GPOS"].contains(&&font[at..at + 4]))
        .map(|at| long(&font, at + 8)..long(&font, at + 8) + long(&font, at + 12))
        .collect();
    assert_eq!(tables.len(), 2);
    let mut turned = 0;
    for table in tables {
        for at in table.clone().step_by(2) {
            // A coverage in ranges: its format, their number, and for each
            // one its first glyph, its last glyph and the glyphs before it.
            let count = usize::from(word(&font, at));
            if at < table.start + 2 || word(&font, at - 2) != 2 || count == 0 || at + 2 + 6 * count > table.end {
                continue;
            }
            let ranges: Vec<_> =
                (0..count).map(|i| [0, 2, 4].map(|n| usize::from(word(&font, at + 2 + 6 * i + n)))).collect();
            let mut before = 0;
            let coverage = ranges.iter().all(|&[first, last, index]| {
                let sound = first <= last && index == before;
                before += (last + 1).saturating_sub(first);
                sound
            });
            if coverage && ranges[0][1] > ranges[0][0] + 16 {
                font[at + 2..at + 6].rotate_left(2);
                turned += 1;
            }
        }
    }
    assert!(turned > 0);
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", font).unwrap();
    let chapter = Chapter::new("a.md", "A", "An office of five affable *waffles*.");
    let doc = Document::book("A", "en", vec![chapter], json!({})).unwrap();
    assert_eq!(engine.compose(&doc).unwrap().pages().count(), 1);
}
