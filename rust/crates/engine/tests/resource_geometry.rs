use postext_engine::{
    Affinity::{Downstream, Upstream},
    Document, Engine, LineId, Location, OpenOptions, Point, ResourceField as Field, ResourceTarget, Result, Snapshot,
    Target,
    vdt::LineRole,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

const SOURCE: &str = r#"::resource{id="hours"}"#;
const LATIN: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
const ARABIC: &[u8] = include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/arabic/amiri-subset.ttf");
const JAPANESE: &[u8] =
    include_bytes!("../../../../packages/postext-pdf/src/__tests__/fixtures/cjk/noto-serif-jp-vertical.ttf");
fn engine() -> Engine {
    let mut e = Engine::new();
    for family in ["EB Garamond", "Lora", "Open Sans"] {
        e.register_font(family, LATIN).unwrap();
    }
    e.register_font("Amiri", ARABIC).unwrap();
    e.register_font("Noto", JAPANESE).unwrap();
    e
}
fn book(md: &str, caption: &str, rows: Value, config: Value) -> Result<Document> {
    let spec = json!({"name":"Test","id":"test","version":2,"locale":"en-us","configVersion":postext_engine::CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Test"}],
        "resources":[{"id":"hours","kind":"table","typeId":"table","caption":caption,
            "note":"Light *blue* sky.","altText":"Hours","placement":{"position":"here"},
            "table":{"model":{"headerRowCount":0,"rows":rows}}}]});
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    files.insert("preset.json".into(), serde_json::to_vec(&spec).unwrap().into());
    files.insert("sample.md".into(), md.as_bytes().into());
    OpenOptions::default().from_provider(Arc::new(files))?.with_config(config)
}
fn ids(view: &Snapshot, role: LineRole) -> Vec<LineId> {
    let mut out = vec![];
    for (page, p) in view.pages().enumerate() {
        for (fragment, f) in p.fragments.iter().enumerate() {
            for (line, l) in f.lines.iter().enumerate() {
                if l.role == role {
                    out.push(LineId { location: Location { page, fragment }, line })
                }
            }
        }
    }
    out
}
fn center(view: &Snapshot, id: LineId) -> Point {
    view.fragment(id.location).unwrap().transform.apply(view.line(id).unwrap().advance_bounds().center())
}

#[test]
fn merged_columns_have_distinct_source_and_grid_addresses() -> Result<()> {
    let visible = json!({"content":"After"});
    for (row, column) in [
        (json!([{"content":"Before","colSpan":2},visible]), 1),
        (json!([{"content":"Before","colSpan":2},{"content":"","hiddenBy":{"row":0,"col":0}},visible]), 2),
    ] {
        let doc = book(SOURCE, "Table", json!([row]), json!({}))?;
        let view = engine().compose(&doc)?;
        let id = ids(&view, LineRole::Cell(0, 2))[0];
        let raw = Field::Cell { row: 0, column };
        let target = ResourceTarget::new("hours", raw);
        assert_eq!(view.resource_target(id), Some(target.clone()));
        let point = center(&view, id);
        assert_eq!(view.hit_test(id.location.page, point).unwrap().target, Target::Cell(0, 2));
        let caret = view.resource_caret_at(id.location.page, point).unwrap();
        assert_eq!(caret.target, target);
        assert_eq!(view.resource_caret(id.location, raw, 0, Downstream).unwrap().line, id);
        assert_eq!(view.resource_highlights(id.location, raw, 0..5)?[0].line, id);
        let updated = doc.replace_resource(&caret.target, 0..5, "Now")?;
        assert_eq!(target.text(&updated), Some("Now"));
        assert_eq!(engine().compose(&updated)?.line(id).unwrap().text(), "Now");
    }
    Ok(())
}

#[test]
fn label_link_offsets_and_graphemes_are_local_to_their_fields() -> Result<()> {
    let caption = "One *red* 🏮 spot.";
    let cell = "An [office](https://a.com) e\u{301}👩\u{200d}🔬.";
    let doc = book(SOURCE, caption, json!([[{"content":cell}]]), json!({}))?;
    let view = engine().compose(&doc)?;
    let id = ids(&view, LineRole::Caption)[0];
    let row = view.line(id).unwrap();
    let location = id.location;
    let range = view.resource_range(id).unwrap();
    assert_eq!(range.bytes(), 0..caption.len());
    assert_eq!(range.utf16(), 0..caption.encode_utf16().count());
    assert_eq!(range.target.field, Field::Caption);
    let at = view.resource_caret(location, Field::Caption, 0, Downstream).unwrap();
    assert_eq!(at.revision, view.revision());
    assert!(at.start.x > row.origin().x);
    assert!(at.bounds(2.).contains(at.center()));
    let over_label = Point::new((at.start.x + row.origin().x) * 0.5, at.center().y);
    assert!(view.hit_test(location.page, over_label).is_some());
    assert!(view.resource_caret_at(location.page, over_label).is_none());
    assert!(view.carets(id).is_none());
    assert_eq!(view.line_range(id).unwrap().bytes(), 0..SOURCE.len());
    let red = view.resource_highlights(location, Field::Caption, 5..8)?;
    assert_eq!(red.len(), 1);
    assert_eq!(red[0].source.bytes(), 5..8);
    assert!(view.resource_highlights(location, Field::Caption, 4..5)?.is_empty());
    assert!(view.resource_highlights(location, Field::Caption, 5..5)?.is_empty());
    let lantern = caption.find('🏮').unwrap();
    let units = caption[..lantern].encode_utf16().count();
    let emoji = view.resource_highlights(location, Field::Caption, lantern..lantern + 4)?;
    assert_eq!(emoji[0].source.utf16(), units..units + 2);
    assert!(range.target.at_utf16(&doc, units + 1).is_err());
    assert!(view.resource_highlights(location, Field::Caption, lantern..lantern + 1).is_err());
    assert!(view.resource_caret(location, Field::Caption, lantern + 2, Downstream).is_none());
    let note = ids(&view, LineRole::ResourceNote)[0];
    let note_text = view.resource_range(note).unwrap();
    assert_eq!(note_text.target.field, Field::Note);
    assert_eq!(note_text.bytes(), 0.."Light *blue* sky.".len());
    assert!(view.resource_caret(location, Field::Alt, 0, Upstream).is_none());
    let target = ResourceTarget::new("hours", Field::Alt);
    assert!(view.visible_resource_highlights(&target, 0..5, 0..1)?.is_empty());
    let id = ids(&view, LineRole::Cell(0, 0))[0];
    let field = Field::Cell { row: 0, column: 0 };
    let edges = view.resource_carets(id).unwrap();
    let boundaries: Vec<_> = cell.grapheme_indices(true).map(|(i, _)| i).chain([cell.len()]).collect();
    for edge in &edges {
        assert!(boundaries.contains(&edge.offset.utf8), "{edge:?}");
        assert_eq!(edge.target.at_byte(&doc, edge.offset.utf8)?, edge.offset);
        assert_eq!(edge.target.at_utf16(&doc, edge.offset.utf16)?, edge.offset);
        let again = view.resource_caret(location, field, edge.offset.utf8, edge.affinity).unwrap();
        assert_eq!(again, *edge);
    }
    let link = cell.find("office").unwrap();
    for byte in link..=link + 6 {
        assert!(edges.iter().any(|e| e.offset.utf8 == byte));
    }
    let syntax = cell.find("https").unwrap();
    assert!(view.resource_highlights(location, field, syntax..syntax + 5)?.is_empty());
    let accent = cell.find("e\u{301}").unwrap();
    assert_eq!(view.resource_highlights(location, field, accent..accent + 1)?[0].source.bytes(), accent..accent + 3);
    let scientist = cell.find("👩").unwrap();
    assert_eq!(
        view.resource_highlights(location, field, scientist..scientist + 4)?[0].source.bytes(),
        scientist..cell.len() - 1
    );
    let fill = view.hit_test(location.page, center(&view, id)).unwrap();
    assert_eq!(fill.target, Target::Cell(0, 0));
    assert!(view.resource_caret_at(location.page, fill.bounds.origin()).is_none());
    assert!(view.resource_caret_at(location.page, Point::new(f64::NAN, 0.)).is_none());
    Ok(())
}

#[test]
fn repeated_occurrences_share_text_but_keep_their_own_page_geometry() -> Result<()> {
    let md = format!("{SOURCE}\n\n:::pagebreak\n\n{SOURCE}");
    let caption = "Repeat the caption across the available width. ".repeat(4);
    let doc = book(
        &md,
        &caption,
        json!([[{"content":"One"}]]),
        json!({"page":{"width":{"value":180,"unit":"pt"},"height":{"value":320,"unit":"pt"},"margins":{"top":{"value":18,"unit":"pt"},"bottom":{"value":18,"unit":"pt"},"left":{"value":18,"unit":"pt"},"right":{"value":18,"unit":"pt"}}}}),
    )?;
    let view = engine().compose(&doc)?;
    let table = ids(&view, LineRole::Cell(0, 0));
    assert_eq!(table.len(), 2);
    let target = ResourceTarget::new("hours", Field::Caption);
    let visible = view.visible_resource_highlights(&target, 0..caption.len(), 0..view.page_count())?;
    for id in &table {
        let here = view.resource_highlights(id.location, Field::Caption, 0..caption.len())?;
        assert!(here.len() >= 2);
        let same = visible.iter().filter(|h| h.line.location == id.location).cloned().collect::<Vec<_>>();
        assert_eq!(same, here);
        let slice =
            view.visible_resource_highlights(&target, 0..caption.len(), id.location.page..id.location.page + 1)?;
        assert!(slice.iter().all(|h| h.line.location.page == id.location.page));
        for h in &here {
            let range = view.resource_range(h.line).unwrap();
            assert_eq!(range.target, target);
            let edge = view.resource_caret(id.location, Field::Caption, h.source.start.utf8, Downstream).unwrap();
            assert_eq!(edge.line, h.line);
            let point = h.bounds.center();
            assert_eq!(view.resource_caret_at(id.location.page, point).unwrap().line, h.line);
        }
    }
    assert!(table[0].location.page < table[1].location.page);
    assert!(view.visible_resource_highlights(&target, 0..5, view.page_count()..usize::MAX)?.is_empty());
    assert!(view.visible_resource_highlights(&target, 0..usize::MAX, 0..0).is_err());
    Ok(())
}

#[test]
fn a_mixed_direction_cell_exposes_both_affinities() -> Result<()> {
    let s = "السلام AV السلام";
    let doc =
        book(SOURCE, "Arabic", json!([[{"content":s}]]), json!({"bodyText":{"fontFamily":"Amiri","direction":"rtl"}}))?;
    let view = engine().compose(&doc)?;
    let id = ids(&view, LineRole::Cell(0, 0))[0];
    let cell = Field::Cell { row: 0, column: 0 };
    let boundary = s.find("AV").unwrap();
    let a = view.resource_caret(id.location, cell, boundary, Upstream).unwrap();
    let b = view.resource_caret(id.location, cell, boundary, Downstream).unwrap();
    assert_eq!(a.offset, b.offset);
    assert!(a.rtl && !b.rtl);
    assert_ne!(a.start, b.start);
    let visual = view.resource_carets(id).unwrap();
    assert!(visual.windows(2).all(|p| p[0].start.x <= p[1].start.x));
    assert!(visual.contains(&a) && visual.contains(&b));
    let regions = view.resource_highlights(id.location, cell, 0..s.len())?;
    assert!(regions.iter().any(|r| r.rtl));
    assert!(regions.iter().any(|r| !r.rtl));
    for r in regions {
        let edge = view.resource_caret_at(id.location.page, r.bounds.center()).unwrap();
        assert_eq!(edge.line, id);
        assert!(edge.offset.utf8 <= s.len());
    }
    Ok(())
}

#[test]
fn objects_in_vertical_flow_keep_their_own_upright_text_axes() -> Result<()> {
    let s = "紅樓夢好讀。";
    let doc = book(
        SOURCE,
        s,
        json!([[{"content":s}]]),
        json!({"bodyText":{"fontFamily":"Noto"},"layout":{"writingMode":"vertical-rl"}}),
    )?;
    let view = engine().compose(&doc)?;
    let id = ids(&view, LineRole::Cell(0, 0))[0];
    let cell = Field::Cell { row: 0, column: 0 };
    let start = view.resource_caret(id.location, cell, 0, Downstream).unwrap();
    let next = view.resource_caret(id.location, cell, "紅".len(), Downstream).unwrap();
    // Resource text stays horizontal even on a vertical-rl page.
    assert!(!start.writing.vertical(), "{start:?}");
    assert!(next.start.x > start.start.x);
    assert_eq!(next.end.x, next.start.x);
    assert!(next.end.y > next.start.y);
    let regions = view.resource_highlights(id.location, cell, 0.."紅".len())?;
    assert_eq!(regions.len(), 1);
    let hit = view.resource_caret_at(id.location.page, regions[0].bounds.center()).unwrap();
    assert_eq!(hit.line, id);
    assert!((regions[0].bounds.width - (next.start.x - start.start.x)).abs() < 1e-6);
    Ok(())
}
