//! Verify actual DOCX parts and returned source, independently of the VDT.
#![cfg(all(feature = "pdf", feature = "raster"))]
#[path = "../examples/support/title_fixture.rs"]
mod input;

use base64::{Engine as _, engine::general_purpose::STANDARD};
use postext_compress::{ZipEntryInput, inflate_raw, unzip, zip};
use postext_engine::{
    CancellationToken, Document, Format, Result,
    publication::word::{ChangeStatus, WordDocument},
};
use serde_json::{Value, json};

fn export(span: &str, v: &Value, mode: Format) -> Result<(Document, Vec<u8>)> {
    let (engine, doc) = input::book(span, v)?;
    let result =
        engine.compose(&doc)?.export_with(mode, &input::options(v, "book.docx"), &CancellationToken::new(), |_| {})?;
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    Ok((doc, result.bytes))
}

fn read(bytes: &[u8]) -> (String, Value) {
    let entries = unzip(bytes, 16 << 20).unwrap();
    let part = |n: &str| std::str::from_utf8(&entries.iter().find(|e| e.name == n.as_bytes()).unwrap().data).unwrap();
    let root = roxmltree::Document::parse(part("customXml/item1.xml")).unwrap();
    let buf = STANDARD.decode(root.root_element().text().unwrap()).unwrap();
    let data = inflate_raw(&buf, 1 << 20).unwrap();
    (part("word/document.xml").to_owned(), serde_json::from_slice(&data).unwrap())
}

fn modify(bytes: &[u8], changes: &[(&str, &str)]) -> WordDocument {
    let mut entries = unzip(bytes, 16 << 20).unwrap();
    let story = &mut entries.iter_mut().find(|e| e.name == b"word/document.xml").unwrap().data;
    let mut text = std::str::from_utf8(story).unwrap().to_string();
    for &(before, after) in changes {
        let next = text.replacen(&format!(">{before}</w:t>"), &format!(">{after}</w:t>"), 1);
        assert_ne!(text, next, "{before}");
        text = next;
    }
    *story = text.into_bytes();
    WordDocument::open(zip(&entries
        .iter()
        .map(|e| ZipEntryInput { name: &e.name, data: &e.data, level: 0, dos_time: 0, dos_date: 0 })
        .collect::<Vec<_>>()))
    .unwrap()
}

#[test]
fn the_facsimile_has_distinct_editable_fields_and_a_read_only_mark() -> Result<()> {
    for span in ["page", "column"] {
        let v = input::fixture();
        let (doc, bytes) = export(span, &v, Format::DocxFacsimile)?;
        let (xml, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        assert_eq!(parts[0]["text"], "First light");
        assert_eq!(parts[0]["m"], json!([42, 11]));
        assert_eq!(parts[1]["text"], "Cape Verde");
        assert_eq!(parts[1]["m"], json!([68, 10]));
        assert_ne!(parts[0]["block"], parts[1]["block"]);
        assert!(!parts.iter().any(|f| f["text"] == "Navigation"));
        assert!(xml.contains("Brass lantern") && xml.contains("112233"));
        assert_eq!(xml.matches("<wp:anchor ").count(), 8);
        let initial = WordDocument::open(&bytes[..])?.apply(&doc)?;
        assert!(!initial.changed() && initial.changes.is_empty() && initial.diagnostics.is_empty());
        let revised = modify(
            &bytes,
            &[
                ("First light", "By day"),
                ("Cape Verde", "🌊 Cape Verde"),
                ("Navigation", "New text"),
                ("Study the diagram.", "Study the map."),
            ],
        );
        let result = revised.apply(&doc)?;
        assert!(result.changes.iter().all(|edit| edit.status == ChangeStatus::Applied));
        let expected = v["markdown"]
            .as_str()
            .unwrap()
            .replacen("First light", "By day", 1)
            .replace("Cape Verde", "🌊 Cape Verde")
            .replace("Study the diagram.", "Study the map.");
        assert_eq!(result.document.chapter(0).unwrap().source.text(), expected);
    }
    Ok(())
}

#[test]
fn a_mirrored_field_cannot_claim_the_same_units_twice() -> Result<()> {
    let mut v = input::fixture();
    let elements = v["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"].as_array_mut().unwrap();
    elements[2]["content"] = json!("{attr.lead}");
    let (doc, bytes) = export("page", &v, Format::DocxFacsimile)?;
    let (xml, map) = read(&bytes);
    assert_eq!(xml.matches("Cape Verde").count(), 2);
    assert_eq!(map["fragments"].as_array().unwrap().iter().filter(|f| f["text"] == "Cape Verde").count(), 1);
    let revised = modify(&bytes, &[("Cape Verde", "Cabo Verde")]).apply(&doc)?;
    assert_eq!(
        revised.document.chapter(0).unwrap().source.text(),
        v["markdown"].as_str().unwrap().replace("Cape Verde", "Cabo Verde")
    );
    Ok(())
}
#[test]
fn facsimile_projections_follow_clusters_and_preexisting_breaks() -> Result<()> {
    for name in [
        "Café offing",
        "🌊 Ligature",
        "Cafe\u{301} Island",
        "Cape\\nVerde",
        "Cape\\n\\nVerde",
        "A very long and very bright harbour entrance",
    ] {
        let mut v = input::fixture();
        let source =
            v["markdown"].as_str().unwrap().replace("Cape Verde", name).replace("First light {", "First *light* {");
        v["markdown"] = json!(source);
        let (doc, bytes) = export("column", &v, Format::DocxFacsimile)?;
        let (_, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        let lead = &parts[1];
        assert_eq!(lead["role"], "attr:heading:lead", "{name:?}: {lead:?}");
        let at = source[..source.find(name).unwrap()].encode_utf16().count();
        let units: Vec<_> = source.encode_utf16().collect();
        let written: Vec<_> = lead["text"].as_str().unwrap().encode_utf16().collect();
        let mut pos = 0;
        let (pairs, rest) = lead["m"].as_array().unwrap().as_chunks::<2>();
        assert!(rest.is_empty());
        for pair in pairs {
            let from = pair[0].as_i64().unwrap();
            let n = pair[1].as_u64().unwrap() as usize;
            if let Ok(start) = usize::try_from(from) {
                assert!(start >= at && start + n <= at + name.encode_utf16().count());
                assert_eq!(&written[pos..pos + n], &units[start..start + n]);
            } else {
                assert!(written[pos..pos + n].iter().all(|u| matches!(*u, 10 | 45 | 0x2010)), "{name:?}: {lead:?}");
            }
            pos += n;
        }
        assert_eq!(pos, written.len());
        let review = WordDocument::open(bytes)?.apply(&doc)?;
        assert!(!review.changed() && review.diagnostics.is_empty(), "{name:?}");
    }
    Ok(())
}

#[test]
fn clipped_or_mixed_attribute_text_does_not_claim_a_title() -> Result<()> {
    for content in ["On {attr.lead}", "{attr.lead} · {attr.slug}", "{attr.lead}"] {
        let mut v = input::fixture();
        let label = &mut v["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"][1];
        label["content"] = content.into();
        if content == "{attr.lead}" {
            label["overflow"] = "ellipsis".into();
            label["placement"]["size"]["width"]["value"] = 24.into();
        }
        let (_, bytes) = export("page", &v, Format::DocxFacsimile)?;
        let (_, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        assert_eq!(parts[0]["text"], "First light");
        assert_eq!(parts[1]["text"], "Study the diagram.", "{content} {:?}", parts[1]);
    }
    Ok(())
}

fn label_shapes(v: &Value, span: &str) -> Result<Vec<(i64, i64, i64)>> {
    let (_, bytes) = export(span, v, Format::DocxFacsimile)?;
    let (xml, _) = read(&bytes);
    let doc = roxmltree::Document::parse(&xml).unwrap();
    Ok(doc
        .descendants()
        .filter(|n| n.tag_name().name() == "anchor")
        .take(3)
        .map(|a| {
            let child = |tag| a.descendants().find(|n| n.tag_name().name() == tag).unwrap();
            let x = child("posOffset").text().unwrap().parse().unwrap();
            let y = child("positionV")
                .descendants()
                .find(|n| n.tag_name().name() == "posOffset")
                .unwrap()
                .text()
                .unwrap()
                .parse()
                .unwrap();
            let width = child("extent").attribute("cx").unwrap().parse().unwrap();
            (x, y, width)
        })
        .collect())
}

#[test]
fn the_free_measure_of_a_label_stops_before_a_neighbor() -> Result<()> {
    for span in ["page", "column"] {
        let v = input::fixture();
        let boxes = label_shapes(&v, span)?;
        assert_eq!(boxes, [(228600, 260096, 1244600), (228600, 488696, 1244600), (228600, 717296, 1244600)]);
        // The picture starts at 80 pt and ends above the generated mark.
        let mut beside = v.clone();
        let picture =
            &mut beside["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"][3]["placement"];
        picture["anchor"]["edge"] = "top-left".into();
        picture["offset"]["x"]["value"] = 60.into();
        picture["size"]["width"]["value"] = 10.into();
        picture["size"]["height"]["value"] = 12.into();
        let other = label_shapes(&beside, span)?;
        assert_eq!(other[0], (228600, 260096, 62 * 12700));
        assert_eq!(&other[1..], &boxes[1..]);
        // A centered line retains its physical origin and its two overhang margins.
        let mut centered = v.clone();
        centered["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"][0]["align"] = "center".into();
        let title = label_shapes(&centered, span)?[0];
        assert!(title.0 > boxes[0].0);
        assert_eq!(title.2, 611175);
    }
    Ok(())
}

fn logical(f: &Value, mode: Format) -> Result<(Document, Vec<u8>)> {
    use postext_engine::{Chapter, OpenOptions};
    let manifest = json!({
        "name": f["title"], "version": 1, "id": "stories", "locale": f["language"],
        "configVersion": postext_engine::CONFIG_VERSION, "markdown": "body.md",
        "config": f["config"], "resources": f["resources"]
    });
    let image = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("body.md", "", f["markdown"].as_str().unwrap())],
        [("lamp.png".into(), std::sync::Arc::from(&image[..]))].into_iter().collect(),
    )?;
    // No engine, registered face, page or snapshot.
    let story = doc.manuscript()?;
    let result = story.export_with(mode, &input::options(f, "book.docx"), &CancellationToken::new(), |_| {})?;
    assert!(result.diagnostics.is_empty(), "{:?}", result.diagnostics);
    assert_eq!(
        story.export_with(mode, &input::options(f, "book.docx"), &CancellationToken::new(), |_| {})?.bytes,
        result.bytes
    );
    let unchanged = WordDocument::open(&result.bytes[..])?.apply(&doc)?;
    assert!(
        !unchanged.changed() && unchanged.changes.is_empty() && unchanged.diagnostics.is_empty(),
        "{mode:?} edits {:?} diagnostics {:?}",
        unchanged.changes,
        unchanged.diagnostics
    );
    Ok((doc, result.bytes))
}

#[test]
fn logical_heading_keeps_the_source_and_selects_artwork_by_design() -> Result<()> {
    for mode in [Format::Docx, Format::DocxSemantic] {
        let f = input::fixture();
        let (doc, bytes) = logical(&f, mode)?;
        let (xml, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        assert_eq!(parts[0]["text"], "First light");
        assert_eq!(parts[1]["role"], "attr:heading:lead");
        assert_eq!(parts[1]["range"], json!([68, 78]));
        assert_eq!(xml.contains("Brass lantern"), mode == Format::Docx);
        assert_eq!(xml.contains("Navigation"), mode == Format::Docx);
        assert_eq!(xml.contains("<w:pBdr>"), mode == Format::Docx);
        assert!(!xml.contains("<wp:anchor "));
        let result = modify(&bytes, &[("First light", "Dawn"), ("Cape Verde", "🌊 Cabo Verde")]).apply(&doc)?;
        let expected =
            f["markdown"].as_str().unwrap().replacen("First light", "Dawn", 1).replace("Cape Verde", "🌊 Cabo Verde");
        assert_eq!(result.document.chapter(0).unwrap().source.text(), expected);
    }
    Ok(())
}

#[test]
fn manual_breaks_keep_independent_attribute_lines_editable() -> Result<()> {
    let mut f = input::fixture();
    f["markdown"] = json!(f["markdown"].as_str().unwrap().replace("Cape Verde", "Cape\\n\\nVerde"));
    for mode in [Format::Docx, Format::DocxSemantic] {
        let (doc, bytes) = logical(&f, mode)?;
        let (_, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        if mode == Format::Docx {
            assert_eq!(parts[1]["range"], json!([68, 72]));
            assert_eq!(parts[2]["range"], json!([76, 81]));
        } else {
            assert_eq!(parts[1]["text"], "Cape\nVerde");
            assert_eq!(parts[1]["atoms"][0]["kind"], "break");
        }
        let result = modify(&bytes, &[("Cape", "New"), ("Verde", "Island")]).apply(&doc)?;
        let expected = f["markdown"].as_str().unwrap().replace("Cape\\n\\nVerde", "New\\n\\nIsland");
        assert_eq!(result.document.chapter(0).unwrap().source.text(), expected);
        assert!(result.changes.iter().all(|edit| edit.status == ChangeStatus::Applied));
    }
    Ok(())
}

#[test]
fn duplicate_logical_labels_keep_two_real_bookmarks_and_one_authority() -> Result<()> {
    let mut f = input::fixture();
    f["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"][2]["content"] = "{attr.lead}".into();
    for mode in [Format::Docx, Format::DocxSemantic] {
        let (doc, bytes) = logical(&f, mode)?;
        let (_, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        assert_ne!(parts[1]["block"], parts[2]["block"]);
        for v in &parts[1..3] {
            assert_eq!(v["role"], "attr:heading:lead");
            assert_eq!(v["m"], json!([68, 10]));
        }
        let result = modify(&bytes, &[("Cape Verde", "East"), ("Cape Verde", "West")]).apply(&doc)?;
        assert!(!result.changed());
        assert_eq!(result.changes.len(), 2);
        assert!(result.changes.iter().all(|edit| edit.reason == Some("heading-copies")));
    }
    Ok(())
}

#[test]
fn a_heading_prefix_is_generated_only_where_the_story_prints_it() -> Result<()> {
    for (template, text, prefix) in [
        ("", "{chapterNumber}", "1 "),
        ("", "{numberDecimal}", ""),
        ("{1}", "{numberRoman}", "1 · "),
        ("{1}", "Navigation", ""),
        ("Chapter {1}", "{number}", "Chapter 1 · "),
    ] {
        let mut f = input::fixture();
        let level = &mut f["config"]["headings"]["levels"][0];
        level["numberingTemplate"] = json!(template);
        level["numberSeparator"] = json!(" · ");
        level["advancedDesign"]["slot"]["elements"][2]["content"] = json!(text);
        let (doc, bytes) = logical(&f, Format::DocxSemantic)?;
        let (_, map) = read(&bytes);
        let parts = map["fragments"].as_array().unwrap();
        let at = usize::from(!prefix.is_empty());
        if at != 0 {
            assert_eq!(parts[0]["text"], prefix);
            assert_eq!(parts[0]["target"]["kind"], "generated");
            assert_eq!(parts[0]["role"], "number");
        }
        assert_eq!(parts[at]["text"], "First light");
        let result = modify(&bytes, &[("First light", "Sunrise")]).apply(&doc)?;
        let expected = f["markdown"].as_str().unwrap().replacen("First light", "Sunrise", 1);
        assert_eq!(result.document.chapter(0).unwrap().source.text(), expected);
    }
    Ok(())
}

#[test]
fn word_columns_preserve_the_reading_order_and_their_source() -> Result<()> {
    let mut f = input::fixture();
    let elements = &mut f["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"];
    elements[0]["placement"]["offset"]["x"]["value"] = json!(120);
    elements[0]["placement"]["offset"]["y"]["value"] = json!(1);
    elements[2]["placement"]["offset"]["y"]["value"] = json!(0);
    let (doc, bytes) = logical(&f, Format::Docx)?;
    let (xml, map) = read(&bytes);
    assert!(xml.contains(r#"<w:tblGrid><w:gridCol w:w="1800"/><w:gridCol w:w="5800"/></w:tblGrid>"#));
    assert_eq!(xml.matches("<w:tc>").count(), 2);
    let parts = map["fragments"].as_array().unwrap();
    assert_eq!(parts[0]["text"], "Navigation");
    assert_eq!(parts[1]["text"], "Cape Verde");
    assert_eq!(parts[2]["text"], "First light");
    let result = modify(&bytes, &[("First light", "Sunrise"), ("Cape Verde", "Sal")]).apply(&doc)?;
    let expected = f["markdown"].as_str().unwrap().replacen("First light", "Sunrise", 1).replace("Cape Verde", "Sal");
    assert_eq!(result.document.chapter(0).unwrap().source.text(), expected);
    Ok(())
}

#[test]
fn unlisted_and_hidden_titles_keep_their_distinct_outline_and_visibility() -> Result<()> {
    for mode in [Format::Docx, Format::DocxSemantic] {
        let mut f = input::fixture();
        let level = &mut f["config"]["headings"]["levels"][0];
        level["numberingTemplate"] = json!("{1}");
        level["advancedDesign"]["enabled"] = json!(false);
        for (attr, hidden) in [("hidden", true), ("toc", false)] {
            let source = input::fixture()["markdown"]
                .as_str()
                .unwrap()
                .replace("#light lead", &format!("#light {attr}=\"{hidden}\" lead"));
            f["markdown"] = json!(source);
            let (_, bytes) = logical(&f, mode)?;
            let (xml, map) = read(&bytes);
            assert!(xml.contains(r#"<w:outlineLvl w:val="9"/>"#));
            assert_eq!(xml.matches("<w:vanish/>").count(), if hidden { 2 } else { 0 });
            assert_eq!(map["fragments"][0]["text"], "1 ");
        }
    }
    Ok(())
}

#[test]
fn logical_picture_retains_its_own_aspect_and_description() -> Result<()> {
    let mut f = input::fixture();
    let picture = &mut f["config"]["headings"]["levels"][0]["advancedDesign"]["slot"]["elements"][3];
    picture["fit"] = "cover".into();
    picture["placement"]["size"]["height"]["value"] = 12.into();
    picture["decorative"] = true.into();
    let (_, bytes) = logical(&f, Format::Docx)?;
    let (xml, _) = read(&bytes);
    assert!(xml.contains(r#"<wp:extent cx="635000" cy="762000"/>"#));
    assert!(xml.contains(r#"descr="Brass lantern""#));
    Ok(())
}

#[test]
fn an_edit_on_either_side_of_a_part_break_preserves_the_fence() -> Result<()> {
    for mode in [Format::DocxSemantic, Format::Docx] {
        let source = ":::part{number=\"I\" title=\"The long 🛶 \\\\ road home\"}\n:::\n\nText.";
        let doc =
            Document::book("Book", "en", vec![postext_engine::Chapter::new("one.md", "First", source)], json!({}))?;
        let bytes = doc.manuscript()?.export(mode)?.bytes;
        let (story, map) = read(&bytes);
        let title = map["fragments"].as_array().unwrap().iter().find(|f| f["role"] == "attr:part:title").unwrap();
        assert_eq!(title["text"], "The long 🛶\nroad home");
        assert_eq!(title["atoms"][0]["kind"], "break");
        assert_eq!(story.matches("<w:br/>").count(), 1);
        // A content control retains the original attribute as metadata.
        let xml = roxmltree::Document::parse(&story).unwrap();
        assert!(xml.descendants().filter(|n| n.is_text()).all(|n| !n.text().unwrap().contains("\\\\")));
        let original = WordDocument::open(bytes.clone())?.apply(&doc)?;
        assert!(original.changes.is_empty(), "{:?}", original.changes);
        let revision = modify(&bytes, &[("The long 🛶", "Another 🛶"), ("road home", "river")]).apply(&doc)?;
        assert!(revision.changes.iter().all(|edit| edit.status == ChangeStatus::Applied), "{:?}", revision.changes);
        assert_eq!(
            revision.document.chapter(0).unwrap().source.text(),
            source.replace("The long", "Another").replace("road home", "river")
        );
    }
    Ok(())
}

#[test]
fn the_speaker_and_balloon_already_share_a_paragraph() -> Result<()> {
    let source = ":::strip{split=\"* | * | * | * | * | *\"}\n::panel\nANNA: Extraordinary!\n::panel\nANNA: Congratulations!\n::panel\nANNA: Unbelievable!\n::panel\nANNA: Straightforward.\n::panel\nANNA: Notwithstanding…\n::panel\nANNA: Goodnight.\n:::\n";
    for mode in [Format::DocxSemantic, Format::Docx] {
        let doc = Document::book(
            "Book",
            "en",
            vec![postext_engine::Chapter::new("one.md", "First", source)],
            json!({"layout":{"layoutType":"double"}}),
        )?;
        let bytes = doc.manuscript()?.export(mode)?.bytes;
        let (story, _) = read(&bytes);
        if mode == Format::Docx {
            assert_eq!(story.matches("<w:tr>").count(), 3);
            assert_eq!(story.matches("<w:tc>").count(), 6);
        }
        let original = WordDocument::open(bytes.clone())?.apply(&doc)?;
        assert!(original.changes.is_empty(), "{:?}", original.changes);
        let revision = modify(&bytes, &[("ANNA", "MARIA"), ("Goodnight.", "Farewell.")]).apply(&doc)?;
        assert!(revision.changes.iter().all(|edit| edit.status == ChangeStatus::Applied), "{:?}", revision.changes);
        assert_eq!(
            revision.document.chapter(0).unwrap().source.text(),
            source.replacen("ANNA", "MARIA", 1).replace("Goodnight.", "Farewell.")
        );
    }
    Ok(())
}
