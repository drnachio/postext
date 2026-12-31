use postext_engine::{
    Error, Point, Rect, Styles,
    comics::{
        Artwork, BorderStyle, Dimension, Direction, Fit, FrameLayout, Paper, Picture, PictureKind, Script,
        StripPosition, StripWidth, panel_padding, parse_aspect,
    },
};
use serde_json::json;

fn script(s: &str) -> Script {
    Script::parse(s).unwrap().unwrap()
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} differs from {b}");
}
fn near(a: Rect, b: Rect) {
    close(a.x, b.x);
    close(a.y, b.y);
    close(a.width, b.width);
    close(a.height, b.height);
}

#[test]
fn clipping_through_an_authored_crop_preserves_source_fractions() {
    let target = Rect::new(10., 15., 200., 200.);
    let crop = Rect::new(0.25, 0., 0.5, 1.);
    let mut art = Artwork { width: 800., height: 400., crop: Some(crop), ..Default::default() };
    let placed = art.place(target).unwrap();
    assert_eq!(placed.bounds, Rect::new(-90., 15., 400., 200.));
    assert_eq!(placed.source, crop);
    assert_eq!(placed.rect(crop), target);
    assert_eq!(placed.point(Point::new(0.25, 0.5)), Point::new(10., 115.));
    art.mirrored = true;
    let reflected = art.place(target).unwrap();
    assert_eq!(reflected.source, crop);
    assert_eq!(reflected.point(Point::new(0.25, 0.5)), Point::new(210., 115.));
    assert_eq!(reflected.rect(crop), target);
    art.crop = Some(Rect::new(0., 0., 0.5, 1.));
    art.focus = Some(Point::new(0.75, 0.5));
    let outside = art.place(target).unwrap();
    assert_eq!(outside.bounds, Rect::new(-190., 15., 400., 200.));
    assert_eq!(outside.source, art.crop.unwrap());
}

#[test]
fn safe_areas_keep_the_image_when_covering_would_hide_a_face() {
    let safe = Rect::new(0.1, 0.3, 0.8, 0.4);
    let art = Artwork { width: 1000., height: 500., safe_area: Some(safe), ..Default::default() };
    close(*art.feasible_aspects().start(), 1.6);
    close(*art.feasible_aspects().end(), 5.);
    assert!(!art.anchor_outside(Point::new(0.9 + 1e-10, 0.3)));
    assert!(art.anchor_outside(Point::new(0.9 + 1e-8, 0.3)));
    let target = Rect::new(4., 6., 120., 300.);
    let result = art.place(target).unwrap();
    assert!(result.letterbox && result.fallback);
    close(result.rect(safe).x, target.x);
    close(result.rect(safe).right(), target.right());
    let contain = Artwork { fit: Fit::Contain, ..art }.place(target).unwrap();
    assert!(contain.letterbox && !contain.fallback);
    assert_eq!(contain.source, Rect::new(0., 0., 1., 1.));
}

#[test]
fn generated_transforms_recover_the_visible_area_for_both_directions() {
    for width in [4., 37., 133., 420.] {
        for height in [17., 98., 480.] {
            for crop in [None, Some(Rect::new(0.23, 0.11, 0.64, 0.75))] {
                for focus in [None, Some(Point::new(0.41, 0.42)), Some(Point::new(-0.4, 1.3))] {
                    for fit in [Fit::Cover, Fit::Contain] {
                        let target = Rect::new(-2., 8., width, height);
                        let art = Artwork {
                            width: 760.,
                            height: 430.,
                            crop,
                            fit,
                            focus,
                            safe_area: Some(Rect::new(0.25, 0.13, 0.5, 0.3)),
                            mirrored: false,
                        };
                        let plain = art.place(target).unwrap();
                        let mirror = Artwork { mirrored: true, ..art }.place(target).unwrap();
                        near(plain.source, mirror.source);
                        for v in [plain, mirror] {
                            let restricted = v.rect(crop.unwrap_or(Rect::new(0., 0., 1., 1.)));
                            near(v.rect(v.source), target.intersection(restricted).unwrap());
                            let p = v.rect(art.safe_area.unwrap());
                            near(p, p.intersection(target).unwrap());
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn unsafe_geometry_never_reaches_a_drawing_backend() {
    let cell = Rect::new(0., 0., 30., 70.);
    let base = Artwork::default();
    for invalid in [
        Artwork { width: f64::NAN, ..base },
        Artwork { width: f64::MAX, height: f64::MIN_POSITIVE, ..base },
        Artwork { focus: Some(Point::new(f64::INFINITY, 0.)), ..base },
    ] {
        assert!(invalid.place(cell).is_err());
    }
    assert!(matches!(base.place(Rect::new(0., 0., -50., 2.)), Err(Error::Layout(_))));
    assert!(base.place(Rect::default()).unwrap().bounds.is_valid());
    let tiny = Artwork { crop: Some(Rect::new(0.15, 0.1, 0.015, 0.3)), ..base };
    assert_eq!(tiny.place(cell).unwrap(), base.place(cell).unwrap());
}

#[test]
fn logical_padding_physical_measures_and_aspects() {
    let cell = Rect::new(0., 0., 300., 140.);
    let m = panel_padding("10%, 3pt, -5%, 10", cell, Direction::Rtl, 72.).unwrap();
    assert_eq!(m.top, 14.);
    assert_eq!(m.bottom, 0.);
    assert_eq!(m.left, 3.);
    close(m.right, 10. / 25.4 * 72.);
    for invalid in ["", "12% 1 1 1 1", "1pt 2pt -3pt", "4em", "12px X"] {
        assert!(panel_padding(invalid, cell, Direction::Ltr, 96.).is_none());
    }
    assert_eq!(Dimension::parse(" 0.5 in ").unwrap().pixels(150.).unwrap(), 75.);
    assert_eq!(parse_aspect("3 : .5"), Some(6.));
    assert!(parse_aspect("4/0").is_none());
    assert_eq!(StripWidth::parse("250%"), Some(StripWidth::Fraction(1.)));
    assert!(StripWidth::parse("3e3").is_none());
    let c =
        script(":::strip{split=\"* | * [* / * / *]\" placement=bottom align=end width=70% span=page}\n::panel\n:::");
    let strip = c.strip().unwrap();
    assert!(strip.page && !c.is_spread());
    assert_eq!(strip.position, StripPosition::Bottom);
    let tree = &c.split.tree;
    close(strip.ratio(tree), 2. / 3.);
    let w = strip.width(300., 72.).unwrap();
    close(w, 210.);
    close(strip.offset(300., w), 90.);
    close(strip.extent(tree, w, 72., false, 260.).unwrap(), 260.);
    close(strip.extent(tree, w, 72., true, 260.).unwrap(), 140.);
}

#[test]
fn overlay_reuses_visible_source_and_missing_files_are_never_opened() {
    let s = script(
        ":::page{split=\"* | *\" gutter=0}\n::panel{#anchor art=photo pop=sun alt=\"A crossing\"}\n::panel{art=missing alt=\"At the station\"}\n:::",
    );
    let inputs = [
        json!({"id":"photo","kind":"bitmap","file":"photo.png","width":900,"height":120,
            "safeArea":{"x":0.1,"y":0.1,"width":0.8,"height":0.2},"altText":"Original"}),
        json!({"id":"sun","kind":"svg","svg":{"width":550,"height":800,"fileId":"sun.svg","pdfFileId":"sun.pdf"}}),
    ];
    let area = Paper::slot(Rect::new(0., 0., 200., 200.));
    let l = FrameLayout::fixed(&json!({}), "en", 96., area).unwrap();
    let mut keys = vec![];
    let result = l
        .layout(&s, 7, |id| {
            keys.push(id.to_owned());
            inputs.iter().find(|r| r["id"] == id).and_then(Picture::read)
        })
        .unwrap();
    assert_eq!(keys, ["photo", "sun", "missing"]);
    assert_eq!(result.id(), "cm7");
    let a = result.frame_by_id("cm7:anchor").unwrap();
    assert_eq!(a.balloon_id(4), "cm7:anchor:b4");
    assert_eq!(a.alt.as_deref(), Some("A crossing"));
    let fg = a.overlay.as_ref().unwrap();
    assert_eq!(fg.picture.kind, PictureKind::Svg);
    assert_eq!(fg.picture.pdf.as_deref(), Some("sun.pdf"));
    assert_eq!(fg.placement, a.art.as_ref().unwrap().placement);
    assert_eq!(result.warnings.len(), 1);
    assert_eq!(result.warnings[0].source, s.panels[0].header);
    let b = &result.panels[1];
    assert!(b.art.is_none());
    assert_eq!(b.alt.as_deref(), Some("At the station"));
}

#[test]
fn topmost_padded_inset_wins_without_consuming_a_grid_cell() {
    let s = script(
        ":::page{split=\"* | *\" gutter=4px}\n::panel{inset=\".2 .2 .3 .3\"}\n::panel{#a pad=5px}\n::panel{#a inset=\".25 .25 .5 .5\" pad=2px}\n::panel{inset=\"0 0 .4 .4\"}\n::panel{id=\"bad id\"}\n:::",
    );
    let area = Paper::slot(Rect::new(0., 0., 204., 100.));
    let view = FrameLayout::fixed(&json!({}), "en", 96., area).unwrap().layout(&s, 0, |_| None).unwrap();
    assert_eq!(view.panels.len(), 4);
    assert_eq!(view.panels.iter().map(|p| p.panel).collect::<Vec<_>>(), [Some(1), Some(2), Some(3), Some(4)]);
    assert_eq!(view.panels[0].bounds, Rect::new(5., 5., 90., 90.));
    assert_eq!(view.panels[1].bounds, Rect::new(29.5, 29.5, 41., 41.));
    let hit = |x, y| view.hit(Point::new(x, y)).map(|p| p.name.as_ref());
    assert_eq!(hit(2., 2.), None);
    assert_eq!(hit(20., 40.), Some("a"));
    assert_eq!(hit(60., 60.), Some("p2"));
    assert_eq!(hit(32., 32.), Some("p3"));
    assert_eq!(hit(102., 32.), None);
    assert_eq!(hit(137., 32.), Some("p4"));
}

#[test]
fn page_styles_inherit_and_respect_locale_overrides_and_verso_margins() {
    let config = json!({"comics":{
        "panel":{"borderColor":{"hex":"#aa9955"},"borderStyle":"rough"},
        "panelStyles":[{"id":"rounded","borderRadius":{"unit":"px","value":70}}],
        "frame":{"margins":{"mirror":true,"left":{"unit":"px","value":10},"right":{"unit":"px","value":21}}}},
        "colorPalette":[{"id":"spot","value":{"hex":"#fff7dd"}}]});
    let s = script(
        ":::page{direction=LTR split=\"* | *\" style=rounded gutter=0}\n::panel{bg=spot}\n::panel{style=unknown border=none bg=transparent}\n:::",
    );
    let mut area = Paper::slot(Rect::new(10., 0., 231., 80.));
    area.mirror = true;
    let layout = FrameLayout::page(&config, "zh-TW", 144., area).unwrap();
    assert_eq!(layout.direction, Direction::Rtl);
    let result = layout.layout(&s, 3, |_| None).unwrap();
    assert_eq!(result.direction, Direction::Ltr);
    assert_eq!(result.frame, Rect::new(31., 0., 200., 80.));
    let a = &result.panels[0];
    assert_eq!(a.background.as_deref(), Some("#fff7dd"));
    assert_eq!(a.radius, 40.);
    assert_eq!(a.border_width, 2.);
    assert_eq!(a.border_color.as_ref(), "#aa9955");
    assert_eq!(a.border_style, BorderStyle::Rough);
    let b = &result.panels[1];
    assert_eq!(b.radius, 0.);
    assert_eq!(b.border_style, BorderStyle::None);
    assert_eq!(b.background, None);
    let style = Styles::resolve(&json!({"page":{"dpi":144},"direction":"rtl"}), "ar").unwrap();
    let layout = FrameLayout::from_page(&style, 1).unwrap();
    assert_eq!(layout.direction, Direction::Rtl);
    assert_eq!(layout.frame, style.page.content_area(1));
}

#[test]
fn viewer_leaf_scales_real_units_and_leaves_pixels_unchanged() {
    let config = json!({"comics":{"viewerLeaf":{"fitWidth":420,"fitHeight":450,
        "width":{"unit":"in","value":4},"height":{"unit":"in","value":6},
        "margins":{"left":{"unit":"in","value":0.5},"top":{"unit":"px","value":12}}}}});
    let paper = Paper::slot(Rect::new(10., 14., 500., 760.));
    let layout = FrameLayout::page(&config, "ja", 100., paper).unwrap();
    let leaf = layout.leaf.unwrap();
    assert_eq!(leaf.bounds, Rect::new(110., 14., 300., 450.));
    assert_eq!(leaf.dpi, 75.);
    assert_eq!(layout.frame, Rect::new(147.5, 26., 262.5, 438.));
    assert_eq!(layout.bleed, leaf.bounds);
    assert_eq!(layout.direction, Direction::Rtl);
    let fixed = FrameLayout::fixed(&config, "ja", 100., paper).unwrap();
    assert_eq!(fixed.dpi, 100.);
    assert_eq!(fixed.frame, paper.content);
    assert!(fixed.leaf.is_none());
}

#[test]
fn text_panel_uses_its_callout_instead_of_a_second_border() {
    let config = json!({"calloutStyles":[{"id":"quote","backgroundEnabled":true,"background":{"hex":"#fefedd"},
        "borderRadius":{"topLeft":{"unit":"px","value":10}},"border":{"enabled":true,
        "width":{"unit":"px","value":2},"color":{"hex":"#881155"}}}]});
    let s = script(":::page{split=\"* / *\"}\n::panel{text box=quote}\nA quote.\n::panel{box=quote}\n:::");
    let p = Paper::slot(Rect::new(0., 0., 250., 300.));
    let view = FrameLayout::fixed(&config, "en", 72., p).unwrap().layout(&s, 1, |_| None).unwrap();
    let a = &view.panels[0];
    let b = &view.panels[1];
    assert_eq!(a.box_style.as_deref(), Some("quote"));
    assert!(a.background.is_none());
    assert_eq!(a.border_width, 0.);
    assert_eq!(b.background.as_deref(), Some("#fefedd"));
    assert_eq!(b.border_color.as_ref(), "#881155");
    assert_eq!(b.border_width, 2.);
    assert_eq!(b.radius, 10.);
}

#[test]
fn a_box_in_a_panel_measures_relative_radii_and_borders_in_body_ems() {
    let source = script(":::page{split=\"* / *\"}\n::panel{text box=card}\nSome text.\n::panel{box=card}\n:::");
    let paper = Paper::slot(Rect::new(0., 0., 500., 600.));
    for (dpi, em) in [(72., 12.), (144., 24.)] {
        let radius = json!({"value":1,"unit":"em"});
        for extent in [radius.clone(), json!({"topRight":radius,"bottomLeft":{"value":1,"unit":"pt"}})] {
            let config = json!({"bodyText":{"fontSize":{"value":12,"unit":"pt"}},
                "calloutStyles":[{"id":"card","backgroundEnabled":true, "borderRadius":extent,
                "border":{"enabled":true,"width":{"value":0.25,"unit":"em"}}}]});
            let sheet = FrameLayout::fixed(&config, "en", dpi, paper).unwrap().layout(&source, 1, |_| None).unwrap();
            assert_eq!(sheet.panels[0].radius, em);
            assert_eq!(sheet.panels[1].radius, em);
            assert_eq!(sheet.panels[0].border_width, 0.);
            assert_eq!(sheet.panels[1].border_width, em / 4.);
        }
    }
}
