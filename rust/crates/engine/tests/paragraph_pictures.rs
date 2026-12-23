//! Placement belongs to the paragraph the reader sees. The authored
//! source, the first mention and each caption can all have different owners.
use postext_engine::{Chapter, Document, Edit, Engine, OpenOptions, Result, Snapshot, vdt::Role};
use serde_json::{Value, json};
use std::sync::Arc;

const FACE: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const ART: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");
const MENTION: &str = "See :ref{id=\"fig:lamp\"}.";
const DECLARATION: &str = "::resource{id=\"lamp\"}";

fn engine() -> Result<Engine> {
    let mut engine = Engine::new();
    for family in ["Lora", "Open Sans", "EB Garamond"] {
        engine.register_font(family, FACE)?;
    }
    Ok(engine)
}

fn book(markdown: &str) -> Result<Document> {
    let sample: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut cfg = sample["config"].clone();
    cfg["page"]["width"]["value"] = 256.into();
    cfg["page"]["height"]["value"] = 640.into();
    cfg["resourceTypes"] =
        json!([{"id":"figure","name":"Figure","captionPrefix":"Fig.","defaultPlacement":{"position":"paragraph"}}]);
    let mut lamp = json!({"id":"lamp","kind":"bitmap","typeId":"figure","createdAt":0,"updatedAt":0,
        "caption":"Lantern.","altText":"A light","bitmap":{"fileId":"lamp.png","format":"png","width":256,"height":48}});
    let mut chart = lamp.clone();
    chart["id"] = "chart".into();
    chart["caption"] = "Sailing directions.".into();
    lamp["placement"] = json!({"position":"paragraph"});
    let manifest = json!({"name":"Port","version":1,"id":"port","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"en","markdown":"one.md","config":cfg,"resources":[lamp,chart]});
    OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("one.md", "", markdown)],
        [("lamp.png".to_string(), Arc::from(ART))].into(),
    )
}

fn check_picture(v: &Snapshot, key: &str, text: &str, end: usize) {
    let loc = v.reference_location(key).unwrap_or_else(|| panic!("{key} in {text}"));
    let f = v.fragment(loc).unwrap();
    assert_eq!(f.role, Role::Figure);
    assert!(!f.floating);
    assert_eq!(v.reference_target(key).unwrap().block, f.block);
    let at = v.fragment_source(f).unwrap();
    assert_eq!(at.bytes(), end..end, "{text}");
    assert_eq!(at.start.utf16, text[..end].encode_utf16().count());
    assert_eq!(at.start, at.end);
    assert_eq!(v.source(f.block).unwrap().end, at.start);
}

#[test]
fn the_anchor_follows_the_entire_unit_in_both_source_encodings() -> Result<()> {
    let engine = engine()?;
    for unit in [
        MENTION.into(),
        format!("- {MENTION}\n- Last."),
        format!("# {MENTION}\n\n## Port\n\nOpening text."),
        format!("{MENTION}\n$$x$$\ncontinues."),
        format!(":::paragraphs\n{MENTION}\n\nLast.\n:::"),
        format!(":::columns{{count=2}}\n{MENTION}\n\nLast.\n:::"),
        format!(":::callout\nOuter.\n\n:::callout\n{MENTION}\n:::\n\nMore.\n:::"),
        format!("# {MENTION}\n\n:::callout\nOpening text.\n:::"),
    ] {
        let start = format!("Port.\n\n{unit}");
        let text = format!("{start}\n\nAfter.\n\n{DECLARATION}\n\n{MENTION}");
        let mut session = engine.session(book(&text)?)?;
        let first = session.compose()?;
        let prefix = "Mât 🏝 ";
        let fresh = session.edit(Edit::new(&first, 0, 0..0, prefix))?.snapshot;
        let reopened = engine.compose(&Document::from_bundle(&fresh.document().to_bundle()?)?)?;
        assert!(fresh.pages().eq(reopened.pages()));
        for (v, p) in [(&first, ""), (&fresh, prefix), (&reopened, prefix)] {
            check_picture(v, "fig:lamp", &format!("{p}{text}"), p.len() + start.len());
            assert_eq!(v.pages().flat_map(|page| page.fragments.iter()).filter(|f| f.role == Role::Figure).count(), 1);
            assert_eq!(v.reference_location("lamp"), v.reference_location("fig:lamp"));
            assert!(!v.diagnostics().iter().any(|d| d.code == "duplicate-anchor"));
        }
    }
    Ok(())
}

#[test]
fn the_first_mention_can_move_across_a_placement_on_each_revision() -> Result<()> {
    let engine = engine()?;
    let text = format!("Port.\n\n{DECLARATION}\n\n{MENTION}");
    let mut session = engine.session(book(&text)?)?;
    let original = session.compose()?;
    let first = original.fragment(original.reference_location("lamp").unwrap()).unwrap();
    let source = original.fragment_source(first).unwrap();
    assert_eq!(&text[source.bytes()], DECLARATION);
    let pair = format!(":ref{{id=chart}} {MENTION}");
    let updated = session.edit(Edit::new(&original, 0, 0..5, &pair))?.snapshot;
    let new_text = text.replacen("Port.", &pair, 1);
    check_picture(&updated, "lamp", &new_text, pair.len());
    check_picture(&updated, "chart", &new_text, pair.len());
    let chart = updated.reference_location("chart").unwrap();
    let lamp = updated.reference_location("lamp").unwrap();
    assert_eq!(updated.fragment(chart).unwrap().block, updated.fragment(lamp).unwrap().block);
    assert!(updated.fragment(chart).unwrap().bounds.bottom() <= updated.fragment(lamp).unwrap().bounds.y);
    assert!(updated.pages().eq(engine.compose(updated.document())?.pages()));
    let restored = session.edit(Edit::new(&updated, 0, 0..pair.len(), "Port."))?.snapshot;
    assert!(restored.pages().eq(original.pages()));
    assert!(restored.reference_location("chart").is_none());
    assert_eq!(original.fragment_source(first).unwrap(), source);
    Ok(())
}

#[test]
fn only_a_note_citation_has_no_geometry_and_one_precise_warning() -> Result<()> {
    let engine = engine()?;
    let text = format!("Port[^n].\n\n[^n]: Mât 🏝 {MENTION} {MENTION}");
    let mut session = engine.session(book(&text)?)?;
    let original = session.compose()?;
    let prefix = "Île. ";
    let edited = session.edit(Edit::new(&original, 0, 0..0, prefix))?.snapshot;
    for (v, p) in [(&original, ""), (&edited, prefix)] {
        let s = format!("{p}{text}");
        let found = v.diagnostics().iter().filter(|d| d.code == "paragraphCitedInNote").collect::<Vec<_>>();
        assert_eq!(found.len(), 1);
        let source = found[0].source.unwrap();
        assert_eq!(&s[source.bytes()], ":ref{id=\"fig:lamp\"}");
        assert_eq!(source.start.utf8, s.find(":ref").unwrap());
        assert_eq!(source.start.utf16, s[..source.start.utf8].encode_utf16().count());
        assert!(v.reference_location("lamp").is_none());
    }
    let body = format!("{prefix}{text}\n\n{MENTION}");
    let end = prefix.len() + text.len();
    let updated = session.edit(Edit::new(&edited, 0, end..end, &body[end..]))?.snapshot;
    check_picture(&updated, "lamp", &body, body.len());
    assert!(!updated.diagnostics().iter().any(|d| d.code == "paragraphCitedInNote"));
    assert!(updated.pages().eq(engine.compose(updated.document())?.pages()));
    Ok(())
}

#[cfg(feature = "publication")]
#[test]
fn the_uncomposed_word_story_keeps_the_list_and_the_original_source() -> Result<()> {
    use postext_engine::{Format, publication::word::WordDocument};
    let text = format!("- {MENTION}\n- Last.\n\nBetween.\n\n{DECLARATION}\n\nAfter.");
    let doc = book(&text)?;
    for format in [Format::Docx, Format::DocxSemantic] {
        let bytes = doc.manuscript()?.export(format)?.bytes;
        let part = postext_compress::unzip(&bytes, 16 << 20)
            .unwrap()
            .into_iter()
            .find(|f| f.name == b"word/document.xml")
            .unwrap();
        let body = String::from_utf8(part.data).unwrap();
        let tag = "w:val=\"ptx:figure:lamp\"";
        assert_eq!(body.matches(tag).count(), 1);
        let at = body.find(tag).unwrap();
        assert!(body.find("Last.").unwrap() < at && at < body.find("Between.").unwrap());
        assert!(!WordDocument::open(bytes)?.apply(&doc)?.changed());
    }
    Ok(())
}

#[test]
fn an_inserted_picture_keeps_the_caret_in_its_separately_authored_caption() -> Result<()> {
    use postext_engine::{Affinity, Position, ResourceField, Selection, Target};
    let text = format!(
        "{MENTION}\n\nAway.\n\n:::figure{{resource=\"lamp\" alt=\"Río\"}}\n::caption[The **river** bends.]\n::note[An editor.]\n:::\n"
    );
    let engine = engine()?;
    let mut session = engine.session(book(&text)?)?;
    let before = session.compose()?;
    let at = text.find("river").unwrap();
    let after = session.edit(Edit::new(&before, 0, at..at + 5, "coast"))?.snapshot;
    assert!(after.pages().eq(engine.compose(after.document())?.pages()));
    for (v, word) in [(&before, "river"), (&after, "coast")] {
        check_picture(v, "lamp", &text, MENTION.len());
        let pic = v.fragment(v.reference_location("lamp").unwrap()).unwrap();
        let field = v.figure_source(pic, ResourceField::Caption).unwrap();
        assert_eq!(&text.replace("river", word)[field.bytes()], format!("The **{word}** bends."));
        let caret = v.caret(Position::new(0, at), Affinity::Downstream).unwrap();
        assert_eq!(caret.block.index, 2);
        let selected = Selection::new(Position::new(0, at), Position::new(0, at + 5));
        let regions = v.highlights(&[selected])?;
        assert_eq!(regions.len(), 1);
        assert_eq!(regions, v.visible_highlights(&[selected], 0..v.page_count())?);
        let prose = Selection::new(Position::new(0, 0), Position::new(0, 3));
        let marks = v.highlights(&[prose])?;
        assert!(!marks.is_empty() && marks.iter().all(|m| m.line.is_some()));
        assert_eq!(marks, v.visible_highlights(&[prose], 0..v.page_count())?);
        assert_eq!(v.document().resource("lamp").unwrap().text(ResourceField::Caption), Some("Lantern."));
        assert!(pic.lines.iter().any(|l| l.text().contains(word)));
        let hit = v.hit_test(regions[0].location.page, regions[0].bounds.center()).unwrap();
        assert!(matches!(hit.target, Target::Text(_)));
        assert_eq!(hit.block, caret.block);
    }
    Ok(())
}

#[test]
fn the_exchange_index_counts_insertions_and_omissions_without_renaming_source_blocks() -> Result<()> {
    let engine = engine()?;
    for (s, index, end) in [
        (MENTION.to_string(), 2, 3),
        (format!("{DECLARATION}\n\n{MENTION}"), 1, 3),
        (format!("{MENTION}\n\nBetween.\n\n{DECLARATION}"), 2, 4),
        (format!(":::columns{{count=2}}\n{MENTION}\n\nMore.\n:::"), 7, 8),
        (format!(":::callout\n{MENTION}\n\nMore.\n:::"), 5, 6),
        (format!("Text[^n].\n\n{MENTION}\n\n[^n]: Note."), 3, 4),
        (format!("- {MENTION}\n- Last."), 3, 4),
    ] {
        let text = format!("Port.\n\n{s}\n\nAfter.");
        let mut session = engine.session(book(&text)?)?;
        let original = session.compose()?;
        let next = session.edit(Edit::new(&original, 0, 0..0, "Mât "))?.snapshot;
        for v in [&original, &next] {
            let picture = v.fragment(v.reference_location("lamp").unwrap()).unwrap();
            let last = v.reading_order().find(|r| r.first.lines.iter().any(|l| l.text() == "After.")).unwrap();
            assert_eq!(v.interchange_index(picture), index, "{s}");
            assert_eq!(v.interchange_index(last.first), end, "{s}");
            assert_eq!(v.chapter(0).unwrap().len() - 1, last.id.index);
        }
    }
    Ok(())
}

#[test]
fn a_paragraph_and_two_pictures_have_distinct_ordinals() -> Result<()> {
    let engine = engine()?;
    let text = format!("Port.\n\n:ref{{id=chart}} {MENTION}\n\nBetween.\n\n{DECLARATION}\n\nAfter.");
    let v = engine.compose(&book(&text)?)?;
    let order = v.reading_order().map(|r| (r.id.index, v.interchange_index(r.first))).collect::<Vec<_>>();
    assert_eq!(order, [(0, 0), (1, 1), (1, 2), (1, 3), (2, 4), (4, 5)]);
    Ok(())
}
