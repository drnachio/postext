//! A decorative pattern has a real font mapping and an empty reading.
#![cfg(feature = "pdf")]
#[path = "pdf/streams.rs"]
mod streams;
use postext_engine::{Chapter, Document, Engine, Format};
use serde_json::json;

const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");

fn check(markdown: &str, pattern: &str, expected: &[&str]) {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let config = json!({
        "header":{"elements":[]},"footer":{"elements":[]},
        "bodyText":{"fontFamily":"EB Garamond","tabStops":[{"position":"80%","leader":pattern}]},
        "toc":{"leader":{"char":pattern}},
        "pdfGeneration":{"conformance":["pdfa-2u","pdfua-1"]}
    });
    let doc = Document::book("Types", "en", vec![Chapter::new("x.md", "", markdown)], config).unwrap();
    let view = engine.compose(&doc).unwrap();
    let mut count = 0;
    for (_, line) in view.pages().flat_map(|p| p.lines()) {
        for run in line.line.runs.iter().filter(|r| r.is_leader()) {
            assert_eq!(line.line.run_text(run), Some(""));
            assert!(line.line.run_glyphs(run).unwrap().iter().all(|g| g.cluster == g.cluster_end));
            count += 1;
        }
    }
    assert!(count > 0);
    let bytes = view.export(Format::Pdf).unwrap().bytes;
    // The test writer emits a direct length and optional Flate filter.
    // Read content and font maps independently from the VDT.
    let mut maps = String::new();
    let mut empty = 0;
    streams::visit(&bytes, |text| {
        if text.contains("begincmap") {
            maps.push_str(text);
        }
        empty += text.matches("/ActualText ()").count();
    });
    assert!(empty > 0);
    for reading in expected {
        assert!(maps.contains(&format!("> <{reading}>")), "{pattern} lacks {reading} in {maps}");
    }
}

#[test]
fn the_only_en_dash_is_a_tab_leader() {
    check("Tea :tab 12", "–", &["2013"]);
}

#[test]
fn an_unusual_contents_leader_keeps_its_font_reading() {
    check(":::toc\n\n# River", "·", &["00B7"]);
}

#[test]
fn mixed_leaders_and_ordinary_text_can_use_the_same_font() {
    check("Tea :tab 12\n\nEast – West", "· – ", &["00B7", "2013", "0020"]);
}

#[test]
fn shaped_ligatures_map_to_the_leader_cluster() {
    check("Tea :tab 12", "fi ", &["00660069", "0020"]);
}

/// Without a space, a title that ends in a figure would run into the page.
#[test]
fn the_page_of_a_contents_row_is_read_apart_from_its_title() {
    // One glyph has the space in the map of the font.
    check(":::toc\n\n# River 2024", "·", &["00B7", "00200033"]);
}
