//! Resolve project lettering once, then apply cast and local styles.
use postext_engine::{
    Error, Result,
    comics::{
        Placement, Role,
        lettering::{BodyKind, Catalogue, StyleRequest, panel::JoinMode},
    },
};
use serde_json::{Value, json};

#[test]
fn configured_faces_keep_the_declared_order_and_cascade() -> Result<()> {
    let settings = json!({
        "colorPalette":[{"id":"leaf","value":{"hex":"#093"}},{"id":"leaf","value":{"hex":"#aaa"}}],
        "comics":{
            "lettering":{"fontFamily":"  House ","color":{"hex":"#555"}},
            "cast":[{"id":"n","name":"wrong"},{"id":"n","name":"Nia","fontFamily":"Actor","balloonStyle":"free",
                "fill":{"hex":"#fed"},"color":{"hex":"#365"}}],
            "balloonStyles":[{"id":"free","fontFamily":"First","shape":"cloud"},{"id":"free","fontFamily":"Last"},
                {"id":"speech","fontFamily":"Edited"},{"id":"radio","fontFamily":"Edited radio"},{"id":"quiet"}]
        }
    });
    let b = Catalogue::resolve(&settings, "en", 72.)?;
    assert_eq!(b.styles().len(), 11);
    assert_eq!(&*b.styles()[9].id, "free");
    assert_eq!(b.character("n").unwrap().name.as_deref(), Some("Nia"));
    assert_eq!(&*b.style("free").unwrap().family, "First");
    assert_eq!(&*b.style("quiet").unwrap().family, "House");
    let r = StyleRequest {
        speaker: Some("n"),
        role: Role::Speech,
        style: Some("unknown"),
        color: Some("absent"),
        family: None,
    };
    let actor = b.select(r);
    assert_eq!(actor.outline.shape, BodyKind::Cloud);
    assert_eq!((&*actor.family, &*actor.fill, &*actor.color), ("Actor", "#fed", "#365"));
    let line = b.select(StyleRequest { style: Some(" radio "), color: Some(" leaf "), family: Some(" Solo "), ..r });
    assert_eq!((&*line.id, &*line.family, &*line.color), ("radio", "Solo", "#093"));
    for (input, expected) in [("none", "transparent"), ("#fEe3a8bB", "#fEe3a8bB"), ("  #xyz  ", "#365")] {
        let cap = b.select(StyleRequest { role: Role::Caption, color: Some(input), ..r });
        assert_eq!((&*cap.id, &*cap.color), ("caption", expected));
        assert_eq!(cap.position, Some(Placement::Keyword("top-start")));
    }
    Ok(())
}

#[test]
fn relative_lengths_scale_after_the_individual_size() -> Result<()> {
    let settings = json!({"comics":{
        "lettering":{"fontSize":{"unit":"pt","value":12},"letterSpacing":{"unit":"em","value":-0.125},
            "inset":{"value":2.54,"unit":"cm"},"maxColumnChars":8.5,"dropFinalStop":false,
            "joinSameSpeaker":"connector","strictPlacement":false},
        "balloonStyles":[{"id":"sfx","halo":0,"fontScale":1.5,"tailWidth":{"unit":"em","value":0.5},
            "padding":{"unit":"rem","value":0.25},"strokeWidth":1}]
    }});
    let b = Catalogue::resolve(&settings, "", 144.)?;
    assert_eq!(b.locale(), "en");
    assert_eq!((b.em(), b.inset()), (24., 144.));
    assert_eq!(b.policy().join, JoinMode::Connector);
    assert!(!b.policy().strict);
    let s = b.style("sfx").unwrap();
    assert_eq!((s.size, s.outline.padding, s.tail.width, s.letter_spacing), (36., 9., 18., -4.5));
    assert_eq!((s.max_column_chars, s.stroke_width, s.weight), (9, 1., 400));
    assert_eq!(s.drop_final_stop, Some(false));
    assert_eq!(s.outline.halo, 0.);
    assert_eq!(s.halo_color.as_deref(), Some("#ffffff"));
    assert!(b.style("speech").unwrap().halo_color.is_none());
    Ok(())
}

#[test]
fn slant_leading_and_vertical_follow_language_and_explicit_overrides() -> Result<()> {
    for (lang, vertical, face, leading) in [
        ("zh-Hant-HK", true, "LXGW WenKai TC", 1.5),
        ("zh-Hans", false, "Noto Sans SC", 1.5),
        ("ja", true, "Zen Antique", 1.5),
        ("ar", false, "Playpen Sans Arabic", 1.45),
        ("el", false, "Comic Relief", 1.15),
    ] {
        let b = Catalogue::resolve(&Value::Null, lang, 96.)?;
        let i = b.style("inner").unwrap();
        assert_eq!((b.vertical(), &*i.family, i.line_height), (vertical, face, leading), "{lang}");
        assert_eq!(i.italic.unwrap_or(false), lang == "el");
    }
    let h = json!({"layout":{"writingMode":"vertical-rl"},"comics":{"lettering":{"writingMode":"horizontal","lineHeight":2}}});
    let b = Catalogue::resolve(&h, "ja", 96.)?;
    assert!(!b.vertical());
    assert_eq!(b.style("speech").unwrap().line_height, 2.);
    let v = json!({"comics":{"lettering":{"writingMode":"vertical"}}});
    assert!(Catalogue::resolve(&v, "en", 96.)?.vertical());
    Ok(())
}

#[test]
fn invalid_scales_and_unresolved_base_sizes_are_errors() {
    for dpi in [0., -1., 1e10, f64::INFINITY, f64::NAN] {
        assert!(matches!(Catalogue::resolve(&Value::Null, "en", dpi), Err(Error::Layout(_))));
    }
    for bad in [
        json!({"fontSize":{"value":4,"unit":"em"}}),
        json!({"fontSize":{"value":4,"unit":"unknown"}}),
        json!({"maxColumnChars":1e19}),
    ] {
        assert!(Catalogue::resolve(&json!({"comics":{"lettering":bad}}), "en", 96.).is_err());
    }
    // A size of nothing is not a size, and a negative inset passes the border.
    let set = |v: Value| Catalogue::resolve(&json!({"comics":{"lettering":v}}), "en", 96.).unwrap();
    assert_eq!(set(json!({"fontSize":0})).em(), 10.);
    assert_eq!(set(json!({"inset":{"value":-3,"unit":"px"}})).inset(), -3.);
}
