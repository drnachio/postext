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

#[test]
fn language_direction_spine_and_reading_order_are_distinct() {
    for locale in ["az-IR", "pa_PK", "he", "und-Syrc", "ff-Adlm", "en-Khar", "nqo"] {
        let s = Styles::resolve(&json!({}), locale).unwrap();
        assert!(s.body.rtl && s.page.right_binding, "{locale}");
        assert_eq!(s.settings["direction"], "rtl");
    }
    for locale in ["az-Latn-IR", "ar-Latn", "sd-IN", "ar-Latn-x-arab", "my", "en"] {
        let s = Styles::resolve(&json!({}), locale).unwrap();
        assert!(!s.body.rtl && !s.page.right_binding, "{locale}");
    }
    for (locale, config, body, spine) in [
        ("en", json!({"direction":"rtl","page":{"binding":"left"}}), true, false),
        ("ar", json!({"direction":"ltr"}), false, false),
        ("ja", json!({"comics":{}}), false, true),
        ("zh-TW", json!({"comics":{"readingDirection":"ltr","artDirection":"rtl"}}), false, false),
        ("zh-Hans-TW", json!({"comics":{}}), false, false),
        ("zh-GB", json!({"comics":{}}), false, true),
        ("ja", json!({"layout":{"writingMode":"vertical-rl"}}), false, true),
    ] {
        let s = Styles::resolve(&config, locale).unwrap();
        assert_eq!((s.body.rtl, s.page.right_binding), (body, spine), "{locale} {config}");
        assert_eq!(s.settings["page"]["binding"], if spine { "right" } else { "left" });
    }
}

#[test]
fn cjk_grid_break_rules_preserve_deliberate_overrides() {
    let grid = json!({"cjk":{"grid":{"enabled":true}}});
    for (locale, region, orphans) in
        [("ja", "japan", 1), ("zh-Hans-TW", "taiwan", 2), ("zh-MO", "hongkong", 2), ("zh-Hant-CN", "mainland", 2)]
    {
        let s = Styles::resolve(&grid, locale).unwrap();
        assert!(!s.page.balance);
        assert_eq!((s.body.widows, s.body.orphans), (1, orphans));
        assert_eq!(s.body.cjk["region"], region);
        assert_eq!(&*s.body.cjk, &s.settings["cjk"]);
    }
    let s = Styles::resolve(
        &json!({"cjk":{"region":"japan","grid":{"enabled":true},"ruby":{"align":"start"}},
        "layout":{"writingMode":"vertical-rl"},"headings":{"balancing":{"enabled":true}},
        "bodyText":{"avoidWidows":true,"avoidOrphans":true}}),
        "en",
    )
    .unwrap();
    assert!(s.page.balance);
    assert_eq!((s.body.widows, s.body.orphans), (2, 2));
    assert_eq!(s.body.cjk["lineBreak"], "ja-very-strict");
    assert_eq!(s.body.cjk["ruby"]["overhang"], "kana");
    assert_eq!(s.body.cjk["ruby"]["align"], "start");
}

#[test]
fn unknown_key_spelling_is_local_to_its_parent_and_uses_public_paths() {
    let config = json!({
        "$schema":"anything","variables":{"fontSzie":"a variable"},
        "bodyText":{"FONTSize":false, "foñtSize":null,"fo🦉tSize":1},
        "diagrams":{"types":{"flowchart":{"lineColor":"red"},"unknown":{"lineColor":false}}},
        "htmlViewer":{"overrides":{"htmlViewer":{},"diagrams":{"classes":[{"lineColor":true}]}}},
        "pageTemplates":[{"id":"spread","frames":[{"name":"body","a~/b":2}]}]
    });
    let items = postext_engine::config::unknown_keys(&config);
    let details = items.iter().map(|w| (w.path.as_str(), w.key.as_str(), w.suggestion.as_deref())).collect::<Vec<_>>();
    assert_eq!(
        details,
        [
            ("htmlViewer.overrides.htmlViewer", "htmlViewer", None),
            ("diagrams.types.unknown", "unknown", None),
            ("diagrams.types.flowchart.lineColor", "lineColor", Some("edge.color")),
            ("bodyText.FONTSize", "FONTSize", Some("fontSize")),
            ("bodyText.foñtSize", "foñtSize", Some("fontSize")),
            ("bodyText.fo🦉tSize", "fo🦉tSize", Some("fontSize")),
            ("htmlViewer.overrides.diagrams.classes[0].lineColor", "lineColor", Some("edge.color")),
            ("/pageTemplates/0/frames/0/a~0~1b", "a~/b", None),
        ]
    );
    assert_eq!(
        items[3].to_string(),
        r#"bodyText.FONTSize: unknown setting "FONTSize" — ignored (did you mean "fontSize"?)"#
    );
    assert!(postext_engine::config::unknown_keys(&json!({"page": [1],"diagramThemes":[1,null],"links":23})).is_empty());
}

#[test]
fn style_checks_preserve_scope_order_and_only_descend_into_named_tokens() {
    let c = json!({
        "headings":{"h1":1},
        "paragraphStyles":[{"id":"a","spacing":10,"dropCap":{"leadIn":{"smallCap":true}}}],
        "codeStyle":{"tokens":{"keyword":{"italc":true},"constructor":{"italc":true},"__proto__":{"bld":true}}},
        "htmlViewer":{"overrides":{"codeStyle":{"wrong":1},"headings":{"h1":1}}},
        "bodyText":{"snapToGrid":false,"tabStops":[{"algin":"end"}]},
        "tabStyle":{}
    });
    let items = postext_engine::config::unknown_keys(&c);
    assert_eq!(
        items.iter().map(|w| w.path.as_str()).collect::<Vec<_>>(),
        [
            "headings.h1",
            "paragraphStyles[0].spacing",
            "htmlViewer.overrides.headings.h1",
            "tabStyle",
            "bodyText.tabStops[0].algin",
            "paragraphStyles[0].dropCap.leadIn.smallCap",
            "codeStyle.tokens.constructor",
            "codeStyle.tokens.__proto__",
            "codeStyle.tokens.keyword.italc",
            "bodyText.snapToGrid"
        ]
    );
    assert_eq!(items[8].suggestion.as_deref(), Some("italic"));
}

#[test]
fn preset_dimensions_are_independent_and_preserve_units() {
    for (name, unit, w, h) in [
        ("11x17", "cm", 11, 17),
        ("12x19", "cm", 12, 19),
        ("17x24", "cm", 17, 24),
        ("21x28", "cm", 21, 28),
        ("broadsheet", "mm", 375, 597),
        ("berliner", "mm", 315, 470),
        ("tabloid", "mm", 280, 430),
        ("compact", "mm", 297, 420),
        ("70x90/32", "mm", 107, 165),
        ("84x108/32", "mm", 130, 200),
        ("60x90/16", "mm", 145, 215),
        ("70x108/16", "mm", 170, 260),
        ("84x108/16", "mm", 205, 260),
        ("60x84/8", "mm", 205, 290),
        ("custom", "cm", 17, 24),
    ] {
        for mask in 0..4 {
            let mut cfg = json!({"page":{"sizePreset":name,"dpi":150}});
            for (i, key) in ["width", "height"].into_iter().enumerate() {
                if mask & (1 << i) != 0 {
                    cfg["page"][key] = json!({"unit":"cm","value":([17,24][i])});
                }
            }
            let styles = Styles::resolve(&cfg, "en").unwrap();
            for (i, key) in ["width", "height"].into_iter().enumerate() {
                let expected = cfg["page"].get(key).cloned().unwrap_or_else(|| json!({"unit":unit,"value":([w,h][i])}));
                assert_eq!(styles.settings["page"][key], expected, "{name} {mask}");
                assert_eq!([styles.page.width, styles.page.height][i], pixels(&expected, 150., 0.).unwrap());
            }
        }
    }
}
