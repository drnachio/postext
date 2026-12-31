//! A book goes on without the file of one of its pictures.
#![cfg(feature = "publication")]
#[path = "common/pages.rs"]
mod pages;

use postext_engine::{Chapter, Document, Format, OpenOptions, Publication, Rect, Snapshot};
use serde_json::json;
use std::sync::Arc;

const PNG: &str = "photo.png";

fn document(present: bool) -> Document {
    let resource = json!({"id": "photo", "typeId": "figure", "kind": "bitmap", "createdAt": 0, "updatedAt": 0,
        "altText": "A hive", "bitmap": {"fileId": PNG, "width": 200, "height": 100}});
    let manifest = json!({"name": "Hive", "version": 1, "id": "hive", "configVersion": postext_engine::CONFIG_VERSION,
        "locale": "en", "markdown": "one.md", "resources": [resource], "config": pages::config(json!({}))});
    let text = format!("# Hive\n\n{0}\n\n![](photo)\n\n{0}\n\n![](photo)\n", pages::STORY);
    let svg: &[u8] = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100"><path fill="#abcdef" d="M0 0h200v100z"/></svg>"##;
    let files = present.then(|| (PNG.to_string(), Arc::from(svg))).into_iter().collect();
    OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text)], files).unwrap()
}
fn view(present: bool) -> Snapshot {
    pages::engine().compose(&document(present)).unwrap()
}
fn findings(out: &Publication, code: &str) -> usize {
    out.diagnostics.iter().filter(|d| d.code == code).count()
}

#[test]
fn a_missing_file_leaves_the_place_of_the_picture() {
    let (whole, lost) = (view(true), view(false));
    let places = |v: &Snapshot| -> Vec<Rect> { v.pages().flat_map(|p| p.images()).map(|i| i.bounds).collect() };
    assert_eq!(places(&whole).len(), 2);
    assert_eq!(places(&whole), places(&lost));
    let formats = [
        Format::Svg,
        Format::Html,
        Format::HtmlReflowable,
        Format::Epub,
        Format::EpubFixed,
        #[cfg(all(feature = "pdf", feature = "raster"))]
        Format::Pdf,
        #[cfg(feature = "raster")]
        Format::Png,
        #[cfg(feature = "course")]
        Format::Scorm,
    ];
    for format in formats {
        assert_eq!(findings(&whole.export(format).unwrap(), "missingImage"), 0, "{format:?}");
        let out = lost.export(format).unwrap();
        // One finding for the file, whatever the pictures that show it.
        assert_eq!(findings(&out, "missingImage"), 1, "{format:?}");
        let found = out.diagnostics.iter().find(|d| d.code == "missingImage").unwrap();
        assert_eq!(found.page, Some(0));
        assert_eq!(found.details.as_ref().unwrap()["fileId"], PNG);
        assert!(found.details.as_ref().unwrap()["resourceId"].is_string());
    }
    assert_eq!(lost.missing_pictures(0..1).unwrap().len(), 1);
    assert_eq!(findings(&lost.export(Format::Idml).unwrap(), "image.missing"), 2);
    assert_eq!(findings(&lost.export(Format::Docx).unwrap(), "pictureMissing"), 2);
}

#[cfg(feature = "raster")]
#[test]
fn the_place_is_grey() {
    let v = view(false);
    let place = v.page(0).unwrap().images().next().unwrap().bounds;
    let options = postext_engine::ExportOptions { dpi: v.styles().page.dpi, ..Default::default() };
    let sheet = postext_engine::publication::Rasterizer::new(&v)
        .render(&options, &postext_engine::CancellationToken::new())
        .unwrap();
    let middle = place.center();
    let at = (middle.y as usize * sheet.width as usize + middle.x as usize) * 4;
    assert_eq!(sheet.rgba[at..at + 4], [0xee, 0xee, 0xee, 0xff]);
}

#[test]
fn a_missing_cover_leaves_the_book_without_one() {
    let mut manifest = document(true).manifest().clone();
    manifest["thumbnail"] = "cover.jpg".into();
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", "Words.")], std::collections::BTreeMap::new())
        .unwrap();
    let out = pages::engine().compose(&doc).unwrap().export(Format::Epub).unwrap();
    assert_eq!(findings(&out, "missingImage"), 1);
}

#[cfg(feature = "course")]
#[test]
fn a_course_reports_only_the_pictures_of_its_selected_content() {
    use postext_engine::{
        CancellationToken, ExportOptions,
        publication::course::{CourseItem, CourseLayout},
    };
    let text = "# Read\n\nFirst.\n\n## More\n\n![](photo)\n\n:::pagebreak\n\n## Last\n\nFinal.";
    let mut manifest = document(false).manifest().clone();
    manifest["config"]["page"]["height"] = json!({"value":1200,"unit":"px"});
    let doc = OpenOptions::default()
        .from_parts(manifest, vec![Chapter::new("one.md", "", text)], Default::default())
        .unwrap();
    let view = pages::engine().compose(&doc).unwrap();
    assert_eq!(view.page_count(), 2);
    assert_eq!(view.page(0).unwrap().images().count(), 1);
    let more = text.find("## More").unwrap();
    let last = text.find("## Last").unwrap();
    for layout in [CourseLayout::Fixed, CourseLayout::Reflowable] {
        let count = |part| {
            let item = CourseItem::Unit { title: "Test".into(), chapter: 0, range: Some(part) };
            let mut opts = ExportOptions::default();
            opts.course.layout = layout;
            opts.course.items = Some(vec![item.clone(), item]);
            let result = view.export_with(Format::Scorm, &opts, &CancellationToken::new(), |_| {}).unwrap();
            findings(&result, "missingImage")
        };
        // Page one also holds the unselected picture. The fixed version
        // shows the whole page, while the reflowable one selects blocks.
        assert_eq!(count(0..more), usize::from(layout == CourseLayout::Fixed));
        assert_eq!(count(more..last), 1);
        assert_eq!(count(last..text.len()), 0);
    }
}
