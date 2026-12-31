//! The same media file may have different owners in different chapters.
use super::{
    CONFIG_VERSION, Chapter, DESIGNS, Format, OpenOptions, PNG, Package, WordDocument, compose, json, project_text,
};
use postext_compress::{ZipEntryInput, zip};
use postext_engine::{Document, ResourceField, ResourceTarget};
use std::sync::Arc;

pub(super) fn review(
    mut pkg: Package,
    doc: &Document,
    changes: &[(&str, &str)],
) -> postext_engine::publication::word::Revision {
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

#[test]
fn the_complete_word_must_close_at_its_original_bracket() {
    let source =
        "Before 🕯️.\n\n:::figure{resource=\"a\"}\n::caption[The **river** bends.]\n::note[Credit.]\n:::\n\nAfter.";
    let original = project_text(Some(PNG), false, source);
    let pages = compose(&original);
    for design in DESIGNS {
        let bytes = pages.export(design).unwrap().bytes;
        for (next, valid) in
            [("ocean]", false), ("river [", false), ("in] [a", false), ("[fjord]", true), ("coast}", true)]
        {
            let r =
                review(Package::new(&bytes), &original, &[("river", next), ("Credit", "Source"), ("After.", "Later.")]);
            let expected = source.replace("After.", "Later.").replace("Credit", "Source");
            let expected = if valid { expected.replace("river", next) } else { expected };
            assert_eq!(r.document.chapter(0).unwrap().source.text(), expected, "{design:?} {next} {:?}", r.changes);
            let chapter = postext_engine::Parser::new().chapter(&r.document, 0).unwrap();
            let words = chapter.figure_words("a").unwrap();
            assert_eq!(
                &*words.caption.as_ref().unwrap().text,
                format!("The **{}** bends.", if valid { next } else { "river" })
            );
            assert_eq!(&*words.note.as_ref().unwrap().text, "Source.");
            assert_eq!(r.changes.iter().any(|e| e.reason == Some("figure-syntax")), !valid);
            assert_eq!(r.document.resource("a").unwrap().metadata(), original.resource("a").unwrap().metadata());
        }
    }
}

#[test]
fn a_moved_field_must_still_belong_to_the_same_picture_and_property() {
    let source = ":::figure{resource=\"a\" caption=\"Hillside.\"}\n::note[Credit.]\n:::\n\nAfter.";
    let original = project_text(Some(PNG), false, source);
    let pages = compose(&original);
    for design in DESIGNS {
        let bytes = pages.export(design).unwrap().bytes;
        for (live, valid) in [
            (format!("Local 🦉.\n\n{source}"), true),
            (source.replace("resource=\"a\"", "resource=\"another\""), false),
            (source.replace("caption=", "alt="), false),
            (source.replace("\"Hillside.\"", "'Hillside.'"), false),
        ] {
            let doc = project_text(Some(PNG), false, &live);
            let r =
                review(Package::new(&bytes), &doc, &[("Hillside", "Day &quot;over&quot; sea"), ("After.", "Later.")]);
            let expected = live.replace("After.", "Later.");
            assert_eq!(
                r.document.chapter(0).unwrap().source.text(),
                if valid { expected.replace("Hillside", "Day “over” sea") } else { expected },
                "{design:?} {:?}",
                r.changes
            );
            assert_eq!(r.changes.iter().any(|e| e.reason == Some("changed-since-export")), !valid);
        }
        let r = review(Package::new(&bytes), &original, &[("Hillside.", "")]);
        assert_eq!(
            r.document.chapter(0).unwrap().source.text(),
            source.replace("Hillside.", ""),
            "{design:?} {:?}",
            r.changes
        );
        let chapter = postext_engine::Parser::new().chapter(&r.document, 0).unwrap();
        assert_eq!(&*chapter.figure_words("a").unwrap().caption.as_ref().unwrap().text, "");
    }
}

#[test]
fn the_parser_can_read_the_complete_caption_after_typing_a_delimiter() {
    for (open, close, typed, safe) in [
        ("「", "」", "Far」away", None),
        ("“", "”", "Far”away", None),
        ("'", "'", "A &apos;bay&apos;", Some("A ‘bay’")),
        ("", "", "Two peaks", None),
        ("", "", "", None),
        ("", "", "(Hill)", Some("(Hill)")),
    ] {
        let source = format!(":::figure{{resource=\"a\" caption={open}Hillside{close} note=\"Island.\"}}\n:::");
        let original = project_text(Some(PNG), false, &source);
        let pages = compose(&original);
        for design in DESIGNS {
            let bytes = pages.export(design).unwrap().bytes;
            let r = review(Package::new(&bytes), &original, &[("Hillside", typed)]);
            let expected = safe.unwrap_or("Hillside");
            assert_eq!(
                r.document.chapter(0).unwrap().source.text(),
                source.replace("Hillside", expected),
                "{design:?} {typed} {:?}",
                r.changes
            );
            let chapter = postext_engine::Parser::new().chapter(&r.document, 0).unwrap();
            let words = chapter.figure_words("a").unwrap();
            assert_eq!(&*words.caption.as_ref().unwrap().text, expected);
            assert_eq!(&*words.note.as_ref().unwrap().text, "Island.");
            assert_eq!(r.changes.iter().any(|e| e.reason == Some("figure-syntax")), safe.is_none());
        }
    }
}

fn picture_book(source: &str, config: serde_json::Value, placement: serde_json::Value) -> Document {
    let preset = json!({"id":"pictures","version":2,"name":"Illustrations","locale":"en",
        "configVersion":CONFIG_VERSION, "config":config,
        "chapters":[{"file":"chapter.md","title":"One"}],
        "resources":[{"id":"art","typeId":"figure","kind":"bitmap","placement":placement,
            "bitmap":{"width":1270,"height":1880,"fileId":"art.png","format":"png"},
            "caption":"Plate caption.","createdAt":0,"updatedAt":0}]});
    let files = std::collections::BTreeMap::<String, Arc<[u8]>>::from([
        ("preset.json".into(), serde_json::to_vec(&preset).unwrap().into()),
        ("chapter.md".into(), source.as_bytes().into()),
        ("art.png".into(), PNG.into()),
    ]);
    OpenOptions::default().from_provider(Arc::new(files)).unwrap()
}

#[test]
fn an_upright_vertical_cover_uses_both_physical_extents() {
    let mm = |value| json!({"value":value,"unit":"mm"});
    let config = json!({"page":{"sizePreset":"custom","width":mm(127),"height":mm(188)},
    "layout":{"writingMode":"vertical-rl"},
    "headingStyles":[{"id":"cover","breakBefore":true,"advancedDesign":{"enabled":true,"slot":{"elements":[
        {"id":"photo","kind":"image","resourceId":"art","placement":{"anchor":{"to":"bleed","edge":"top-left"},
            "size":{"width":mm(188),"height":"auto"}}},
        {"id":"title","kind":"text","content":"{titleText}","placement":{"anchor":{"to":"page","edge":"top-left"},
            "offset":{"x":mm(15),"y":mm(95)}}}
    ]}}}]});
    let doc = picture_book("# こころ {style=\"cover\"}\n\n本文。", config, json!({}));
    let file = Package::new(&doc.manuscript().unwrap().export(Format::Docx).unwrap().bytes);
    let xml = file.story();
    assert!(xml.contains(r#"behindDoc="1""#));
    assert!(xml.contains(r#"<wp:extent cx="4572000" cy="6768000"/>"#));
    assert!(xml.contains(r#"<w:textDirection w:val="tbRl"/>"#));
    assert!(xml.contains("こころ") && xml.contains("本文。"));
}

#[test]
fn a_plate_and_its_caption_stand_between_a_whole_list_and_the_following_text() {
    let source = "- First :ref{id=\"art\"}.\n- Last item.\n\nFollowing text.";
    let config = json!({"layout":{"layoutType":"double"},"captionStyle":{"descriptionItalic":true}});
    let doc = picture_book(source, config, json!({"plate":true}));
    for format in [Format::Docx, Format::DocxSemantic] {
        let file = Package::new(&doc.manuscript().unwrap().export(format).unwrap().bytes);
        let xml = file.story();
        let (before, after) = xml.split_once("ptx:figure:art").unwrap();
        assert!(before.contains("Last item."));
        let (plate, rest) = after.split_once("Following text.").unwrap();
        assert!(plate.contains("Plate caption."));
        if format == Format::Docx {
            assert!(plate.contains(r#"<w:type w:val="nextPage"/>"#));
            assert!(rest.contains(r#"<w:type w:val="nextPage"/>"#));
            assert!(plate.contains(r#"<w:i w:val="0"/><w:iCs w:val="0"/>"#));
        }
        let rev = review(file, &doc, &[("Last item.", "New item.")]);
        assert_eq!(rev.document.chapter(0).unwrap().source.text(), source.replace("Last item.", "New item."));
    }
}
