//! The same media file may have different owners in different chapters.
use super::{
    CONFIG_VERSION, Chapter, DESIGNS, Format, OpenOptions, PNG, Package, WordDocument, compose, json, project_text,
};
use postext_compress::{ZipEntryInput, zip};
use postext_engine::{Document, ResourceField, ResourceTarget};
use std::sync::Arc;

fn review(mut pkg: Package, doc: &Document, changes: &[(&str, &str)]) -> postext_engine::publication::word::Revision {
    let mut body = pkg.story().to_string();
    for (from, to) in changes {
        let next = body.replacen(from, to, 1);
        assert_ne!(body, next, "{from}");
        body = next;
    }
    pkg.0.insert("word/document.xml".into(), body.into_bytes());
    let bytes = zip(&pkg
        .0
        .iter()
        .map(|(name, data)| ZipEntryInput { name: name.as_bytes(), data, level: 0, dos_time: 0, dos_date: 0 })
        .collect::<Vec<_>>());
    WordDocument::open(bytes).unwrap().apply(doc).unwrap()
}

#[test]
fn the_joined_book_keeps_the_chapter_and_catalog_caption_independently_editable() {
    let a = "Before 🌅.\n\n:::figure{resource=\"a\"}\n::caption[The **river** bends.]\n:::\n\nAfter.";
    let b = "Here.\n\n::resource{id=\"a\"}";
    for swapped in [false, true] {
        let mut chapters = vec![Chapter::new("one.md", "", a), Chapter::new("two.md", "", b)];
        if swapped {
            chapters.reverse();
        }
        let mut config = json!({"name":"Survey","version":2,"id":"survey","locale":"en",
            "configVersion":CONFIG_VERSION, "config":{"layout":{"layoutType":"single"}},
            "resources":[{"id":"a","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
                "caption":"Catalog entry.","note":"Catalog note.","altText":"Brass lantern","placement":{"position":"here"},
                "bitmap":{"fileId":"a.png","format":"png","width":40,"height":24}}]});
        config["chapters"] = chapters.iter().map(|c| json!({"file":c.file,"title":""})).collect();
        let doc = OpenOptions::default()
            .from_parts(config, chapters, [("a.png".into(), Arc::from(PNG))].into_iter().collect())
            .unwrap();
        let pages = compose(&doc);
        for design in DESIGNS {
            let bytes = pages.export(design).unwrap().bytes;
            let pkg = Package::new(&bytes);
            let map = pkg.map();
            let caption =
                map["fragments"].as_array().unwrap().iter().filter(|f| f["role"] == "caption").collect::<Vec<_>>();
            assert_eq!(caption.len(), 2, "{design:?}");
            let local = usize::from(swapped);
            assert_eq!(caption[local]["target"], json!({"kind":"markdown","chapter":local}));
            assert_eq!(caption[1 - local]["target"]["field"], "caption");
            if design == Format::DocxFacsimile {
                assert_eq!(caption[1 - local]["figureChapter"], 1 - local);
            }
            let r = review(pkg, &doc, &[("river", "ocean"), ("entry", "value")]);
            assert_eq!(r.document.chapter(local).unwrap().source.text(), a.replace("river", "ocean"));
            assert_eq!(r.document.chapter(1 - local).unwrap().source.text(), b);
            let key = ResourceTarget::new("a", ResourceField::Caption);
            assert_eq!(key.text(&r.document), Some("Catalog value."));
            assert_eq!(r.changes.len(), 2);
            assert!(r.diagnostics.is_empty(), "{:?}", r.diagnostics);
        }
    }
}

#[test]
fn early_and_late_fields_stay_with_their_own_occurrence() {
    let a = ":::figure{resource=\"a\" alt=\"Sea\"}\n::caption[One **wave**.]\n::note[Near.]\n:::";
    let b = ":::figure{resource=\"a\" alt=\"Hill\"}\n::caption[One **wave**.]\n::note[Far.]\n:::";
    let md = format!("---\ntitle: 🦉\n---\n\n{a}\n\nHere.\n\n{b}");
    let doc = project_text(Some(PNG), false, &md);
    let pages = compose(&doc);
    for design in DESIGNS {
        let pkg = Package::new(&pages.export(design).unwrap().bytes);
        let fixed = design == Format::DocxFacsimile;
        assert_eq!(
            roxmltree::Document::parse(pkg.story())
                .unwrap()
                .descendants()
                .filter(|n| n.has_tag_name("docPr") && n.attribute("descr") == Some("Sea"))
                .count(),
            if fixed { 2 } else { 1 }
        );
        assert_eq!(pkg.story().contains("descr=\"Hill\""), !fixed);
        let r = review(pkg, &doc, &[("wave", "shore"), ("wave", "beach")]);
        let actual = r.document.chapter(0).unwrap().source.text();
        if fixed {
            assert_eq!(actual, md);
            assert_eq!(r.changes.len(), 2);
            assert!(r.changes.iter().all(|edit| edit.reason == Some("figure-copies")));
        } else {
            assert_eq!(actual, md.replacen("wave", "shore", 1).replace("wave", "beach"));
        }
        assert_eq!(r.document.resource("a").unwrap().metadata(), doc.resource("a").unwrap().metadata());
    }
}
