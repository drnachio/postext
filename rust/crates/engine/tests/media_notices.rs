//! Source checks belong to the first mention. A move records the column
//! left behind. Neither location can be inferred from the picture alone.
use postext_engine::{
    CancellationToken, Chapter, Edit, Engine, Error, OpenOptions, Result, Session, quality::MediaChange,
};
use serde_json::{Value, json};

const FACE: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const ART: &str = "::resource{id=\"ship\"}";

fn book(source: &str, mut resource: Value, columns: u8, vertical: bool) -> Result<Session> {
    let sample: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = sample["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    config["captionStyle"] = json!({"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},
        "gap":{"value":3,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"}});
    if columns == 2 {
        config["page"]["width"]["value"] = 332.into();
        config["layout"]["layoutType"] = "double".into();
    }
    if vertical {
        config["layout"]["writingMode"] = "vertical-rl".into();
    }
    resource["id"] = "ship".into();
    resource["typeId"] = "figure".into();
    resource["caption"] = "Costa.".into();
    let manifest = json!({"name":"Puerto","version":1,"id":"puerto","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"es","markdown":"one.md","config":config,"resources":[resource]});
    let doc =
        OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", source)], Default::default())?;
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, FACE)?;
    }
    engine.session(doc)
}

#[test]
fn first_reference_moves_in_both_encodings_and_repeated_mentions_stay_silent() -> Result<()> {
    let source = format!("Isla.\n\nVéase :ref{{id=ship}}.\n\nVéase :ref{{id=ship}}.\n\n:::pagebreak\n\n{ART}");
    let movie =
        json!({"kind":"video","video":{"source":"youtube","url":"vimeo.com/12"},"placement":{"position":"top"}});
    let mut session = book(&source, movie, 1, false)?;
    let before = session.compose()?;
    let notices = before.media_notices();
    assert_eq!(notices.len(), 2);
    assert_eq!(notices[0].change, MediaChange::VideoWithoutPoster);
    assert_eq!(notices[1].change, MediaChange::VideoUrlInvalid { url: "vimeo.com/12".into() });
    let range = notices[0].source;
    assert_eq!(range, notices[1].source);
    assert_eq!(&source[range.bytes()], ":ref{id=ship}");
    assert_eq!(range.start.utf8, source.find(":ref").unwrap());
    assert_eq!(notices[0].page, Some(0));
    let after = session.edit(Edit::new(&before, 0, 0..4, "Bahía 🌅"))?.snapshot;
    let new = after.media_notices();
    assert_eq!(new.len(), 2);
    assert_eq!(new[0].source.start.utf8, range.start.utf8 + "Bahía 🌅".len() - 4);
    assert_eq!(new[0].source.start.utf16, range.start.utf16 + "Bahía 🌅".encode_utf16().count() - 4);
    let cancel = CancellationToken::new();
    cancel.cancel();
    assert!(matches!(after.media_notices_with(&cancel), Err(Error::Cancelled)));
    assert_eq!(before.media_notices(), notices);
    assert_eq!(after.media_notices(), new);
    Ok(())
}

#[test]
fn an_unplaced_mention_has_no_destination_page_and_never_opens_movie_bytes() -> Result<()> {
    let movie = json!({"file":"REEL.MP4","placement":{"position":"top"}});
    let view = book(&format!("Cádiz 🌅.\n\n{ART}"), movie, 1, false)?.compose()?;
    let notices = view.media_notices();
    assert_eq!(notices.iter().map(|n| n.change.code()).collect::<Vec<_>>(), ["videoWithoutPoster", "videoWithoutUrl"]);
    assert!(notices.iter().all(|n| n.page.is_none() && n.resource.as_ref() == "ship"));
    let movie = json!({"file":"REEL.MP4","poster":"frame.PNG","width":120,"height":80,
        "video":{"url":"https://example.org/reel.mp4"}});
    assert!(book(ART, movie, 1, false)?.compose()?.media_notices().is_empty());
    assert!(book("Unused.", json!({"file":"REEL.MP4"}), 1, false)?.compose()?.media_notices().is_empty());
    Ok(())
}

fn picture() -> Value {
    json!({"kind":"bitmap","bitmap":{"fileId":"ship.png","width":64,"height":84,"format":"png"},
        "placement":{"position":"here"}})
}

#[test]
fn rotation_is_checked_only_on_a_vertical_noninline_first_use() -> Result<()> {
    let mut art = picture();
    art["placement"]["rotate"] = "cw".into();
    let text = format!("Mar.\n\n{ART}\n\nSur.");
    assert!(book(&text, art.clone(), 1, true)?.compose()?.media_notices().is_empty());
    art["placement"] = json!({"rotate":"cw"});
    assert!(book(&text, art.clone(), 1, false)?.compose()?.media_notices().is_empty());
    let findings = book(&text, art, 1, true)?.compose()?.media_notices();
    assert_eq!(findings.len(), 1);
    assert_eq!(findings[0].change, MediaChange::RotateIgnoredVertical);
    assert_eq!(&text[findings[0].source.bytes()], ART);
    assert_eq!(findings[0].page, Some(0));
    Ok(())
}

#[test]
fn vacant_space_uses_the_previous_column_and_a_two_line_threshold() -> Result<()> {
    for columns in [1, 2] {
        for (n, expected) in [(7, Some((80, 28.2))), (10, Some((32, 11.3))), (11, None)] {
            let text = format!("{}{ART}\n\nSur.", "Mar.\n\n".repeat(n));
            let view = book(&text, picture(), columns, false)?.compose()?;
            let items = view.media_notices();
            if let Some((empty_px, empty_mm)) = expected {
                assert_eq!(items.len(), 1);
                assert_eq!(items[0].change, MediaChange::ResourceMoved { empty_px, empty_mm });
                assert_eq!(items[0].page, Some(0));
                assert_eq!(&text[items[0].source.bytes()], ART);
                assert_eq!(view.reference_location("ship").unwrap().page, usize::from(columns == 1));
            } else {
                assert!(items.is_empty(), "{items:?}");
            }
        }
        for br in ["pagebreak", "columnbreak"] {
            let text = format!("Mar.\n\n:::{br}\n\n{ART}\n\nSur.");
            assert!(book(&text, picture(), columns, false)?.compose()?.media_notices().is_empty());
        }
    }
    Ok(())
}

#[test]
fn a_heading_tests_minimum_space_but_the_illustration_moves_independently() -> Result<()> {
    use postext_engine::vdt::Role;

    for cols in [1, 2] {
        let text = format!("Alba.\n\n## El puerto\n\n{ART}\n\nSur.");
        let mut session = book(&text, picture(), cols, false)?;
        let first = session.compose()?;
        assert!(first.media_notices().is_empty());
        let after = session.edit(Edit::new(&first, 0, 0..4, "La luz de la mañana en el puerto de Cádiz"))?.snapshot;
        let heading = after.page(0).unwrap().fragments.iter().find(|f| f.role == Role::Heading(2)).unwrap();
        assert_eq!(heading.column, 0);
        let art = after.reference_location("ship").unwrap();
        assert_eq!(art.page, usize::from(cols == 1));
        assert_eq!(after.fragment(art).unwrap().column, usize::from(cols == 2));
        assert_eq!(after.fragment(art).unwrap().bounds.y, 16.);
        let findings = after.media_notices();
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].change, MediaChange::ResourceMoved { empty_px: 112, empty_mm: 39.5 });
        assert_eq!(findings[0].page, Some(0));
        assert!(first.media_notices().is_empty());
    }
    Ok(())
}

#[test]
fn a_manual_separator_leaves_the_minimum_room_under_the_preceding_heading() -> Result<()> {
    use postext_engine::vdt::Role;

    for how in ["pagebreak", "columnbreak"] {
        let source = format!("{}Alba.\n\n## El puerto\n\n:::{how}\n\n{ART}\n\nSur.", "Ría.\n\n".repeat(7));
        let v = book(&source, picture(), 1, false)?.compose()?;
        assert_eq!(v.page_count(), 3);
        assert!(v.page(1).unwrap().fragments.iter().any(|f| f.role == Role::Heading(2)));
        assert_eq!(v.reference_location("ship").unwrap().page, 2);
        assert!(v.media_notices().is_empty());
    }
    Ok(())
}

fn placed(position: &str) -> Value {
    let mut image = picture();
    image["placement"] = json!({"position":position});
    image
}

#[test]
fn an_upright_picture_keeps_the_column_or_sheet_opened_by_the_break() -> Result<()> {
    for (columns, how, page, x, y) in [
        (1, "pagebreak", 1, 16., 16.),
        (1, "columnbreak", 1, 16., 16.),
        (2, "pagebreak", 1, 28., 16.),
        (2, "columnbreak", 0, 28., 118.),
    ] {
        let text = format!("Alba.\n\n:::{how}\n\n{ART}");
        let v = book(&text, placed("bottom"), columns, true)?.compose()?;
        assert_eq!(v.page_count(), page + 1);
        let location = v.reference_location("ship").unwrap();
        assert_eq!(location.page, page);
        let f = v.fragment(location).unwrap();
        assert!(f.floating);
        let r = f.page_bounds();
        assert_eq!((r.x, r.y), (x, y));
    }
    Ok(())
}

#[test]
fn a_float_uses_its_first_citation_and_keeps_its_declared_owner() -> Result<()> {
    for vertical in [false, true] {
        let text = format!("Alba. Véase :ref{{id=ship}}.\n\n:::pagebreak\n\n{ART}");
        let mut session = book(&text, placed("auto"), 1, vertical)?;
        let v = session.compose()?;
        let location = v.reference_location("ship").unwrap();
        assert_eq!(location.page, 0);
        let f = v.fragment(location).unwrap();
        assert!(f.floating);
        assert_eq!(f.block.index, 2);
        let r = f.page_bounds();
        assert!((r.y - if vertical { 16. } else { 108.2 }).abs() < 1e-6);
        assert_eq!(r.x, 16.);
        assert_eq!(v.page_count(), 2);

        let after = session.edit(Edit::new(&v, 0, 0..text.find('\n').unwrap(), "Alba."))?.snapshot;
        let new = after.reference_location("ship").unwrap();
        assert_eq!(new.page, 1);
        assert_eq!(after.fragment(new).unwrap().page_bounds().x, if vertical { 96. } else { 16. });
        assert_eq!(v.reference_location("ship").unwrap().page, 0);
    }
    Ok(())
}

#[test]
fn a_second_separator_skips_a_reserved_head_but_collapses_an_empty_page() -> Result<()> {
    for (citation, count) in [("", 2), (" Véase :ref{id=ship}.", 3)] {
        let text = format!("Alba.{citation}\n\n:::pagebreak\n\n:::pagebreak\n\n{ART}\n\nSur.");
        let v = book(&text, placed("top"), 1, false)?.compose()?;
        assert_eq!(v.page_count(), count);
        let art = v.reference_location("ship").unwrap();
        assert_eq!(art.page, 1);
        assert_eq!(v.fragment(art).unwrap().bounds.y, 16.);
        let last = v.page(count - 1).unwrap().fragments.iter().find(|f| !f.floating).unwrap();
        assert_eq!(last.bounds.y, if citation.is_empty() { 144. } else { 16. });
    }
    Ok(())
}

#[test]
fn legacy_diagnostics_keep_their_codes_at_the_first_mention_or_vacated_column() -> Result<()> {
    let mut turned = placed("auto");
    turned["placement"]["rotate"] = "cw".into();
    let mut session =
        book(&format!("Isla.\n\nVéase :ref{{id=ship}}.\n\n:::pagebreak\n\n{ART}"), turned.clone(), 1, true)?;
    let first = session.compose()?;
    let changed = session.edit(Edit::new(&first, 0, 0..4, "Bahía 🌅"))?.snapshot;
    let tail = book(&format!("Isla.\n\n:::pagebreak\n\n{ART}"), turned, 1, true)?.compose()?;
    for (view, expected) in [(&first, Some(0)), (&changed, Some(0)), (&tail, None), (&first, Some(0))] {
        let d = view.diagnostics().iter().filter(|d| d.code == "rotateIgnoredVertical").collect::<Vec<_>>();
        let notices = view.media_notices();
        assert_eq!((d.len(), notices.len()), (1, 1));
        assert_eq!((d[0].source, d[0].page), (Some(notices[0].source), notices[0].page));
        assert_eq!(d[0].page, expected);
    }
    let text = format!("{}{ART}\n\nSur.", "Ría.\n\n".repeat(6));
    let inline = book(&text, picture(), 1, true)?.compose()?;
    let moves = inline.media_notices();
    let reports = inline.diagnostics().iter().filter(|d| d.code == "resourceMoved").collect::<Vec<_>>();
    assert_eq!((moves.len(), reports.len()), (1, 1));
    assert_eq!(reports[0].page, Some(0));
    assert_eq!(reports[0].source, Some(moves[0].source));
    Ok(())
}

#[test]
fn a_paragraph_picture_reports_the_unused_space_at_its_insertion_point() -> Result<()> {
    let mut art = picture();
    art["placement"]["position"] = "paragraph".into();
    for columns in [1, 2] {
        let start = format!("{}See :ref{{id=ship}}.", "Mar.\n\n".repeat(6));
        let text = format!("{start}\n\nSur.\n\n{ART}");
        let mut session = book(&text, art.clone(), columns, false)?;
        let before = session.compose()?;
        let prefix = "Ó ";
        let after = session.edit(Edit::new(&before, 0, 0..0, prefix))?.snapshot;
        for (v, p) in [(&before, ""), (&after, prefix)] {
            let end = p.len() + start.len();
            let notices = v.media_notices();
            assert_eq!(notices.len(), 1);
            let n = &notices[0];
            assert_eq!(n.change, MediaChange::ResourceMoved { empty_px: 80, empty_mm: 28.2 });
            assert_eq!(n.page, Some(0));
            assert_eq!(n.source.bytes(), end..end);
            assert_eq!(n.source.start.utf16, p.encode_utf16().count() + start.encode_utf16().count());
            let loc = v.reference_location("ship").unwrap();
            assert_eq!(loc.page, usize::from(columns == 1));
            assert_eq!(v.fragment_source(v.fragment(loc).unwrap()), Some(n.source));
            for d in v.diagnostics().iter().filter(|d| d.code == "resourceMoved") {
                assert_eq!((d.source, d.page), (Some(n.source), n.page));
            }
        }
    }
    Ok(())
}
