//! The words of an SVG figure, in the outputs that place its file.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_engine::{Chapter, Document, Format, OpenOptions, Publication, Snapshot};
use serde_json::json;
use std::sync::Arc;

fn view(body: &str) -> Snapshot {
    let resource = json!({"id": "chart", "typeId": "figure", "kind": "svg", "createdAt": 0, "updatedAt": 0,
        "altText": "A chart", "svg": {"fileId": "chart.svg", "width": 200, "height": 60}});
    let manifest = json!({"name": "Chart", "version": 1, "id": "chart", "configVersion": postext_engine::CONFIG_VERSION,
        "locale": "en", "markdown": "one.md", "resources": [resource], "config": pages::config(json!({}))});
    let svg = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 200 60">{body}</svg>"##);
    let files = [("chart.svg".to_string(), Arc::from(svg.as_bytes()))].into_iter().collect();
    let chapter = Chapter::new("one.md", "", "Words.\n\n![](chart)\n");
    let doc: Document = OpenOptions::default().from_parts(manifest, vec![chapter], files).unwrap();
    pages::engine().compose(&doc).unwrap()
}
/// The drawing inside a page of HTML.
fn drawing(out: &Publication) -> String {
    let html = String::from_utf8_lossy(&out.bytes);
    let data = html.split_once("data:image/svg+xml;base64,").expect("a drawing").1;
    let data = data.split(|c: char| !c.is_ascii_alphanumeric() && !"+/=".contains(c)).next().unwrap();
    String::from_utf8(STANDARD.decode(data).unwrap()).unwrap()
}
fn lost(out: &Publication) -> Vec<(String, u64, String)> {
    let found = out.diagnostics.iter().filter(|d| d.code == "svgFontUnavailable");
    let read = |d: &postext_engine::Diagnostic| {
        let v = d.details.as_ref().unwrap();
        assert_eq!((d.page, v["fileId"].as_str()), (Some(0), Some("chart.svg")));
        (v["family"].as_str().unwrap().into(), v["weight"].as_u64().unwrap(), v["style"].as_str().unwrap().into())
    };
    found.map(read).collect()
}

#[cfg(feature = "raster")]
#[test]
fn words_are_set_with_the_faces_of_the_book() {
    let v = view(r#"<text x="10" y="25" font-family="'EB Garamond', serif">Hive</text>"#);
    for format in [Format::Html, Format::HtmlReflowable, Format::Svg] {
        let out = v.export(format).unwrap();
        let svg = drawing(&out);
        assert!(!svg.contains("<text") && svg.contains("<path"), "{format:?} {svg}");
        assert!(svg.contains("viewBox=\"0 0 200 60\""), "{svg}");
        assert_eq!(lost(&out), []);
    }
}

#[test]
fn a_drawing_with_its_own_faces_or_without_words_stays_as_it_is() {
    let own = r#"<style>@font-face{font-family:Mine;src:url(data:font/ttf;base64,AAEAAA==)}</style><text y="9" font-family="Mine">a</text>"#;
    for body in [own, r#"<path d="M0 0h9v9z"/>"#] {
        let out = view(body).export(Format::Html).unwrap();
        assert!(drawing(&out).contains(body), "{}", drawing(&out));
        assert_eq!(lost(&out), []);
    }
}

#[test]
fn a_face_that_nobody_has_is_reported_once() {
    let v = view(
        r#"<style>.a{font-family:Zilch;font-weight:bold}</style><g style="font-family: 'No Such', sans-serif" font-style="italic"><text y="9">a</text><text y="20">b</text></g><text class="a" y="30">c</text><text y="40" font-family="sans-serif">d</text><text y="50" font-family="Zilch, EB Garamond">e</text>"#,
    );
    let expected = [("No Such".to_string(), 400, "italic".to_string()), ("Zilch".into(), 700, "normal".into())];
    for format in [Format::Html, Format::Epub, Format::EpubFixed] {
        assert_eq!(lost(&v.export(format).unwrap()), expected, "{format:?}");
    }
}

#[cfg(feature = "raster")]
#[test]
fn only_the_lines_without_a_face_stay_as_text() {
    let line = |n: usize, fill: &str, words: &str| {
        format!(r##"<text x="{n}" y="25" font-family="'EB Garamond'" font-size="9" fill="{fill}">{words}</text>"##)
    };
    let drawn = |body: &str| drawing(&view(body).export(Format::Html).unwrap());
    let one = drawn(&(line(1, "#123456", "Hive") + &line(2, "#000", "漢字")));
    assert_eq!(one.matches("<text").count(), 1);
    assert!(one.contains("漢字") && one.contains("#123456") && one.contains("<path"), "{one}");
    // What a line takes from the rest of the drawing is not lost.
    let gradient = r##"<defs><linearGradient id="warm"><stop stop-color="#fa0"/></linearGradient></defs>"##;
    let all = drawn(&(gradient.to_owned() + &line(1, "url(#warm)", "Hive") + &line(2, "#000", "漢字")));
    assert!(!all.contains("<text") && all.to_lowercase().contains("#ffaa00"), "{all}");
    // Each character is looked up once, and not once for each name of a map.
    let map: String = (0..4000).map(|n| line(n, "#000", "A long name of a place in the map 漢字")).collect();
    let start = std::time::Instant::now();
    assert_eq!(drawn(&map).matches("<text").count(), 4000);
    assert!(start.elapsed().as_secs() < 20, "{:?}", start.elapsed());
}
