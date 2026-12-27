//! A generated project with the kinds of content that books mix. The same
//! number of pages always gives the same project, and no two sections have
//! the same text, so that no paragraph is measured for another one.
use serde_json::{Value, json};
use std::{collections::BTreeMap, fmt::Write, sync::Arc};

const WORDS: [&str; 48] = [
    "river", "carries", "fine", "sand", "along", "the", "bank", "where", "older", "houses", "stand", "and", "road",
    "turns", "north", "before", "winter", "some", "gardens", "remain", "open", "until", "evening", "people", "measure",
    "height", "of", "water", "with", "a", "long", "wooden", "rule", "every", "morning", "they", "write", "down",
    "number", "in", "small", "book", "that", "hangs", "beside", "door", "of", "mill",
];
/// Sections that fill one page of this design, from books of 100 to 5,000.
const PER_PAGE: f64 = 1.59;
const SECTIONS: usize = 16;

struct Text(u64);
impl Text {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (self.0 >> 33) as usize % n
    }
    /// A passage of `n` words with sentences, and some of them in italics or bold.
    fn words(&mut self, n: usize) -> String {
        let mut out = String::new();
        let mut first = true;
        for i in 0..n {
            let word = WORDS[self.below(WORDS.len())];
            if i > 0 {
                out.push(' ');
            }
            let end = i + 1 == n || i % 13 == 12;
            match self.below(40) {
                0 if !first => _ = write!(out, "*{word}*"),
                1 if !first => _ = write!(out, "**{word}**"),
                _ if first => {
                    out.extend(word.chars().next().unwrap().to_uppercase());
                    out.push_str(&word[1..]);
                }
                _ => out.push_str(word),
            }
            if end {
                out.push('.');
            }
            first = end;
        }
        out
    }
}

fn drawing(n: usize) -> String {
    let bars: String = (0..8)
        .map(|i| {
            let h = 20 + (n * 37 + i * 53) % 90;
            format!("<rect x=\"{}\" y=\"{}\" width=\"30\" height=\"{h}\" fill=\"#476a5c\"/>", 10 + i * 38, 130 - h)
        })
        .collect();
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"320\" height=\"140\" viewBox=\"0 0 320 140\">{bars}</svg>"
    )
}

pub fn project(pages: usize) -> BTreeMap<String, Arc<[u8]>> {
    let sections = ((pages as f64 * PER_PAGE).round() as usize).max(1);
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    let mut resources: Vec<Value> = vec![];
    let mut chapters = vec![json!({"file": "contents.md", "title": "Contents"})];
    let bytes = |s: String| -> Arc<[u8]> { s.into_bytes().into() };
    files.insert("contents.md".into(), bytes("# Contents\n\n:::toc{levels=\"1\"}\n:::\n".into()));
    for (c, first) in (0..sections).step_by(SECTIONS).enumerate() {
        let mut text = Text(c as u64 + 1);
        let mut s = format!("# Chapter {}\n\n", c + 1);
        for n in first..(first + SECTIONS).min(sections) {
            let mut set = |least: usize, more: usize| {
                let count = least + text.below(more);
                text.words(count)
            };
            let _ = write!(s, "## Survey {}\n\n{}[^n{n}]\n\n{}\n\n", n + 1, set(60, 60), set(40, 90));
            match n % 8 {
                0 => _ = write!(s, "- {}\n- {}\n- {}\n\n", set(5, 20), set(5, 20), set(5, 20)),
                1 => _ = write!(s, "As :ref{{id=\"t{n}\"}} shows, {}\n\n", set(20, 30)),
                2 => _ = write!(s, "> {}\n\n", set(25, 25)),
                3 => _ = write!(s, "$$\\int_0^{{{n}}} x^2 \\, dx = \\frac{{{n}^3}}{{3}}$$\n\n"),
                4 => {
                    _ = write!(
                        s,
                        ":::callout{{title=\"Note {n}\"}}\n{}\n\n1. {}\n2. {}\n:::\n\n",
                        set(20, 30),
                        set(5, 9),
                        set(5, 9)
                    )
                }
                5 => _ = write!(s, "In :ref{{id=\"d{n}\"}} the height changes. {}\n\n", set(20, 30)),
                6 => _ = write!(s, "```\nlet height = {n};\nlet width = height * 2;\nprint(width + {n});\n```\n\n"),
                _ => {
                    _ = write!(
                        s,
                        "### A detail of {n}\n\nWith $h_{{{n}}} = \\sqrt{{x + {n}}}$ the rule is short. {}\n\n",
                        set(15, 30)
                    )
                }
            }
            let _ = write!(s, "{}\n\n[^n{n}]: {}\n\n", set(50, 80), set(8, 14));
            if n % 8 == 1 {
                let cell = |t: String| json!({"content": t});
                let mut rows = vec![json!([cell("Place".into()), cell("Height".into()), cell("Remarks".into())])];
                for r in 0..5 {
                    rows.push(json!([cell(format!("Mill {r}")), cell(format!("{}", n * 7 + r)), cell(set(3, 6))]));
                }
                resources.push(json!({"kind": "table", "typeId": "table", "id": format!("t{n}"), "caption": set(5, 6),
                    "table": {"model": {"headerRowCount": 1, "rows": rows}}}));
            }
            if n % 8 == 5 {
                let file = format!("resources/d{n}.svg");
                resources.push(json!({"kind": "svg", "typeId": "figure", "id": format!("d{n}"), "caption": set(5, 6),
                    "altText": "Bars of eight heights", "svg": {"fileId": file, "width": 320, "height": 140}}));
                files.insert(file, bytes(drawing(n)));
            }
        }
        let file = format!("chapter-{}.md", c + 1);
        chapters.push(json!({"file": file, "title": format!("Chapter {}", c + 1)}));
        files.insert(file, bytes(s));
    }
    let manifest = json!({"id": "mixed", "name": "Mixed", "version": 2, "locale": "en",
        "configVersion": postext_engine::CONFIG_VERSION, "chapters": chapters, "resources": resources,
        "config": {"bodyText": {"fontFamily": "EB Garamond"}, "layout": {"layoutType": "double"}}});
    files.insert("preset.json".into(), bytes(manifest.to_string()));
    files
}
