//! Comic pages in the outputs that people read on a screen or edit: HTML,
//! EPUB, Word and InDesign.
#![cfg(feature = "raster")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::publication::Bitmap;
use postext_engine::{CancellationToken, Chapter, ExportOptions, Format, OpenOptions, Snapshot, publication::idml};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

const PAGE: &str = r#"# Coast

:::page{split="45 | 55"}
::panel{#one art=port}
Alex{style=thought}: Cloudy & calm.
Alex{whisper}: Hush.
caption: Meanwhile.
::panel{art=starboard}
Alex: At last.
sfx{at="78% 30%" rotate=-8}: WHAM!
:::

After the page.
"#;
const SPREAD: &str = r#":::page{spread split="25 | 50 | *" gutter=2mm}
::panel
caption: A coast.
::panel{art=port}
Alex: Beside the sea.
::panel{art=starboard}
Ben: Where?
:::"#;

fn book(text: &str, over: Value) -> Snapshot {
    let art = |id: &str, alt: &str| {
        json!({"kind": "bitmap", "id": id, "typeId": "figure", "alt": alt, "altText": alt, "createdAt": 0, "updatedAt": 0,
        "bitmap": {"fileId": format!("{id}.png"), "width": 48, "height": 32, "format": "png"}})
    };
    let mut comics = json!({
        "cast": [{"id": "Alex", "name": "Alexandra"}],
        "panel": {"background": {"hex": "#f9edda", "model": "hex"}},
        "balloonStyles": [{"id": "thought", "double": true, "shape": "wavy"}]
    });
    for (key, value) in over.as_object().unwrap() {
        comics[key] = value.clone();
    }
    let manifest = json!({"name": "Coast", "version": 1, "id": "coast", "configVersion": postext_engine::CONFIG_VERSION,
        "locale": "en", "markdown": "one.md", "resources": [art("port", "West beach"), art("starboard", "East cliff")],
        "config": pages::config(json!({"comics": comics}))});
    let picture = |red: u8| -> Arc<[u8]> {
        let rgba = (0..48 * 32).flat_map(|i| [red, (i % 48) as u8 * 5, 90, 255]).collect();
        Bitmap { x: 0, y: 0, width: 48, height: 32, rgba }.encode(Format::Png, 100).unwrap().into()
    };
    let files = BTreeMap::from([("port.png".into(), picture(200)), ("starboard.png".into(), picture(20))]);
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text.to_owned())], files).unwrap();
    pages::engine().compose(&doc).unwrap()
}
fn members(bytes: &[u8]) -> BTreeMap<String, String> {
    let list = unzip(bytes, 0).unwrap();
    list.into_iter()
        .map(|m| (String::from_utf8(m.name).unwrap(), String::from_utf8_lossy(&m.data).into_owned()))
        .collect()
}
const STRIP: &str = r#"Before.

:::strip{split="* | *" #s caption="Two views"}
::panel{art=port mirror}
Alex: One.
::panel{art=starboard pop=port}
Ben: Two.
:::

After :ref[s]."#;

fn text(bytes: &[u8], name: &str) -> String {
    members(bytes).remove(name).unwrap_or_else(|| panic!("no {name}"))
}
/// The places of these parts, which follow one another.
fn ordered(text: &str, parts: &[&str]) {
    let mut at = 0;
    for part in parts {
        at += text[at..].find(part).unwrap_or_else(|| panic!("{part} in {}", &text[at..])) + part.len();
    }
}
fn count(text: &str, part: &str) -> usize {
    text.matches(part).count()
}

#[test]
fn a_page_in_the_text_has_its_panels_and_then_their_words() {
    let epub = book(PAGE, json!({})).export(Format::Epub).unwrap();
    let page = text(&epub.bytes, "OEBPS/text/chapter-001.xhtml");
    ordered(
        &page,
        &[
            r#"class="pt-comic" role="group""#,
            r#"aria-label="West beach""#,
            r#"<p class="pt-comic-line"><b>Alexandra</b>: Cloudy &amp; calm.</p>"#,
            r#"<p class="pt-comic-line"><b>Alexandra</b>: Hush.</p>"#,
            r#"<p class="pt-comic-caption">Meanwhile.</p>"#,
            r#"aria-label="East cliff""#,
            "At last.",
            r#"<p class="pt-comic-sfx"><i>WHAM!</i></p>"#,
            "</section>",
            "After the page.",
        ],
    );
    assert!(text(&epub.bytes, "OEBPS/content.opf").contains("properties=\"svg\""));
    assert!(!members(&epub.bytes).contains_key("OEBPS/regions.xhtml"));
    let html = String::from_utf8(book(PAGE, json!({})).export(Format::Html).unwrap().bytes).unwrap();
    ordered(&html, &["pt-comic-speaker\">Alexandra: </span>", "Cloudy </span>", "Meanwhile.", "At last.", "WHAM!"]);
}

#[test]
fn a_spread_is_read_once_with_its_panels_whole() {
    let view = book(SPREAD, json!({}));
    let epub = view.export(Format::Epub).unwrap();
    let page = text(&epub.bytes, "OEBPS/text/chapter-001.xhtml");
    assert_eq!(count(&page, "class=\"pt-comic-panel\""), 3);
    ordered(
        &page,
        &["A coast.", "aria-label=\"West beach\"", "Beside the sea.", "aria-label=\"East cliff\"", "Where?"],
    );
    // Half of the spread, less its margin and gutters, is wider than a page.
    let wide = page.split("viewBox=\"").skip(1).map(|s| {
        let area: Vec<f64> = s.split('"').next().unwrap().split(' ').map(|n| n.parse().unwrap()).collect();
        area[2]
    });
    assert!((wide.fold(0., f64::max) - 520.54).abs() < 0.1);

    let fixed = view.export(Format::EpubFixed).unwrap();
    let regions = text(&fixed.bytes, "OEBPS/regions.xhtml");
    assert_eq!(count(&regions, "epub:type=\"panel\""), 3);
    // One region of two areas for the panel across the spine.
    ordered(
        &regions,
        &[
            "<span><a href=\"pages/page-0002.xhtml#xywh",
            "<a href=\"pages/page-0003.xhtml#xywh=percent:0,",
            "</a></span>",
        ],
    );
    let nav = text(&fixed.bytes, "OEBPS/nav.xhtml");
    let target = nav.split("page-0002.xhtml#").nth(1).unwrap().split('"').next().unwrap();
    assert!(text(&fixed.bytes, "OEBPS/pages/page-0002.xhtml").contains(&format!("id=\"{target}\"")));
}

#[test]
fn regions_follow_the_direction_of_the_panels() {
    let source = PAGE.replace(":::page{", ":::page{direction=rtl ");
    let epub = book(&source, json!({})).export(Format::EpubFixed).unwrap();
    let opf = text(&epub.bytes, "OEBPS/content.opf");
    assert!(opf.contains("page-progression-direction=\"rtl\"") && opf.contains("horizontal-rl"), "{opf}");
    assert!(opf.contains("properties=\"data-nav\""));
    let regions = text(&epub.bytes, "OEBPS/regions.xhtml");
    let left: Vec<f64> = regions
        .split("<li epub:type=\"panel\"><a href=\"pages/page-0002.xhtml#xywh=percent:")
        .skip(1)
        .map(|s| s.split(',').next().unwrap().parse().unwrap())
        .collect();
    assert!(left.len() == 2 && left[0] > left[1], "{left:?}");
    assert_eq!(count(&regions, "epub:type=\"balloon\""), 3);
    assert_eq!(count(&regions, "epub:type=\"text-area\""), 1);
    assert_eq!(count(&regions, "epub:type=\"sound-area\""), 1);

    let plain = book("# Coast\n\nNo panels.", json!({})).export(Format::EpubFixed).unwrap();
    assert!(!members(&plain.bytes).contains_key("OEBPS/regions.xhtml"));
}

#[test]
fn a_strip_is_a_figure_that_a_reference_finds() {
    let view = book(STRIP, json!({}));
    for (format, name) in
        [(Format::Epub, "OEBPS/text/chapter-001.xhtml"), (Format::EpubFixed, "OEBPS/pages/page-0001.xhtml")]
    {
        let page = text(&view.export(format).unwrap().bytes, name);
        ordered(&page, &["Before.", "One.", "Two.", "Two views"]);
    }
    let page = text(&view.export(Format::Epub).unwrap().bytes, "OEBPS/text/chapter-001.xhtml");
    ordered(&page, &["<figure id=\"", "class=\"pt-comic\"", "matrix(-0.", "<figcaption", "</figure>"]);
}

#[test]
fn word_keeps_each_balloon_as_text_over_the_art() {
    let docx = book(PAGE, json!({})).export(Format::DocxFacsimile).unwrap();
    let body = text(&docx.bytes, "word/document.xml");
    ordered(
        &body,
        &[
            "descr=\"West beach\"",
            "descr=\"East cliff\"",
            ">Cloudy<",
            ">Hush.<",
            ">Meanwhile.<",
            ">At last.<",
            ">WHAM!<",
        ],
    );
    // The lines of a balloon are breaks in one paragraph.
    ordered(&body, &[">Cloudy<", "<w:br/>", ">&amp;<", "<w:br/>", ">calm.<", "</w:p>"]);
    let upright = book(&PAGE.replace("Alex: At last.", "Alex{vertical}: At last."), json!({}));
    let turned = text(&upright.export(Format::DocxFacsimile).unwrap().bytes, "word/document.xml");
    assert!(!body.contains("vert=\"eaVert\"") && turned.contains("vert=\"eaVert\""));
}

#[test]
fn indesign_has_a_frame_for_each_balloon() {
    let (options, cancel) = (ExportOptions::default(), CancellationToken::new());
    let write = |source: &str| {
        let view = book(source, json!({}));
        members(&view.export_with(Format::Idml, &options, &cancel, |_| {}).unwrap().bytes)
    };
    let words = |files: &BTreeMap<String, String>| -> Vec<String> {
        let story = |s: &String| -> String {
            let words = s.replace("<Br/>", "<Content>|</Content>");
            words.split("<Content>").skip(1).map(|s| s.split("</Content>").next().unwrap()).collect()
        };
        files.iter().filter(|(name, _)| name.starts_with("Stories/")).map(|(_, s)| story(s)).collect()
    };
    let files = write(PAGE);
    let stories = words(&files);
    // The lines of a balloon that are not as long are paragraphs.
    for balloon in ["Cloudy|&amp;|calm.", "Hush.", "Meanwhile.", "At last.", "WHAM!"] {
        assert!(stories.iter().any(|s| s == balloon), "{balloon} {stories:?}");
    }
    // A straight panel crops the picture itself, also one that is turned over.
    let links = |files: &BTreeMap<String, String>, kind: &str| -> usize {
        files.iter().filter(|(name, _)| name.starts_with("Spreads/")).map(|(_, s)| count(s, kind)).sum()
    };
    assert_eq!((links(&files, "Links/port.png"), links(&files, ".svg\"")), (1, 0));
    let strip = write(STRIP);
    assert_eq!((links(&strip, "Links/port.png"), links(&strip, "Links/starboard.png")), (2, 1));
    assert_eq!((links(&strip, ".svg\""), links(&strip, "<Image Self")), (0, 3));
    assert_eq!(links(&strip, " ItemTransform=\"-1.8 0 0 1.8 "), 1);
    // The document opens again with the words of its balloons.
    let made = book(PAGE, json!({})).export(Format::Idml).unwrap();
    let options = idml::import::Options { layout: Some(idml::import::Layout::Pages), ..Default::default() };
    let read = idml::Document::read(&made.bytes).unwrap().import(&options).unwrap();
    let source: String = read.chapters.iter().map(|c| &*c.markdown).collect();
    assert!(["calm.", "Hush.", "Meanwhile.", "At last.", "WHAM!"].iter().all(|w| source.contains(w)), "{source}");
}

/// A book with the panel view of Kindle: its parts and its package.
fn enlarged(text: &str, over: Value) -> (BTreeMap<String, String>, String) {
    let options = ExportOptions { kindle_panel_view: true, ..Default::default() };
    let out = book(text, over).export_with(Format::EpubFixed, &options, &CancellationToken::new(), |_| {}).unwrap();
    let mut all = members(&out.bytes);
    let opf = all.remove("OEBPS/content.opf").unwrap();
    (all, opf)
}

#[test]
fn the_panel_view_of_kindle_has_an_area_and_a_copy_for_each_panel() {
    let (all, opf) = enlarged(PAGE, json!({}));
    let page = all.values().find(|t| t.contains("app-amzn-magnify")).unwrap();
    for (panel, ordinal) in [(0, 1), (1, 2)] {
        let n = page.split_once("targetId&quot;:&quot;mag-").unwrap().1.split('-').next().unwrap();
        let target = format!("mag-{n}-{panel}-target");
        let link = format!(
            r#"<a class="app-amzn-magnify" data-app-amzn-magnify="{{&quot;targetId&quot;:&quot;{target}&quot;,&quot;ordinal&quot;:{ordinal}}}"></a></div><div id="{target}" class="target-mag-parent" aria-hidden="true"><div class="target-mag" style="#
        );
        assert_eq!(count(page, &link), 1, "{link}");
    }
    assert_eq!(count(page, r#"class="pt-mag-tap" style="position:absolute;left:"#), 2);
    let xml = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
    let tree = roxmltree::Document::parse_with_options(page, xml).unwrap();
    let mut names = std::collections::BTreeSet::new();
    assert!(tree.descendants().filter_map(|n| n.attribute("id")).all(|id| names.insert(id)), "a name twice");
    for word in page.split("url(#").skip(1).chain(page.split("href=\"#").skip(1)) {
        let id = word.split([')', '"']).next().unwrap();
        assert!(names.contains(id), "nothing has the name {id}");
    }
    let css = &all["OEBPS/styles/book.css"];
    assert!(css.contains(".target-mag-parent{display:none}"));
    for meta in [
        r#"name="book-type" content="comic""#,
        r#"name="fixed-layout" content="true""#,
        r#"name="original-resolution" content=""#,
        r#"name="RegionMagnification" content="true""#,
    ] {
        assert_eq!(count(&opf, meta), 1, "{meta}");
    }
}

#[test]
fn a_panel_across_a_spread_is_enlarged_on_the_page_that_is_read_first() {
    let (all, _) = enlarged(SPREAD, json!({}));
    let taps: Vec<_> = all.values().map(|t| count(t, "pt-mag-tap")).filter(|n| *n > 0).collect();
    assert_eq!(taps.iter().sum::<usize>(), 3, "{taps:?}");
}

#[test]
fn only_a_book_that_asks_for_it_and_has_a_comic_has_the_panel_view() {
    let plain = members(&book(PAGE, json!({})).export(Format::EpubFixed).unwrap().bytes);
    assert!(plain.values().all(|t| !t.contains("amzn") && !t.contains("target-mag") && !t.contains("RegionMag")));
    let (all, opf) = enlarged("Only words.", json!({}));
    assert!(!opf.contains("RegionMagnification") && all.values().all(|t| !t.contains("target-mag")));
}
