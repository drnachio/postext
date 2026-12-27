//! Pictures that an EPUB writes again, and the report of its weight.
#![cfg(feature = "raster")]
#[path = "common/pages.rs"]
mod pages;

use postext_compress::unzip;
use postext_engine::publication::{Bitmap, EpubWeight};
use postext_engine::{Chapter, Format, OpenOptions, Publication};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

/// A picture with too much detail for a file without loss.
fn bitmap(width: u32, height: u32, alpha: u8) -> Bitmap {
    let mut seed = 7u32;
    let pixel = |i: u32| {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12345);
        let noise = (seed >> 16) as u8 & 31;
        [(i % width / 4) as u8 + noise, (i / width / 4) as u8 + noise, 90 + noise, alpha]
    };
    let rgba = (0..width * height).flat_map(pixel).collect();
    Bitmap { x: 0, y: 0, width, height, rgba }
}
fn write(settings: Value, format: Format) -> Publication {
    let (photo, glass) = (bitmap(640, 480, 255), bitmap(320, 240, 128));
    let files = [
        ("photo.jpg", photo.encode(Format::Jpeg, 95)),
        ("photo.webp", photo.encode(Format::WebP, 100)),
        ("glass.webp", glass.encode(Format::WebP, 100)),
        ("small.png", bitmap(24, 24, 255).encode(Format::Png, 100)),
    ];
    let mut resources = vec![];
    let mut text = String::from("# Hive\n\n");
    for (i, (name, _)) in files.iter().enumerate() {
        resources
            .push(json!({"id": format!("r{i}"), "typeId": "figure", "kind": "bitmap", "createdAt": 0, "updatedAt": 0,
            "altText": name, "bitmap": {"fileId": name, "width": 640, "height": 480}}));
        text += &format!("{}\n\n![](r{i})\n\n", pages::STORY);
    }
    let manifest = json!({"name": "Hive", "version": 1, "id": "hive", "configVersion": postext_engine::CONFIG_VERSION,
        "locale": "en", "markdown": "one.md", "resources": resources, "thumbnail": "photo.jpg",
        "config": pages::config(json!({"epubGeneration": settings}))});
    let files = files.map(|(name, bytes)| (name.to_string(), Arc::from(bytes.unwrap())));
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text)], files.into()).unwrap();
    pages::engine().compose(&doc).unwrap().export(format).unwrap()
}
fn members(epub: &Publication) -> BTreeMap<String, Vec<u8>> {
    let list = unzip(&epub.bytes, 0).unwrap();
    list.into_iter().map(|m| (String::from_utf8(m.name).unwrap(), m.data)).collect()
}
fn weight(epub: &Publication) -> &EpubWeight {
    epub.weight.as_deref().unwrap()
}
/// The pictures of the package, and that the pages name no other.
fn pictures(epub: &Publication) -> Vec<String> {
    let all = members(epub);
    let shown: Vec<_> =
        all.keys().filter_map(|k| k.strip_prefix("OEBPS/images/")).filter(|n| !n.starts_with("cover")).collect();
    let text: String = all
        .iter()
        .filter(|(k, _)| k.ends_with(".xhtml") || k.ends_with(".opf"))
        .map(|(_, data)| String::from_utf8_lossy(data))
        .collect();
    for part in text.split("../images/").skip(1) {
        let name = &part[..part.find('"').unwrap()];
        // The page of the cover shows the picture of the cover.
        assert!(name == "cover.jpg" || shown.contains(&name), "{name} {shown:?}");
    }
    assert!(shown.iter().all(|name| text.contains(&format!("href=\"images/{name}\""))));
    shown.iter().map(|name| name.rsplit_once('.').unwrap().1.to_owned()).collect()
}

#[test]
fn pictures_go_in_as_they_are_unless_asked() {
    for format in [Format::Epub, Format::EpubFixed] {
        let epub = write(json!({}), format);
        let w = weight(&epub);
        assert!(w.pictures.is_empty() && !w.over_limit && w.shown);
        assert_eq!((w.bytes, w.files.len()), (epub.bytes.len(), members(&epub).len()));
        assert!(w.files.is_sorted_by(|a, b| a.bytes >= b.bytes));
        let mut kinds = pictures(&epub);
        kinds.sort();
        assert_eq!(kinds, ["jpg", "png", "webp", "webp"]);
    }
}

#[test]
fn webp_is_written_for_the_stores_that_do_not_take_it() {
    for format in [Format::Epub, Format::EpubFixed] {
        let epub = write(json!({"images": {"convertWebp": true}}), format);
        let mut kinds = pictures(&epub);
        kinds.sort();
        assert_eq!(kinds, ["jpg", "jpg", "png", "png"]);
        let w = weight(&epub);
        let changes: Vec<_> = w.pictures.iter().map(|p| (&*p.file, p.from, p.to)).collect();
        let webp = "image/webp";
        // What is seen through does not become a JPEG.
        assert_eq!(changes, [("glass.webp", webp, "image/png"), ("photo.webp", webp, "image/jpeg")]);
        assert_eq!(w.converted(), 2);
    }
}

#[test]
fn pictures_are_reduced_and_only_when_they_weigh_less() {
    let settings = json!({"images": {"optimize": true, "maxLongSide": 160, "quality": 80},
        "delivery": {"warnAboveMb": 0.01, "marketplace": "es", "heaviest": 2, "report": false}});
    for format in [Format::Epub, Format::EpubFixed] {
        let plain = write(json!({}), format);
        let epub = write(settings.clone(), format);
        assert!(epub.bytes.len() < plain.bytes.len() / 2);
        let w = weight(&epub);
        assert!(w.pictures.iter().all(|p| p.after < p.before) && w.saved() > 0);
        // The cover is smaller than what a store asks, so only its quality changes, and
        // the small one loses an alpha that hides nothing.
        let names: Vec<_> = w.pictures.iter().map(|p| &*p.file).collect();
        assert_eq!(names, ["cover", "glass.webp", "photo.jpg", "photo.webp", "small.png"]);
        assert_eq!(epub.diagnostics.iter().filter(|d| d.code == "epub.epubWeight").count(), 1);
        let report = w.to_json();
        assert_eq!((&report["delivery"]["currency"], &report["overLimit"]), (&json!("EUR"), &json!(true)));
        assert!(!w.shown && report["heaviest"].as_array().unwrap().len() == 2);
        // The same book gives the same file, whoever writes the pages first.
        assert!(epub.bytes == write(settings.clone(), format).bytes);
    }
}
