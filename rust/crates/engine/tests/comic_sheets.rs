use postext_engine::{
    Error, PathElement, Point, Rect, Transform,
    comics::{
        BorderStyle, Direction, FrameLayout, PanelBox, PanelSvg, Paper, Picture, Script, Side, Spread, SpreadLayout,
        SvgImage, SvgTarget,
    },
};
use serde_json::json;
use std::sync::Arc;

fn page() -> FrameLayout {
    FrameLayout::page(&json!({}), "en", 127., Paper::slot(Rect::new(0., 0., 100., 80.))).unwrap()
}
fn picture(id: &str) -> Option<Picture> {
    Picture::read(&json!({"id":id,"kind":"bitmap","file":"a.png","width":900,"height":120,
        "safeArea":{"x":0.1,"y":0.1,"width":0.8,"height":0.5}}))
}
fn script(text: &str) -> Script {
    Script::parse(text).unwrap().unwrap()
}
fn pair(text: &str) -> Spread {
    let source = script(text);
    let place = SpreadLayout::new(page(), &page(), 100.).unwrap();
    place.layout(&source, 4, picture).unwrap()
}
fn panel() -> PanelBox {
    page().layout(&script(":::page\n::panel{#main art=a pop=b}\n:::"), 0, picture).unwrap().panels.remove(0)
}

#[test]
fn one_fit_at_the_spine_and_one_warning_on_the_right() {
    for dir in ["ltr", "rtl"] {
        let p = pair(&format!(":::page{{spread dir={dir}}}\n::panel{{#rail art=wide pop=train}}\n:::"));
        assert_eq!(p.whole.panels.len(), 1);
        assert_eq!(p.spine, 100.);
        assert_eq!(p.avoid, Rect::new(80., -1., 40., 82.));
        assert_eq!(p.left.side, Some(Side::Left));
        assert_eq!(p.right.side, Some(Side::Right));
        assert!(p.left.is_partner(17, &p.right, 17));
        assert!(!p.left.is_partner(17, &p.right, 16));
        assert!(!p.right.is_partner(17, &p.right, 17));
        assert_eq!(p.whole.gutter(80.), None);
        assert_eq!(p.left.gutter(80.), Some(Rect::new(80., 0., 22., 80.)));
        assert_eq!(p.right.gutter(80.), Some(Rect::new(-2., 0., 22., 80.)));
        assert!(p.left.warnings.is_empty());
        assert_eq!(p.right.warnings.len(), 1);
        assert_eq!(p.right.warnings, p.whole.warnings);
        let a = &p.left.panels[0];
        let b = &p.right.panels[0];
        assert_eq!(a.bounds, Rect::new(0., 0., 101., 80.));
        assert_eq!(b.bounds, Rect::new(-1., 0., 101., 80.));
        assert_eq!(p.left.continues(a), dir == "rtl");
        assert_eq!(p.right.continues(b), dir == "ltr");
        assert_eq!(a.source, b.source);
        assert_eq!(a.frame_id, b.frame_id);
        for (u, v) in [(&a.art, &b.art), (&a.overlay, &b.overlay)] {
            let (l, r) = (u.as_ref().unwrap(), v.as_ref().unwrap());
            assert_eq!(l.placement.source, r.placement.source);
            assert_eq!(l.placement.bounds, r.placement.bounds.translate(Point::new(p.spine, 0.)));
            assert!(Arc::ptr_eq(&l.picture.id, &r.picture.id));
        }
        let joined = p.joined();
        assert_eq!(joined.panels[0].polygon.len(), 4);
        assert_eq!(joined.panels[0].bounds, p.whole.frame);
        assert!(!joined.continues(&joined.panels[0]));
        assert_eq!(p.whole.direction, if dir == "ltr" { Direction::Ltr } else { Direction::Rtl });
    }
}

#[test]
fn physical_frames_are_complete_even_when_the_legacy_join_omits_one() {
    let p = pair(":::page{split=\"* | *\" gutter=12px dir=rtl}\n::panel{#first}\n::panel{#second}\n:::");
    assert_eq!(p.legacy_frames().len(), 1);
    assert_eq!(p.legacy_frames()[0].index, 1);
    assert_eq!(p.right.panels[0].index, 0);
    let join = p.joined();
    assert_eq!(join.panels.len(), 2);
    assert_eq!(join.hit(Point::new(50., 4.)).unwrap().name.as_ref(), "second");
    assert_eq!(join.hit(Point::new(150., 4.)).unwrap().name.as_ref(), "first");
    assert!(join.hit(Point::new(100., 4.)).is_none());
    assert_eq!(join.frame_by_id("cm4:first").unwrap().index, 0);
}

#[test]
fn diagonal_handles_meet_at_trim_and_the_grid_is_never_recut() {
    let p = pair(":::page{split=\"42~58 / 58~42\" gutter=3px}\n::panel{#one}\n::panel{#two}\n:::");
    assert_eq!(p.whole.dividers.len(), 1);
    assert_eq!(p.joined().dividers.len(), 2);
    let l = &p.left.dividers[0];
    let r = &p.right.dividers[0];
    assert_eq!(l.segment[1].x, p.spine);
    assert_eq!(r.segment[0].x, 0.);
    assert_eq!(r.segment[0].y, l.segment[1].y);
    assert_eq!(l.percentages, r.percentages);
    assert_eq!(p.whole.dividers[0].segment[0], l.segment[0]);
    assert!(SpreadLayout::new(page(), &page(), f64::NAN).is_err());
}

#[test]
fn a_flow_slot_moves_art_and_handles_without_rotating_the_pictures() {
    let s = script(":::strip{split=\"* | *\"}\n::panel{#one art=a pop=b}\n::panel{#two}\n:::");
    let local = page().layout(&s, 2, picture).unwrap();
    let turn = Transform([0., 1., -1., 0., 200., 5.]);
    let mut placed = local.clone().placed(Rect::new(11., 13., 80., 100.), turn);
    assert_eq!(placed.frame, Rect::new(87., 16., 100., 80.));
    assert_eq!(placed.panels[0].source, local.panels[0].source);
    assert_eq!(placed.dividers[0].parent, local.dividers[0].parent.translate(Point::new(87., 16.)));
    assert_eq!(
        placed.panels[0].overlay.as_ref().unwrap().placement.source,
        local.panels[0].overlay.as_ref().unwrap().placement.source
    );
    placed.translate(Point::new(-87., -16.));
    assert_eq!(placed.panels[0].bounds, local.panels[0].bounds);
    assert_eq!(placed.dividers[0].segment, local.dividers[0].segment);
}

#[test]
fn the_rough_border_is_seeded_by_the_original_utf16_position() {
    let mut p = panel();
    p.id = Some("桟橋🌘".into());
    p.border_width = 0.35;
    p.border_style = BorderStyle::Rough;
    let a = p.rough_border(37).unwrap();
    let b = p.rough_border(38).unwrap();
    assert_eq!(a, p.rough_border(37).unwrap());
    assert_ne!(a, b);
    assert_eq!(a.len(), 90);
    for corner in &p.polygon {
        assert!(a.contains(corner) && b.contains(corner));
    }
    let paths = p.paths(37).unwrap();
    assert!(matches!(paths.clip.last(), Some(PathElement::Close)));
    assert_eq!(paths.border.unwrap().len(), a.len() + 1);
    p.border_style = BorderStyle::Solid;
    let paths = p.paths(37).unwrap();
    assert!(Arc::ptr_eq(&paths.clip, paths.border.as_ref().unwrap()));
    p.border_style = BorderStyle::None;
    assert!(p.paths(37).unwrap().border.is_none());
    assert_eq!(p.border_data(37).unwrap(), "");
    p.polygon[1].x = 1e40;
    assert!(matches!(p.rough_border(37), Err(Error::Limit(_))));
    assert!(matches!(p.rough_border(usize::MAX), Err(Error::Limit(_))));
}

#[test]
fn standalone_svg_keeps_accessible_names_order_and_links() {
    let mut p = panel();
    p.radius = 6.;
    p.art.as_mut().unwrap().placement.mirrored = true;
    let label = "C'est <l'été> & \"l'hiver\"";
    let view =
        PanelSvg { label: Some(label), target: SvgTarget::Standalone { width: Some(350.) }, ..PanelSvg::new("clip:1") };
    let svg = p
        .svg(8, view, |art| {
            Some(SvgImage { href: format!("{}.png?x=3&y=4", art.picture.id).into(), opacity: Some(0.75) })
        })
        .unwrap();
    let tree = roxmltree::Document::parse(&svg).unwrap();
    let root = tree.root_element();
    assert_eq!(root.attribute("role"), Some("img"));
    assert_eq!(root.attribute("aria-label"), Some(label));
    assert_eq!(root.attribute("height"), Some("280"));
    let images: Vec<_> = root.descendants().filter(|n| n.tag_name().name() == "image").collect();
    assert_eq!(images.len(), 2);
    assert_eq!(images[0].attribute(("http://www.w3.org/1999/xlink", "href")), Some("a.png?x=3&y=4"));
    assert_eq!(images[0].attribute("style"), Some("opacity:0.75"));
    assert!(images[0].attribute("transform").unwrap().contains("scale(-1 1)"));
    assert_eq!(images[0].parent_element().unwrap().attribute("clip-path"), Some("url(#clip:1)"));
    assert_eq!(images[1].parent_element().unwrap(), root);
    assert!(p.path_data().contains("A6 6 0 0 1"));
    assert_eq!(p.outline().iter().filter(|e| matches!(e, PathElement::Cubic(..))).count(), 4);
}

#[test]
fn no_link_draws_one_placeholder_and_no_foreground() {
    let p = panel();
    let mut visits = 0;
    let svg = p
        .svg(0, PanelSvg { overlay: false, border: false, ..PanelSvg::new("frame") }, |_| {
            visits += 1;
            None
        })
        .unwrap();
    assert_eq!(visits, 1);
    assert!(svg.contains("fill-opacity=\"0.15\""));
    assert!(svg.contains("aria-hidden=\"true\""));
    assert!(!svg.contains("<image") && !svg.contains("stroke-width"));
    let links = [" https://example.com", "java\tscript:bad", "JAVASCRIPT:bad", "data:text/html,hi", "file:///tmp/test"];
    for url in links {
        assert!(p.svg(0, PanelSvg::new("frame"), |_| Some(SvgImage::new(url))).is_err(), "{url}");
    }
    assert!(p.svg(0, PanelSvg::new("bad) url(x"), |_| None).is_err());
    let mut invalid = p;
    invalid.background = Some("url(x)".into());
    assert!(invalid.svg(0, PanelSvg::new("clip"), |_| None).is_err());
}

#[test]
fn negative_half_thousandths_round_towards_positive_x() {
    let mut p = panel();
    p.radius = 0.;
    p.polygon = vec![Point::new(-1.0625, -0.0004), Point::new(1.0625, -0.0005), Point::new(0., 2.)];
    assert_eq!(p.path_data(), "M-1.062 0L1.063 0L0 2Z");
}

#[cfg(feature = "raster")]
#[test]
fn real_pixels_follow_the_rounded_clip() {
    let mut p = panel();
    p.radius = 20.;
    p.art = None;
    p.background = Some("#bf0a30".into());
    let options =
        PanelSvg { target: SvgTarget::Standalone { width: None }, overlay: false, border: false, ..PanelSvg::new("r") };
    let svg = p.svg(0, options, |_| None).unwrap();
    let tree = resvg::usvg::Tree::from_data(svg.as_bytes(), &resvg::usvg::Options::default()).unwrap();
    let mut image = resvg::tiny_skia::Pixmap::new(100, 80).unwrap();
    resvg::render(&tree, resvg::tiny_skia::Transform::identity(), &mut image.as_mut());
    let pixel = |x: usize, y: usize| &image.data()[(y * 100 + x) * 4..(y * 100 + x + 1) * 4];
    for (x, y) in [(0, 0), (99, 79), (99, 0), (0, 79)] {
        assert_eq!(pixel(x, y), [0, 0, 0, 0]);
    }
    assert_eq!(pixel(50, 40), [191, 10, 48, 255]);
    assert_eq!(pixel(1, 40), pixel(50, 40));
}
