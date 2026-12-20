use postext_engine::{
    Color, Point, Rect, Styles, Transform, WritingMode,
    style::{PageBreak, pixels},
};
use serde_json::json;

#[test]
fn units_grid_and_facing_pages() {
    let config = json!({"page":{"margins":{"mirror":true,"left":{"unit":"cm","value":2}}},"layout":{"layoutType":"multiple","columnCount":3}});
    let styles = Styles::resolve(&config, "en").unwrap();
    let page = &styles.page;
    assert!((page.width - 2007.8740157480313).abs() < 1e-8);
    assert_eq!(page.frames(0, false).len(), 3);
    assert_eq!(page.frames(0, true)[0], page.frames(0, false)[2]);
    assert!(page.content_area(0).x > page.content_area(1).x);
    assert!((styles.body.text.leading - 50.0).abs() < 1e-9);
    assert_eq!(styles.headings[0].break_before, PageBreak::Odd);
    assert_eq!(styles.headings[1].text.size, 62.5);
    assert!(pixels(&json!({"unit":"em","value":1.5}), 300.0, 20.0).is_ok_and(|x| x == 30.0));
    assert!(pixels(&json!({"unit":"bad","value":2}), 300.0, 20.0).is_err());
    assert_eq!(Color::from_hex("#234"), Some(Color::rgb(34, 51, 68)));
    assert!(Color::from_hex("#üab").is_none());
}
#[test]
fn inherited_overrides_and_invalid_measure() {
    let style=Styles::resolve(&json!({"headings":{"fontFamily":"Book","levels":[{"level":2,"fontFamily":"Other"}]},"layout":{"writingMode":"vertical-rl"}}),"zh-Hant").unwrap();
    assert_eq!(&*style.headings[0].text.family, "Book");
    assert_eq!(&*style.headings[1].text.family, "Other");
    assert_eq!(style.page.writing, WritingMode::VerticalRl);
    let r = Rect::new(0.0, 0.0, 90.0, 200.0);
    assert_eq!(style.page.writing.physical(r, 1.0, 2.0, 100.0, 30.0), Rect::new(58.0, 1.0, 30.0, 100.0));
    for config in [
        json!({"page":{"width":{"value":0,"unit":"px"}}}),
        json!({"bodyText":{"fontSize":{"value":-1,"unit":"pt"}}}),
        json!({"layout":{"layoutType":"multiple","columnCount":999999,"gutterWidth":{"value":9000,"unit":"px"}}}),
    ] {
        assert!(Styles::resolve(&config, "en").is_err());
    }
}

#[test]
fn affine_composition_round_trips_points_and_contains_all_corners() {
    for i in -100..=100 {
        let s = i as f64 / 17.0;
        let t = Transform([s, s * 0.25, -0.5, s, 14.4, 11.0]).then(Transform::translation(Point::new(2.0, 3.0)));
        if s == 0.0 {
            assert!(t.inverse().is_none());
            continue;
        }
        let r = Rect::new(2.0, 3.0, 71.0, 9.0);
        let b = t.bounds(r).expand(1e-9);
        for p in [
            r.origin(),
            r.center(),
            Point::new(r.right(), r.bottom()),
            Point::new(r.right(), r.y),
            Point::new(r.x, r.bottom()),
        ] {
            let q = t.apply(p);
            assert!(b.contains(q));
            assert!(p.distance_squared(t.inverse().unwrap().apply(q)) < 1e-20);
        }
    }
}

#[test]
fn part_openers_inherit_edition_fields_until_explicitly_overridden() {
    let s = Styles::resolve(
        &json!({
            "page":{"margins":{"mirror":true,"left":{"unit":"pt","value":24}}},
            "bodyText":{"fontFamily":"Lora","textAlign":"end"},
            "parts":{"margins":{"bottom":{"value":15,"unit":"pt"}},"bodyStyle":{"fontSize":{"value":13,"unit":"pt"}}}
        }),
        "en",
    )
    .unwrap();
    let p = &s.settings["parts"];
    assert_eq!(p["margins"]["left"], json!({"unit":"pt","value":24}));
    assert_eq!(p["margins"]["mirror"], true);
    assert_eq!(p["margins"]["bottom"]["value"], 15);
    assert_eq!(p["bodyStyle"]["fontSize"]["value"], 13);
    assert_eq!(p["bodyStyle"]["fontFamily"], "Lora");
    assert_eq!(p["bodyStyle"]["textAlign"], "right");
}
