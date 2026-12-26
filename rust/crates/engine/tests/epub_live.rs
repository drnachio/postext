//! Pages of a fixed EPUB that the reader program sets with the fonts.
#![cfg(feature = "pdf")]
use postext_compress::unzip;
use postext_engine::{CancellationToken, Chapter, Engine, ExportOptions, FontDescriptor, Format, OpenOptions};
use serde_json::{Value, json};
use std::collections::BTreeMap;

const BOOK: &str = include_str!("../../../migration/reading-book.json");
const JP: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");

type Files = BTreeMap<String, Vec<u8>>;

fn export(font: &[u8], own: impl Fn(&mut Value), embed: bool) -> Files {
    let mut face = FontDescriptor::new("Noto Serif JP");
    face.redistributable = true;
    export_as(face, font, own, embed)
}
fn export_as(face: FontDescriptor, font: &[u8], own: impl Fn(&mut Value), embed: bool) -> Files {
    let book: Value = serde_json::from_str(BOOK).unwrap();
    let mut config = book["config"].clone();
    own(&mut config);
    let manifest = json!({"name":"Ruby","version":1,"id":"ruby","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"ja","markdown":"x.md","config":config});
    let chapter = Chapter::new("x.md", "", book["markdown"].as_str().unwrap());
    let doc = OpenOptions::default().from_parts(manifest, vec![chapter], BTreeMap::new()).unwrap();
    let mut engine = Engine::new();
    engine.register_font(face, font).unwrap();
    let options = ExportOptions { embed_fonts: embed, ..ExportOptions::default() };
    let epub = engine
        .compose(&doc)
        .unwrap()
        .export_with(Format::EpubFixed, &options, &CancellationToken::default(), |_| ())
        .unwrap();
    unzip(&epub.bytes, 0).unwrap().into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data)).collect()
}
fn mode(mode: &str) -> impl Fn(&mut Value) {
    move |c| c["layout"]["writingMode"] = json!(mode)
}
fn text(files: &Files, part: &str) -> String {
    let own = files.iter().filter(|(name, _)| name.contains(part));
    own.map(|(_, bytes)| String::from_utf8_lossy(bytes)).collect()
}
fn fonts(files: &Files) -> Vec<&Vec<u8>> {
    files.iter().filter(|(n, _)| n.contains("/pages-")).map(|(_, b)| b).collect()
}
/// Spans of the page text that the reader sets.
fn live(page: &str) -> usize {
    page.matches("class=\"v v").count()
}

#[test]
fn a_page_in_japanese_is_text_across_and_down() {
    for way in ["horizontal-tb", "vertical-rl", "vertical-lr"] {
        let files = export(JP, mode(way), true);
        let page = text(&files, ".xhtml");
        assert!(live(&page) > 5, "{way}");
        assert!(!text(&files, "art/page-1").contains("<use "), "{way}: every letter is text");
        let all = fonts(&files);
        assert_eq!(all.len(), 1, "{way}");
        assert!(all[0].len() < JP.len() / 2, "{way}: only the letters used");
        assert!(text(&files, ".opf").contains("pages-1"), "{way}");
        assert!(text(&files, ".css").contains("pages-1"), "{way}");
        // The face maps each character to a glyph of its own.
        let face = ttf_parser::Face::parse(all[0], 0).unwrap();
        let ids: Vec<_> = "私先生本見書何人".chars().map(|c| face.glyph_index(c).expect("in the face").0).collect();
        let mut once = ids.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(once.len(), ids.len());
    }
}

#[test]
fn a_reading_is_drawn_out_of_the_text_to_copy() {
    let page = text(&export(JP, mode("vertical-rl"), true), ".xhtml");
    let (_, rest) = page.split_once(r#"<div class="copy rest" aria-hidden="true">"#).unwrap();
    let rest = &rest[..rest.find("</div>").unwrap()];
    assert!(rest.contains(">せ") || rest.contains(">ほ"), "{rest}");
    assert!(!rest.contains('私'));
}

#[test]
fn outlines_stay_without_a_font_to_give() {
    let kept = |files: &Files| {
        let page = text(files, ".xhtml");
        assert!(fonts(files).is_empty());
        assert_eq!(live(&page), 0);
        assert!(text(files, "art/page-1").contains("<use "));
    };
    kept(&export(JP, |_| (), false));
    // Nobody has said that the face may go to other people.
    kept(&export_as(FontDescriptor::new("Noto Serif JP"), JP, |_| (), true));
    // The same face, with a licence that forbids to cut it.
    let mut closed = JP.to_vec();
    let count = u16::from_be_bytes([closed[4], closed[5]]) as usize;
    let at = (0..count).map(|i| 12 + i * 16).find(|&i| &closed[i..i + 4] == b"OS/2").unwrap();
    let os2 = u32::from_be_bytes(closed[at + 8..at + 12].try_into().unwrap()) as usize;
    closed[os2 + 8..os2 + 10].copy_from_slice(&0x100u16.to_be_bytes());
    kept(&export(&closed, |_| (), true));
}

#[test]
fn letters_under_a_box_of_the_header_are_drawn() {
    let band = |y: i32| {
        let pt = |v: i32| json!({"value":v,"unit":"pt"});
        let band = json!({"id":"band","kind":"box","style":{"backgroundColor":{"hex":"#336699"}},"placement":
            {"anchor":{"to":"page","edge":"top-left"},"offset":{"x":pt(0),"y":pt(y)},"size":{"width":pt(300),"height":pt(20)}}});
        export(JP, |c| c["header"]["elements"] = json!([band]), true)
    };
    // At the head of the page the box is beside the text, and then over it.
    for (y, set) in [(0, true), (30, false)] {
        let files = band(y);
        let art = text(&files, "art/page-1");
        assert!(art.contains("336699"), "{y}");
        assert_eq!(live(&text(&files, ".xhtml")) > 5, set, "{y}");
        assert_eq!(!art.contains("<use "), set, "{y}");
    }
}

#[test]
fn the_number_of_threads_leaves_no_trace() {
    let one = {
        postext_engine::set_worker_limit(1);
        export(JP, mode("vertical-rl"), true)
    };
    postext_engine::set_worker_limit(8);
    assert!(one == export(JP, mode("vertical-rl"), true));
}
