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
    assert_eq!(view.chapter_position_at(location.page, at.center()).unwrap().byte, 0);
    assert!(view.caret_at(location.page, at.center()).is_none());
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

fn resource_view(input: &str, resource: Value, config: Value) -> Result<Snapshot> {
    resources_view(input, &[resource], config)
}

fn resources_view(input: &str, resources: &[Value], config: Value) -> Result<Snapshot> {
    let spec = json!({"name":"Test","id":"test","version":2,"locale":"en-us","configVersion":postext_engine::CONFIG_VERSION,
        "chapters":[{"file":"sample.md","title":"Test"}],"resources":resources});
    let mut files = BTreeMap::<String, Arc<[u8]>>::new();
    files.insert("preset.json".into(), serde_json::to_vec(&spec).unwrap().into());
    files.insert("sample.md".into(), input.as_bytes().into());
    let doc = OpenOptions::default().from_provider(Arc::new(files))?.with_config(config)?;
    engine().compose(&doc)
}

#[test]
fn turns_have_one_page_transform_shared_by_carets_hits_and_paint() -> Result<()> {
    use postext_engine::{Command, Owner, Transform, vdt::Object};
    for turn in ["cw", "ccw"] {
        let view = resource_view(
            &format!("First.\n\n{SOURCE}\n\nLast."),
            json!({
            "kind":"table","typeId":"table","id":"hours","caption":"Try *again*.",
            "placement":{"rotate":turn},"table":{"model":{"rows":[[{"content":"One"}],[{"content":"Two"}]]}}}),
            json!({"layout":{"layoutType":"double"}}),
        )?;
        assert_eq!(view.page_count(), 2);
        let id = ids(&view, LineRole::Cell(1, 0))[0];
        let f = view.fragment(id.location).unwrap();
        assert_eq!(id.location.page, 1);
        assert!(f.floating);
        let Object::Table(t) = f.object.as_deref().unwrap() else { panic!() };
        let p = center(&view, id);
        assert_ne!(f.transform, Transform::IDENTITY);
        let hit = view.hit_test(1, p).unwrap();
        assert_eq!(hit.target, Target::Cell(1, 0));
        assert_eq!(hit.bounds, f.transform.bounds(t.grid_cell(1, 0).unwrap().bounds));
        let c = view.resource_caret_at(1, p).unwrap();
        assert_eq!(c.line, id);
        assert_eq!(c.start.y, c.end.y);
        assert_eq!(c.start.x > c.end.x, turn == "cw");
        assert!(view.chapter_position_at(1, p).is_none());
        let marks = view.resource_highlights(id.location, c.target.field, 0..3)?;
        assert_eq!(marks[0].bounds, f.transform.bounds(view.line(id).unwrap().advance_bounds()));
        let mut group = false;
        let mut text = false;
        view.display_region(1, marks[0].bounds)?.replay(|cmd| -> Result<()> {
            match cmd {
                Command::Push(g) if matches!(g.owner,Owner::Fragment(_,pos) if pos==id.location) => {
                    assert_eq!(g.transform, f.transform);
                    group = true;
                }
                Command::Glyphs(g) if g.text == "Two" => text = true,
                _ => (),
            }
            Ok(())
        })?;
        assert!(group && text);
    }
    Ok(())
}

#[test]
fn preflight_uses_physical_image_bounds_and_unturned_density() -> Result<()> {
    let view = resource_view(
        SOURCE,
        json!({
        "kind":"bitmap","typeId":"figure","id":"hours","caption":"Photograph.",
        "placement":{"rotate":"cw"},
        "bitmap":{"fileId":"sample.png","width":120,"height":60,"resolution":150,"format":"png"}}),
        json!({"layout":{"layoutType":"single"}}),
    )?;
    let id = ids(&view, LineRole::Caption)[0];
    let f = view.fragment(id.location).unwrap();
    let img = view.page(id.location.page).unwrap().images().next().unwrap();
    let report = view.preflight()?;
    assert_eq!(report.images.len(), 1);
    let sample = &report.images[0];
    assert_eq!(sample.bounds, f.transform.bounds(img.bounds));
    assert!((sample.ppi - 150.).abs() < 1e-6);
    for issue in &report.issues {
        if issue.kind() == "lowImageResolution" {
            assert_eq!(issue.rect, Some(sample.bounds));
        }
    }
    Ok(())
}

#[test]
fn consecutive_plates_share_an_anchor_but_keep_their_own_sheets() -> Result<()> {
    let count = 128;
    let mut plates = Vec::new();
    let mut input = String::from("First.\n\n");
    for i in 0..count {
        input.push_str(&format!("::resource{{id=\"map-{i}\"}}\n\n"));
        plates.push(json!({
            "kind":"table","typeId":"table","id":format!("map-{i}"),"caption":"Map.",
            "placement":{"rotate":"cw"},"table":{"model":{"rows":[[{"content":"One"}]]}}
        }));
    }
    // A second reference to a named float doesn't place a second copy.
    input.push_str("::resource{id=\"map-0\"}\n\nLast.");
    let view = resources_view(&input, &plates, json!({"layout":{"layoutType":"double"}}))?;
    assert_eq!(view.page_count(), count + 1);
    let lines = ids(&view, LineRole::Cell(0, 0));
    assert_eq!(lines.len(), count);
    for (i, id) in lines.iter().enumerate() {
        assert_eq!(id.location.page, i + 1);
        assert!(view.fragment(id.location).unwrap().floating);
    }
    Ok(())
}

#[test]
fn all_column_float_slots_and_inline_gaps_have_distinct_positions() -> Result<()> {
    let table = |placement: Value| {
        json!({"kind":"table","typeId":"table","id":"hours","caption":"Map.",
            "placement":placement,"table":{"model":{"rows":[[{"content":"One"}]]}}})
    };
    let settings = json!({"layout":{"layoutType":"double"}});
    let doc = format!("Opening.\n\n{SOURCE}\n\nClosing.");
    for columns in [json!(2), json!(3), json!("2")] {
        let view = resource_view(&doc, table(json!({"position":"bottom","columns":columns})), settings.clone())?;
        let location = ids(&view, LineRole::Cell(0, 0))[0].location;
        let f = view.fragment(location).unwrap();
        assert!(f.floating);
        let area = view.styles().page.content_area(0);
        assert!((f.bounds.width - area.width).abs() < 0.01);
        let bottom =
            ids(&view, LineRole::Body).into_iter().map(|id| view.line(id).unwrap().bounds.bottom()).fold(0., f64::max);
        assert!((f.bounds.y - bottom - view.styles().body.text.leading).abs() < 0.01);
    }
    let here = table(json!({"position":"here","span":"page"}));
    let regular = resource_view(&doc, here.clone(), settings.clone())?;
    let compact = resource_view(&doc, here, json!({"layout":{"layoutType":"double","inlineResourceGap":"above"}}))?;
    let last_y = |v: &Snapshot| v.line(*ids(v, LineRole::Body).last().unwrap()).unwrap().bounds.y;
    assert!((last_y(&regular) - last_y(&compact) - regular.styles().body.text.leading).abs() < 0.01);
    Ok(())
}

#[test]
fn adjacent_column_floats_keep_their_group_and_do_not_cover_body_lines() -> Result<()> {
    for direction in ["ltr", "rtl"] {
        for (columns, span) in [(3, 2), (4, 2), (4, 3)] {
            let resource = json!({"kind":"table","typeId":"table","id":"hours","caption":"Map.",
                "placement":{"columns":span,"position":"top"},
                "table":{"model":{"rows":[[{"content":"One"}]]}}});
            let view = resource_view(
                &format!("First.\n\n{SOURCE}\n\nSecond."),
                resource,
                json!({"direction":direction,"layout":{"layoutType":"multiple","columnCount":columns}}),
            )?;
            let frames = view.styles().page.frames(0, direction == "rtl");
            let id = ids(&view, LineRole::Cell(0, 0))[0];
            let f = view.fragment(id.location).unwrap();
            assert!(f.floating);
            let area = frames[1].union(frames[span]);
            assert!((f.bounds.width - area.width).abs() < 0.01);
            assert!((f.bounds.x - area.x).abs() < 0.01);
            for line in ids(&view, LineRole::Body) {
                assert!(!f.page_bounds().contains(center(&view, line)));
            }
            assert!(!view.diagnostics().iter().any(|d| d.code == "float-convergence"));
        }
    }
    Ok(())
}

#[test]
fn an_opening_float_does_not_follow_the_text_it_displaced() -> Result<()> {
    let view = resource_view(
        &format!("{SOURCE}\n\nAfter."),
        json!({"kind":"table","typeId":"table","id":"hours","caption":"Map.",
            "placement":{"columns":2,"position":"top"},
            "table":{"model":{"rows":[[{"content":"One"}]]}}}),
        json!({"layout":{"layoutType":"multiple","columnCount":4}}),
    )?;
    let frames = view.styles().page.frames(0, false);
    let f = view.fragment(ids(&view, LineRole::Cell(0, 0))[0].location).unwrap();
    assert_eq!(f.bounds.x, frames[0].x);
    assert!(frames[2].contains(center(&view, ids(&view, LineRole::Body)[0])));
    assert!(!view.diagnostics().iter().any(|d| d.code == "float-convergence"));
    Ok(())
}

#[test]
fn inline_span_ordinals_keep_the_unexpanded_source_address() -> Result<()> {
    for (placement, expected) in [
        (json!({"position":"here","span":"page"}), [0, 2, 4]),
        (json!({"position":"here","span":"column"}), [0, 1, 2]),
        (json!({"position":"top","columns":2}), [0, 1, 2]),
    ] {
        let v = resource_view(
            &format!("First.\n\n{SOURCE}\n\nLast."),
            json!({
                "kind":"table","typeId":"table","id":"hours","placement":placement,
                "table":{"model":{"rows":[[{"content":"One"}]]}}
            }),
            json!({"layout":{"layoutType":"double"}}),
        )?;
        let mut seen = [None; 3];
        for f in v.pages().flat_map(|p| p.fragments.iter()) {
            seen[f.block.index] = Some(v.interchange_index(f));
        }
        assert_eq!(seen, expected.map(Some));
    }
    Ok(())
}

#[test]
fn an_empty_opening_sheet_for_a_plate_is_not_a_parity_blank() -> Result<()> {
    let v = resource_view(
        SOURCE,
        json!({
            "kind":"table","typeId":"table","id":"hours","placement":{"rotate":"cw","position":"top"},
            "table":{"model":{"rows":[[{"content":"One"}]]}}
        }),
        json!({"layout":{"layoutType":"double"}}),
    )?;
    assert_eq!(v.page_count(), 2);
    let opening = v.page(0).unwrap();
    assert!(opening.fragments.is_empty());
    assert_eq!(opening.role, postext_engine::vdt::PageRole::Body);
    assert_eq!(v.page(1).unwrap().tables().count(), 1);
    Ok(())
}

#[test]
fn a_plate_takes_its_sheet_before_the_template_that_follows() -> Result<()> {
    let view = resource_view(
        &format!("First.\n\n{SOURCE}\n\n::::page{{template=p}}\nA reserved sheet.\n::::"),
        json!({"kind":"table","typeId":"table","id":"hours","caption":"Hours",
            "placement":{"rotate":"cw"},"table":{"model":{"rows":[[{"content":"One"}],[{"content":"Two"}]]}}}),
        json!({"layout":{"layoutType":"single"},"pageTemplates":[{"id":"p","frames":[{"name":"story","flow":true}]}]}),
    )?;
    assert_eq!(view.page_count(), 3);
    // The template closes the flow, and no object crosses that point.
    let reserved = view.page(2).unwrap();
    assert!(reserved.composed.is_some());
    assert_eq!(reserved.lines().count(), 1);
    let plate = ids(&view, LineRole::Cell(1, 0))[0];
    assert_eq!(plate.location.page, 1);
    assert!(view.fragment(plate.location).unwrap().floating);
    Ok(())
}

#[test]
fn a_table_crossing_the_fold_keeps_one_field_and_two_hit_regions() -> Result<()> {
    let source = format!("::::page{{template=p spread}}\n:::frame{{slot=grid}}\n{SOURCE}\n:::\n::::");
    let text = "Monday to Friday from nine to five";
    let px = |n: f64| json!({"unit":"px","value":n});
    let config = json!({
    "page":{"width":px(1000.),"height":px(1400.)},
    "layout":{"layoutType":"single"},
    "header":{"elements":[]},"footer":{"elements":[]},
    "pageTemplates":[{"id":"p","spread":true,"area":"trim","frames":[{
        "name":"grid","width":px(800.),"height":px(800.),"crossGutter":true,
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(830.),"y":px(100.)}}
    }]}]});
    let doc = book(&source, "Business hours", json!([[{"content":text}]]), config)?;
    let v = engine().compose(&doc)?;
    let occurrences = ids(&v, LineRole::Cell(0, 0));
    assert_eq!(occurrences.len(), 1);
    let id = occurrences[0];
    let target = v.resource_target(id).unwrap();
    let mut width = 0.;
    for page in [1, 2] {
        let selection = v.visible_resource_highlights(&target, 0..text.len(), page..page + 1)?;
        assert!(!selection.is_empty(), "page {page}");
        for region in &selection {
            assert_eq!(region.page, page);
            assert_eq!(region.line, id);
            assert!(region.bounds.x >= 0. && region.bounds.right() <= 1000.);
            width += region.bounds.width;
        }
        let point = selection[selection.len() / 2].bounds.center();
        let c = v.resource_caret_at(page, point).unwrap();
        assert_eq!((c.line, c.target), (id, target.clone()));
        assert_eq!(v.hit_test(page, point).unwrap().target, Target::Cell(0, 0));
    }
    let full = v.resource_highlights(id.location, target.field, 0..text.len())?;
    assert!((width - full.iter().map(|h| h.bounds.width).sum::<f64>()).abs() < 1e-6);
    Ok(())
}
