//! Figures by what names them: their own words in each `:::figure`, the same
//! picture written twice and one that only a caption names (#2803).
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::{Format, Snapshot};
use serde_json::{Value, json};

const WORKS: &str = ":::references
- id: ann
  type: book
  title: Salt
  author: [{family: Ann, given: Mary}]
  issued: {year: 2020}
- id: bob
  type: book
  title: Iron
  author: [{family: Bob, given: Tom}]
  issued: {year: 2019}
:::

";

fn map() -> Value {
    json!({"id":"map","typeId":"figure","kind":"svg","caption":"Theirs of [@ann]","note":"Drawn for [@ann]",
        "altText":"Theirs","svg":{"fileId":"bee.svg","width":100,"height":60}})
}

fn view(text: &str, style: &str) -> Snapshot {
    pages::view(&format!("{WORKS}{text}"), json!({"citations":{"style":style}}), &[map()])
}

/// The words of a book on the web, or of all the pages of a reading book.
fn words(view: &Snapshot, format: Format) -> String {
    let bytes = view.export(format).unwrap().bytes;
    let files = if bytes.starts_with(b"PK") {
        let files = unzip(&bytes, 0).unwrap().into_iter();
        files.filter(|f| f.name.ends_with(b".xhtml")).map(|f| f.data).collect()
    } else {
        vec![bytes]
    };
    let mut inside = false;
    let all: String = files.into_iter().map(|f| String::from_utf8(f).unwrap()).collect();
    let shown = |c: &char| {
        inside = *c == '<' || inside && *c != '>';
        !inside && *c != '>'
    };
    let words: String = all.chars().filter(shown).collect();
    let alt = all.split("alt=\"").skip(1).map(|s| s.split('"').next().unwrap());
    format!("{words} {}", alt.collect::<Vec<_>>().join(" "))
}

const OWN: &str = "One [@bob] :ref{id=\"map\"}.\n\n:::figure{resource=\"map\" caption=\"Mine of [@bob]\" note=\"After [@bob, p. 3]\" alt=\"Hills\"}\n:::\n";

#[test]
fn the_words_of_a_figure_win_over_those_of_a_resource_that_cites() {
    for (style, caption, note) in [
        ("apa", "Mine of (Bob, 2019)", "After (Bob, 2019, p.\u{a0}3)"),
        ("ieee", "Mine of [1]", "After [1, p.\u{a0}3]"),
    ] {
        let view = view(OWN, style);
        let lines: Vec<_> = view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect();
        assert!(lines.iter().any(|l| l.ends_with(caption)), "{lines:?}");
        assert!(lines.iter().any(|l| l == note), "{lines:?}");
        for format in [Format::Html, Format::HtmlReflowable, Format::Epub] {
            let words = words(&view, format);
            for part in [caption, note, "Hills"] {
                assert!(words.contains(part), "{style} {format:?} lacks {part}: {words}");
            }
            assert!(!words.contains("Theirs") && !words.contains("Drawn for"), "{style} {format:?}: {words}");
        }
    }
    // Without words of its own, a figure has those of the resource.
    let plain = words(&view("One :ref{id=\"map\"}.\n", "apa"), Format::HtmlReflowable);
    assert!(plain.contains("Theirs of (Ann, 2020)") && plain.contains("Drawn for (Ann, 2020)"), "{plain}");
}

#[cfg(all(feature = "pdf", feature = "raster"))]
#[test]
fn the_description_of_a_figure_is_the_one_of_its_tag() {
    let hex = |s: &str| s.encode_utf16().map(|u| format!("{u:04X}")).collect::<String>();
    let pdf = view(OWN, "apa").export(Format::Pdf).unwrap().bytes;
    let syntax = String::from_utf8_lossy(&pdf);
    let has = |s: &str| syntax.contains(&format!("/Alt <FEFF{}", hex(s))) || syntax.contains(&format!("/Alt ({s}"));
    assert!(has("Hills") && !has("Theirs"));
}

/// 1.x gives both lines one name and prints the picture once.
#[test]
fn a_picture_written_twice_is_printed_twice() {
    let line = "![Alt](bee.svg \"One\")\n\n";
    let figures = |text: &str| {
        let view = pages::view(text, json!({}), &[]);
        view.pages().flat_map(|p| p.lines()).filter(|(_, l)| l.text().ends_with("One")).count()
    };
    assert_eq!(figures(&format!("Text.\n\n{line}More.\n\n{line}End.\n")), 2);
}

/// It is called by its type, with a question mark for its number, and it is
/// in the book, so nothing is told about its name.
#[test]
fn a_figure_that_only_a_caption_names_has_no_number() {
    let mut near = map();
    near["caption"] = json!("As :ref{id=\"far\"} and :ref{id=\"none\"} show");
    let mut far = map();
    far["id"] = json!("far");
    let view = pages::view("One :ref{id=\"map\"}.\n", json!({}), &[near, far]);
    let lines: Vec<_> = view.pages().flat_map(|p| p.lines()).map(|(_, l)| l.text().to_owned()).collect();
    assert!(lines.iter().any(|l| l.ends_with("As Fig.\u{a0}? and ? show")), "{lines:?}");
    let told: Vec<_> = view.findings().into_iter().map(|f| f.details.to_string()).collect();
    assert!(told.iter().any(|d| d.contains("\"none\"")) && !told.iter().any(|d| d.contains("\"far\"")), "{told:?}");
}
