//! Facing content has two views, one source range and one logical owner.
use postext_engine::{
    Chapter, Command, Document, Edit, Engine, Motion, Owner, Point, Rect, Selection, Session, Snapshot, Target,
};
use serde_json::{Value, json};

const TEXT: &str = "A line on both pages.";
const FACE: &[u8] = include_bytes!("../../../../packages/postext-cli/fonts/EBGaramond-400.ttf");
fn spread(x: f64, options: Value) -> Snapshot {
    session(x, options).compose().unwrap()
}

fn session(x: f64, options: Value) -> Session {
    let mut engine = Engine::new();
    engine.register_font("EB Garamond", FACE).unwrap();
    let px = |n: f64| json!({"unit":"px","value":n});
    let source = format!("::::page{{template=p spread}}\n:::frame{{slot=band}}\n{TEXT}\n:::\n::::");
    let base = json!({
    "page":{"width":px(1000.),"height":px(1400.)},
    "layout":{"layoutType":"single"},
    "header":{"elements":[]},"footer":{"elements":[]},
    "bodyText":{"textAlign":"center","fontFamily":"EB Garamond","fontSize":px(32.),"lineHeight":px(42.),
        "firstLineIndent":px(0.),"hyphenation":{"enabled":false}},
    "pageTemplates":[{"id":"p","spread":true,"area":"trim","frames":[{
        "name":"band","width":px(600.),"height":px(189.),"crossGutter":true,
        "placement":{"anchor":{"to":"container","edge":"top-left"},"offset":{"x":px(x),"y":px(113.)}}
    }]}]});
    let doc = Document::book(
        "Atlas",
        "en",
        vec![Chapter::new("x.md", "", source)],
        postext_engine::merge_config(&base, &options),
    )
    .unwrap();
    engine.session(doc).unwrap()
}

fn visible(v: &Snapshot, page: usize, clip: Option<Rect>) -> (String, usize, usize) {
    let mut text = String::new();
    let mut fragments = 0;
    let mut lines = 0;
    v.paint(page, clip, |cmd| {
        match cmd {
            Command::Push(g) if matches!(g.owner, Owner::Fragment(..)) => fragments += 1,
            Command::Push(g) if matches!(g.owner, Owner::Line(Some(_), _)) => lines += 1,
            Command::Glyphs(g) => text.push_str(g.text),
            _ => (),
        }
        Ok(())
    })
    .unwrap();
    (text, fragments, lines)
}
#[test]
fn the_two_clipped_views_reference_the_same_positioned_glyphs() {
    for (x, expected) in [(650., 1), (700., 1), (700.49, 1), (700.51, 2), (750., 2)] {
        let v = spread(x, json!({}));
        assert_eq!(v.page_count(), 3);
        assert!(v.page(0).unwrap().facing_page().is_none());
        let (owner, original, _) = v.frame_owner(1, "band").unwrap();
        assert_eq!(owner.index, expected);
        let side = 3 - expected;
        let copy = v.page(side).unwrap();
        assert_eq!(copy.facing_page(), Some(expected));
        assert_eq!(owner.facing_page(), Some(side));
        let facing = copy.composed.as_ref().unwrap().frame("band").unwrap();
        assert_eq!(facing.id, original.id);
        assert!(facing.facing.is_some() && original.facing.is_none());
        assert_eq!(original.fragments.len(), 1);
        assert!(facing.columns.is_empty() && facing.fragments.is_empty());
        assert_eq!(copy.composed.as_ref().unwrap().reading().count(), 0);
        assert_eq!(copy.reading_fragments().count(), 0);
        let a = v.projected_fragments(side).unwrap().next().unwrap();
        assert!(std::ptr::eq(a.fragment, &owner.fragments[original.fragments.start]));
        assert_eq!(v.locations(a.fragment.block).len(), 1);
        assert_eq!(v.frame_source(side, "band"), v.frame_source(expected, "band"));
        assert_eq!(v.reading_order().filter(|item| item.text.is_some_and(|t| t.value.as_ref() == TEXT)).count(), 1);
        assert_eq!(visible(&v, expected, None), (TEXT.into(), 1, 1));
        assert_eq!(visible(&v, side, None), (TEXT.into(), 0, 0));
        assert!(visible(&v, side, Some(Rect::new(1., 500., 920., 200.))).0.is_empty());
    }
}

#[test]
fn hit_testing_and_windowed_selection_cross_the_spine_in_either_direction() {
    for x in [650., 750.] {
        let v = spread(x, json!({}));
        let source = v.frame_source(1, "band").unwrap();
        let selection = Selection::from(source);
        let full = v.highlights(&[selection]).unwrap();
        let origin = full[0].location;
        let owner = origin.page;
        let mut width = 0.;
        let mut positions = vec![];
        for i in [1, 2] {
            let parts = v.visible_highlights(&[selection], i..i + 1).unwrap();
            assert!(!parts.is_empty());
            for h in &parts {
                assert_eq!((h.page, h.location), (i, origin));
                assert!(h.bounds.x >= 0. && h.bounds.right() <= 1000.);
                width += h.bounds.width;
            }
            let point = parts[parts.len() / 2].bounds.center();
            let hit = v.hit_test(i, point).unwrap();
            assert!(hit.bounds.contains(point));
            let Target::Text(at) = hit.target else { panic!("expected a text hit") };
            assert_eq!(at.line.location, origin);
            assert_eq!(v.chapter_position_at(i, point), Some(at.position()));
            assert_eq!(v.caret_at(i, point), Some(at));
            let stroke = v.projected_bounds(origin, i, at.bounds(1.)).unwrap();
            assert!(stroke.center().distance_squared(point) < 24. * 24.);
            let next = v.move_caret(at, Motion::Next).unwrap().caret;
            assert_eq!(next.line.location.page, owner);
            positions.push(at.position());
        }
        assert!(positions[0] < positions[1]);
        assert!((width - full.iter().map(|h| h.bounds.width).sum::<f64>()).abs() < 1e-6);
        assert!(v.fragment_projection(origin, 0).is_none());
    }
}
#[test]
fn a_binding_opposite_to_the_writing_order_swaps_the_physical_roles() {
    let v = spread(650., json!({"page":{"binding":"right"}}));
    assert_eq!(v.frame_owner(1, "band").unwrap().0.index, 2);
    let p = v.page(1).unwrap();
    let f = p.frame_at(Point::new(42., 130.)).unwrap();
    assert_eq!(f.facing, Some(Point::new(-1000., 0.)));
    assert_eq!(visible(&v, 1, None), (TEXT.into(), 0, 0));
}

#[test]
fn the_native_vertical_left_axis_uses_the_y_coordinate_of_the_fold() {
    let tpl = json!({"id":"p","spread":true,"area":"trim","frames":[{
        "name":"band","width":{"unit":"px","value":189},"height":{"unit":"px","value":600},
        "crossGutter":true,"placement":{"anchor":{"to":"container","edge":"top-left"},
        "offset":{"x":{"unit":"px","value":113},"y":{"unit":"px","value":800}}}
    }]});
    let v = spread(0., json!({"layout":{"writingMode":"vertical-lr"},"pageTemplates":[tpl]}));
    let (page, original, mapping) = v.frame_owner(1, "band").unwrap();
    assert_eq!(page.index, 2);
    assert_eq!(mapping.bounds(original.rect), Rect::new(800., 113., 600., 189.));
    assert_eq!(
        v.page(1).unwrap().composed.as_ref().unwrap().frame("band").unwrap().facing,
        Some(Point::new(1000., 0.))
    );
}

#[cfg(feature = "publication")]
#[test]
fn svg_replays_the_two_sides_but_exposes_the_line_to_assistive_technology_once() {
    use postext_engine::{CancellationToken, ExportOptions, Format};
    let v = spread(700., json!({}));
    for page in [1, 2] {
        let options = ExportOptions { page, ..Default::default() };
        let result = v.export_with(Format::Svg, &options, &CancellationToken::new(), |_| {}).unwrap();
        let svg = String::from_utf8(result.bytes).unwrap();
        assert!(svg.contains("<use xlink:href="));
        assert!(svg.contains("clip-path="));
        assert_eq!(svg.contains("aria-label=\"A line on both pages.\""), page == 1);
        if page == 2 {
            assert!(svg.contains("aria-hidden=\"true\""));
        }
    }
}

#[cfg(feature = "pdf")]
#[test]
fn publication_streams_crossing_text_once_as_logical_content() {
    use postext_engine::Format;
    let v = spread(700., json!({}));
    let pdf = v.export(Format::Pdf).unwrap();
    let data = String::from_utf8_lossy(&pdf.bytes);
    assert_eq!(data.matches("/Type /Page ").count(), 3);
    assert!(data.contains("/StructTreeRoot"));
    assert_eq!(data.matches("/S /P ").count(), 1);
    assert_eq!(v.export(Format::Pdf).unwrap().bytes, pdf.bytes);
}

#[test]
fn edits_invalidate_every_painted_view_while_keeping_old_snapshots_readable() {
    for x in [650., 750.] {
        let mut session = session(x, json!({}));
        let v = session.compose().unwrap();
        let source = v.frame_source(1, "band").unwrap();
        let start = source.start.utf8 + TEXT.find("line").unwrap();
        let update = session.edit(Edit::new(&v, 0, start..start + 4, "word")).unwrap();
        assert_eq!(update.damage.iter().map(|d| d.page).collect::<Vec<_>>(), [1, 2]);
        for page in [1, 2] {
            assert_eq!(visible(&v, page, None).0, TEXT);
            assert_eq!(visible(&update.snapshot, page, None).0, "A word on both pages.");
        }
    }
}

#[test]
fn a_clip_with_no_editable_ink_never_steals_a_caret_from_another_page() {
    let v = spread(650., json!({"bodyText":{"textAlign":"left","fontSize":{"unit":"px","value":12}}}));
    let margin = Point::new(4., 120.);
    assert!(v.nearest_caret(1, margin).is_some());
    assert_eq!(v.caret_at(2, margin), None);
    assert_eq!(v.nearest_caret(2, margin), None);
    assert_eq!(v.hit_test(2, Point::new(-349., 120.)), None);
}
