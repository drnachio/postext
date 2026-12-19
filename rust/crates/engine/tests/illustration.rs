#![cfg(feature = "publication")]
use postext_engine::{
    CancellationToken, Chapter, Document, Engine, Error, ExportOptions, Format, Rect, Snapshot, Stage,
};
use serde_json::json;
const BOOK: &[u8] = include_bytes!("../../../../docs/examples/open-bundle/lantern.postext");
const ROMAN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn lantern() -> Snapshot {
    let e = Engine::new();
    e.compose(&e.open(BOOK).unwrap()).unwrap()
}
fn line() -> Snapshot {
    let mut e = Engine::new();
    e.register_font("EB Garamond", ROMAN).unwrap();
    let d = Document::book(
        "The <boat> & \"sailor\"",
        "en",
        vec![Chapter::new("x.md", "Chapter", "A & B. office office.\n\n:::pagebreak\n\nPage two.")],
        json!({}),
    )
    .unwrap();
    e.compose(&d).unwrap()
}

#[test]
fn svg_is_self_contained_ordered_and_deterministic() {
    let s = line();
    let original = s.export(Format::Svg).unwrap();
    let second = s.export(Format::Svg).unwrap();
    assert_eq!(original.bytes, second.bytes);
    let svg = std::str::from_utf8(&original.bytes).unwrap();
    assert!(svg.contains("<title>The &lt;boat&gt; &amp; &quot;sailor&quot;"));
    assert!(svg.contains(r#"aria-label="A &amp; B. office office.""#));
    assert!(svg.contains("clip-path=\"url(#p0c0)\""));
    assert!(svg.contains("<use xlink:href=\"#p0g"));
    assert!(svg.matches("<path id=").count() < svg.matches("<use ").count());
    assert!(!svg.contains("Page two.") && !svg.contains("<text"));
    let svg = String::from_utf8(lantern().export(Format::Svg).unwrap().bytes).unwrap();
    assert!(svg.contains("<image ") && svg.contains("data:image/svg+xml;base64,"));
    assert!(!svg.contains("resources/lantern.svg"));
    #[cfg(feature = "raster")]
    {
        let tree = resvg::usvg::Tree::from_data(&original.bytes, &resvg::usvg::Options::default()).unwrap();
        assert!(tree.size().width() > 0.);
    }
}
#[test]
fn clipped_publications_honor_limits_and_cancellation() {
    let s = line();
    let token = CancellationToken::new();
    let clip = ExportOptions { region: Some(Rect::new(1.0, 2.0, 10.5, 35.6)), ..Default::default() };
    let mut events = vec![];
    let page = s.export_with(Format::Svg, &clip, &token, |e| events.push(e.stage)).unwrap();
    assert_eq!(events, [Stage::Export, Stage::Complete]);
    let svg = String::from_utf8(page.bytes).unwrap();
    assert!(svg.contains("viewBox=\"1 2 10.5 35.6\""));
    assert!(!svg.contains("<use"));
    let tiny = ExportOptions { max_bytes: 20, ..Default::default() };
    assert!(matches!(s.export_with(Format::Svg, &tiny, &token, |_| {}), Err(Error::Limit(_))));
    assert!(matches!(s.export_with(Format::Svg, &clip, &token, |_| token.cancel()), Err(Error::Cancelled)));
}

#[cfg(not(feature = "raster"))]
#[test]
fn no_implicit_raster_dependency() {
    assert!(matches!(line().export(Format::Png), Err(Error::Unsupported(_))));
}

#[cfg(feature = "raster")]
mod cpu {
    use super::*;
    use postext_engine::publication::Rasterizer;
    const JP: &[u8] =
        include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
    #[test]
    fn full_and_partial_rendering_use_the_same_pixel_grid() {
        let mut e = Engine::new();
        e.register_font("Noto", JP).unwrap();
        let vertical = e
            .compose(
                &Document::book(
                    "縦書き",
                    "ja",
                    vec![Chapter::new("a.md", "本", "紅樓夢好讀。")],
                    json!({"bodyText":{"fontFamily":"Noto"},"layout":{"writingMode":"vertical-rl"}}),
                )
                .unwrap(),
            )
            .unwrap();
        let t = CancellationToken::new();
        for s in [lantern(), vertical] {
            let mut r = Rasterizer::new(&s);
            for p in s.pages() {
                let a = p.bounds;
                for dpi in [54., 96., 150.] {
                    let opts = ExportOptions { dpi, page: p.index, ..Default::default() };
                    let full = r.render(&opts, &t).unwrap();
                    assert!(full.rgba.as_chunks::<4>().0.iter().any(|p| p[0] < 170 && p[3] != 0));
                    let area = Rect::new(a.width * 0.042, a.height * 0.074, a.width * 0.912, a.height * 0.395);
                    let clip = ExportOptions { region: Some(area), ..opts };
                    let tile = r.render(&clip, &t).unwrap();
                    for y in 0..tile.height {
                        let j = (y * tile.width * 4) as usize;
                        let i = (((tile.y + y) * full.width + tile.x) * 4) as usize;
                        let len = (tile.width * 4) as usize;
                        assert!(
                            tile.rgba[j..j + len] == full.rgba[i..i + len],
                            "different pixels on page {} at {dpi} dpi, y {y}",
                            p.index
                        );
                    }
                }
            }
            assert!(r.cache_bytes() > 0);
            r.clear();
            assert_eq!(r.cache_bytes(), 0);
        }
    }

    #[test]
    fn raster_outputs_decode_and_share_the_same_geometry() {
        let s = lantern();
        let options = ExportOptions { dpi: 54., ..Default::default() };
        let t = CancellationToken::new();
        let mut painter = Rasterizer::with_budget(&s, 0);
        let reference = painter.render(&options, &t).unwrap();
        assert_eq!(painter.cache_bytes(), 0);
        assert_eq!(&reference.rgba[..4], &[255; 4]);
        let transparent =
            painter.render(&ExportOptions { paper: postext_engine::Color::CLEAR, ..options.clone() }, &t).unwrap();
        assert_eq!(transparent.rgba[3], 0);
        assert!(reference.rgba.as_chunks::<4>().0.contains(&[246, 196, 83, 255]));
        for format in [Format::Png, Format::Jpeg, Format::WebP] {
            let data = s.export_with(format, &options, &t, |_| {}).unwrap();
            let picture = image::load_from_memory(&data.bytes).unwrap();
            assert_eq!((picture.width(), picture.height()), (reference.width, reference.height));
            if format != Format::Jpeg {
                assert!(picture.to_rgba8().as_raw() == &reference.rgba)
            }
        }
        let tiny = ExportOptions { max_pixels: 3, ..options.clone() };
        assert!(matches!(painter.render(&tiny, &t), Err(Error::Limit(_))));
        for dpi in [0., -2., f64::INFINITY, f64::NAN, f64::MAX] {
            assert!(painter.render(&ExportOptions { dpi, ..Default::default() }, &t).is_err());
        }
        t.cancel();
        assert!(matches!(painter.render(&options, &t), Err(Error::Cancelled)));
    }
}

#[test]
fn markdown_picture_matches_project_assets_and_keeps_each_occurrence() {
    use postext_engine::{OpenOptions, media, picture_path, vdt::Object};
    use std::{collections::BTreeMap, sync::Arc};
    let svg = br#"<svg xmlns="http://www.w3.org/2000/svg" height="1in" viewBox="0 0 3 2"><circle cx="1" cy="1" r="1"/></svg>"#;
    assert_eq!(media::svg_size(svg), Some((144., 96.)));
    assert_eq!(media::svg_size(b"<svg viewBox='0 0 -1 1'/>"), None);
    assert_eq!(picture_path("./a%20b%2Fc.svg#foo"), "a b%2Fc.svg");
    assert_eq!(picture_path("a%2X.svg?v=3"), "a%2X.svg");
    let manifest = json!({"name":"Pictures","id":"pics","version":2,"configVersion":postext_engine::CONFIG_VERSION,
        "resources":[{"id":"map","kind":"svg","file":"resources/art/a b.svg","typeId":"figure",
            "width":144,"height":96,"alt":"Original","caption":"Catalog","decorative":true}],
        "chapters":[{"file":"p.md","title":"Test"}]});
    let markdown = "![North](./art/a%20b.svg#x)\n\n![South](map.svg \"Plate\")\n\n![Missing](unrelated.svg)";
    let files: BTreeMap<String, Arc<[u8]>> = BTreeMap::from([
        ("preset.json".into(), Arc::from(manifest.to_string().into_bytes())),
        ("p.md".into(), Arc::from(markdown.as_bytes())),
        ("resources/art/a b.svg".into(), Arc::from(&svg[..])),
    ]);
    let book = OpenOptions::default().from_provider(Arc::new(files)).unwrap();
    let parsed = book.parse(0).unwrap();
    let a = book.block_resource(parsed.block(0).unwrap()).unwrap();
    assert_eq!(a["alt"], "North");
    assert_eq!(a["typeId"], "unnumbered");
    assert!(a.get("caption").is_none());
    let b = book.block_resource(parsed.block(1).unwrap()).unwrap();
    assert_eq!(b["typeId"], "figure");
    assert_eq!(b["caption"], "Plate");
    assert_eq!(b["decorative"], false);
    assert_eq!(book.resource("map").unwrap().metadata()["caption"], "Catalog");
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", ROMAN).unwrap();
    let view = engine.compose(&book).unwrap();
    let images: Vec<_> = view
        .reading_order()
        .filter_map(|item| match item.first.object.as_deref()? {
            Object::Image(img) => Some((img.alt.as_ref(), img.file.as_deref(), img.intrinsic)),
            _ => None,
        })
        .collect();
    assert_eq!(
        images,
        [
            ("North", Some("resources/art/a b.svg"), Some((144, 96))),
            ("South", Some("resources/art/a b.svg"), Some((144, 96)))
        ]
    );
    assert!(view.diagnostics().iter().any(|d| d.code == "gfm-image-unresolved"));
    assert!(String::from_utf8(view.export(Format::HtmlReflowable).unwrap().bytes).unwrap().contains("South"));
}
