//! The number beside a line of code leads to its explanation, and a mention
//! of the number to the line, in every reader format.
#![cfg(feature = "publication")]
#[path = "common/words.rs"]
mod words;
use postext_compress::unzip;
use postext_engine::{CONFIG_VERSION, Chapter, Engine, Format, OpenOptions};
use serde_json::json;
use std::collections::BTreeMap;

const ALL: [Format; 4] = [Format::Html, Format::HtmlReflowable, Format::Epub, Format::EpubFixed];

/// The documents of the book by the name that links use.
fn documents(markdown: &str, format: Format) -> BTreeMap<String, String> {
    let mut engine = Engine::new();
    for font in [
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf")[..],
        &include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400i.ttf")[..],
    ] {
        engine.register_font("EB Garamond", font).unwrap();
    }
    let manifest = json!({"version":1,"id":"code","name":"Code","locale":"en","configVersion":CONFIG_VERSION,
        "markdown":"one.md","config":{"codeStyle":{"fontFamily":"EB Garamond","callouts":{"enabled":true}},
            "page":{"width":{"value":10,"unit":"cm"},"height":{"value":8,"unit":"cm"}}}});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", markdown)], Default::default())
        .unwrap();
    let bytes = engine.compose(&doc).unwrap().export(format).unwrap().bytes;
    if matches!(format, Format::Html | Format::HtmlReflowable) {
        return BTreeMap::from([(String::new(), words::joined(&String::from_utf8(bytes).unwrap()))]);
    }
    let parts = unzip(&bytes, 0).unwrap().into_iter();
    parts
        .map(|p| (String::from_utf8(p.name).unwrap(), p.data))
        .filter(|(name, _)| name.ends_with(".xhtml") && !name.ends_with("nav.xhtml"))
        .map(|(name, data)| (name.rsplit('/').next().unwrap().to_owned(), String::from_utf8(data).unwrap()))
        .collect()
}

/// The tags `<a …>` of the numbers of the lines.
fn badges(docs: &BTreeMap<String, String>) -> Vec<(&str, &str)> {
    docs.iter()
        .flat_map(|(name, text)| {
            text.match_indices("<a class=\"pt-conum\"")
                .map(move |(at, _)| (name.as_str(), &text[at..at + text[at..].find('>').unwrap()]))
        })
        .collect()
}

fn href(tag: &str) -> &str {
    tag.split_once("href=\"").unwrap_or_else(|| panic!("no address in {tag}")).1.split('"').next().unwrap()
}

/// What stands from the place of this address on.
#[track_caller]
fn follow<'a>(docs: &'a BTreeMap<String, String>, from: &str, href: &str) -> &'a str {
    let (file, id) = href.split_once('#').unwrap();
    let text = &docs[if file.is_empty() { from } else { file.rsplit('/').next().unwrap() }];
    let id = format!("id=\"{id}\"");
    assert_eq!(text.matches(&id).count(), 1, "{id}");
    &text[text.find(&id).unwrap()..]
}

/// The first words of a place, without its tags.
fn words(text: &str) -> String {
    let mut inside = true;
    let plain: String = text
        .chars()
        .filter(|c| {
            let was = inside;
            inside = *c == '<' || (inside && *c != '>');
            !inside && !(was && *c == '>')
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Where a tag stands over its page, in percent from the top.
fn top(text: &str) -> f64 {
    text.split_once("top:").unwrap().1.split('%').next().unwrap().parse().unwrap()
}

const LISTING: &str = "# One\n\n\
    ```js {#lst:sum caption=\"A sum\"}\nlet total = 0; // <1>\nplain();\ntotal += 1; // <2>\n```\n\n\
    1. The start.\n2. The step.\n\n\
    See :conum[2]{of=lst:sum} and [the first](#lst:sum-1).\n";

#[test]
fn the_number_of_a_line_leads_to_its_explanation() {
    for format in ALL {
        let docs = documents(LISTING, format);
        let all = badges(&docs);
        assert_eq!(all.len(), 2, "{format:?}: {docs:?}");
        for ((file, tag), item) in all.into_iter().zip(["The start.", "The step."]) {
            assert!(tag.contains("aria-hidden=\"true\"") && tag.contains("tabindex=\"-1\""), "{tag}");
            let found = words(follow(&docs, file, href(tag)));
            let near = found.find(item).unwrap_or_else(|| panic!("{format:?}: no {item} in {found}"));
            assert!(near < 12, "{format:?}: {found}");
            assert!(!found.contains('\u{e1a0}'), "{format:?}: the number of the item is not read");
        }
    }
}

#[test]
fn a_mention_of_a_number_leads_to_its_line() {
    for format in ALL {
        let docs = documents(LISTING, format);
        let (file, text) = docs.iter().find(|(_, t)| t.contains("the first")).unwrap();
        let tail = &text[text.rfind("See").unwrap()..];
        let links: Vec<_> = tail.match_indices("<a ").map(|(at, _)| href(&tail[at..])).collect();
        assert!(links.len() == 2, "{format:?}: {links:?}");
        assert!(words(follow(&docs, file, links[0])).starts_with("total += 1;"), "{format:?}");
        assert!(words(follow(&docs, file, links[1])).starts_with("let total = 0;"), "{format:?}");
    }
}

#[test]
fn a_mention_in_a_note_leads_to_its_line() {
    let text = LISTING.replace("See ", "Said[^n]. See ")
        + "\n[^n]: Look at :conum[1] and :conum[2]{of=lst:sum} or :conum[9].\n";
    for format in ALL {
        let docs = documents(&text, format);
        let (file, page) = docs.iter().find(|(_, t)| t.contains("Look at")).unwrap();
        // The drawing of a fixed page names its lines before the text.
        let note = page.rsplit("Look at").next().unwrap().split("doc-backlink").next().unwrap();
        let note = &note[..note.rfind("<a ").unwrap()];
        let links: Vec<_> = note.match_indices("<a ").map(|(at, _)| href(&note[at..])).collect();
        assert_eq!(links.len(), 2, "{format:?}: {note}");
        assert!(words(follow(&docs, file, links[0])).starts_with("let total = 0;"), "{format:?}: {note}");
        assert!(words(follow(&docs, file, links[1])).starts_with("total += 1;"), "{format:?}: {note}");
        // A number that no line has, in a note or in the text, leads nowhere.
        for (file, text) in &docs {
            for (at, _) in text.match_indices("<a ") {
                let tag = &text[at..at + text[at..].find('>').unwrap()];
                if tag.contains('#') && !tag.contains("href=\"#\"") {
                    follow(&docs, file, href(tag));
                }
            }
        }
    }
}

#[test]
fn a_fixed_page_has_its_numbers_beside_their_lines() {
    for format in [Format::Html, Format::EpubFixed] {
        let docs = documents(LISTING, format);
        let text = docs.values().find(|t| t.contains("class=\"pt-conum\"")).unwrap();
        let lines: Vec<_> = text.match_indices("n1\" style").chain(text.match_indices("n2\" style")).collect();
        for ((_, tag), (at, _)) in badges(&docs).into_iter().zip(lines) {
            assert!((top(tag) - top(&text[at..])).abs() < 2., "{format:?}: {tag}");
        }
    }
}

#[test]
fn without_a_name_or_an_explanation_there_is_no_link() {
    let nameless = LISTING.replace("#lst:sum ", "");
    let alone = "```js {#lst:x}\none(); // <1>\n```\n\nWords.\n";
    for text in [&*nameless, alone] {
        for format in ALL {
            let docs = documents(text, format);
            assert!(badges(&docs).is_empty(), "{format:?}");
            if matches!(format, Format::Epub | Format::HtmlReflowable) {
                assert!(
                    docs.values().any(|t| t.contains("<span class=\"pt-conum\" aria-hidden=\"true\"")),
                    "{format:?}"
                );
            }
        }
    }
}

#[test]
fn a_line_on_a_later_page_has_its_own_place() {
    let lines: String = (1..40).map(|n| format!("step{n}();\n")).collect();
    let text = format!(
        "# One\n\n```js {{#lst:long}}\n{lines}last(); // <1>\n```\n\n1. The end.\n\nSee :conum[1]{{of=lst:long}}.\n"
    );
    for format in ALL {
        let docs = documents(&text, format);
        let (file, page) = docs.iter().find(|(_, t)| t.contains("See ")).unwrap();
        let tail = &page[page.rfind("See ").unwrap()..];
        let found = words(follow(&docs, file, href(&tail[tail.find("<a ").unwrap()..])));
        assert!(found.starts_with("last();"), "{format:?}: {}", &found[..found.len().min(80)]);
    }
}

#[test]
fn a_link_to_the_start_of_the_document_stays() {
    for format in ALL {
        let docs = documents("# One\n\nGo [up](#) or [away](#nowhere).\n", format);
        assert!(docs.values().any(|t| t.contains("<a href=\"#\"")), "{format:?}");
        assert!(!docs.values().any(|t| t.contains("nowhere")), "{format:?}");
    }
}

#[test]
fn emphasis_that_leaves_a_link_goes_on_after_it() {
    for format in [Format::HtmlReflowable, Format::Epub] {
        let docs = documents("# One\n\nSee [a *b](https://u.org) c* now.\n", format);
        let text = docs.values().find(|t| t.contains("u.org")).unwrap();
        let line = text[text.rfind("See").unwrap()..].split("now").next().unwrap();
        assert!(line.starts_with("See <a href=\"https://u.org\""), "{line}");
        assert!(line.contains(">a <em>b</em></a> <em>c</em>"), "{line}");
    }
}
