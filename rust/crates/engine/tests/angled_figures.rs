//! Physical slots and visible ink in vertical text and both quarter turns.
use postext_engine::{
    Chapter, Command, Engine, OpenOptions, Rect, ResourceField, Result, Snapshot, Target, vdt::LineRole,
};
use serde_json::{Value, json};
use std::collections::BTreeMap;

fn picture(turn: &str, columns: u32, kind: &str) -> Result<Snapshot> {
    let mut engine = Engine::new();
    let font = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, &font[..])?;
    }
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    if columns == 2 {
        config["layout"]["layoutType"] = "double".into();
        config["page"]["width"]["value"] = 332.into();
    }
    config["captionStyle"] = json!({"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},
        "gap":{"value":3,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"}});
    let mut resource = json!({"id":"ship","kind":"bitmap","typeId":"figure","altText":"Velero","placement":{},
        "bitmap":{"fileId":"ship.png","width":64,"height":84,"format":"png"}});
    if turn == "upright" {
        config["layout"]["writingMode"] = "vertical-rl".into();
    } else {
        resource["placement"]["rotate"] = turn.into();
    }
    match kind {
        "resolution" => resource["bitmap"]["resolution"] = 300.into(),
        "wide" => {
            resource["bitmap"]["width"] = 400.into();
            resource["bitmap"]["height"] = 100.into();
        }
        "narrow" => resource["placement"]["width"] = json!({"value":56,"unit":"pt"}),
        "wrapped" => resource["caption"] = "Costa. La luz del mar.".into(),
        _ => resource["caption"] = "Costa.".into(),
    }
    let input = |key: &str| source["text"][key].as_str().unwrap();
    let paragraph = [input("port"), input("dawn"), input("sun")].join("\n\n");
    let text = format!("{paragraph}\n\n{}\n\n::resource{{id=\"ship\"}}\n\n{paragraph}", input("old"));
    let manifest = json!({"version":1,"id":"ship","name":"Puerto","locale":"es","configVersion":postext_engine::CONFIG_VERSION,
        "markdown":"one.md","config":config,"resources":[resource]});
    let doc = OpenOptions::default().from_parts(manifest, vec![Chapter::new("one.md", "", text)], BTreeMap::new())?;
    engine.compose(&doc)
}

#[test]
fn the_turned_slot_surrounds_the_separate_picture_and_caption() -> Result<()> {
    for turn in ["cw", "ccw"] {
        let v = picture(turn, 1, "caption")?;
        let location = v.reference_location("ship").unwrap();
        let f = v.fragment(location).unwrap();
        let img = v.page(1).unwrap().images().next().unwrap();
        let body = f.transform.bounds(img.bounds);
        assert_eq!(f.page_bounds(), Rect::new(16., 16., 144., 64.));
        assert_eq!(body, Rect::new(if turn == "cw" { 31. } else { 16. }, 16., 84., 64.));
        assert_eq!(v.hit_test(1, body.center()).unwrap().target, Target::Image);
        let marks = v.resource_highlights(location, ResourceField::Caption, 0..5)?;
        let point = marks[0].bounds.center();
        assert_eq!(v.hit_test(1, point).unwrap().target, Target::Auxiliary(LineRole::Caption));
        let c = v.resource_caret_at(1, point).unwrap();
        assert_eq!(c.start.y, c.end.y);
        assert_eq!(c.start.x > c.end.x, turn == "cw");
        assert_eq!(c.target.field, ResourceField::Caption);
        let list = v.display_region(1, body)?;
        assert!(list.commands.iter().any(|cmd| matches!(cmd,Command::Image(i) if std::ptr::eq(*i,img))));
        let check = v.preflight()?;
        assert_eq!(check.images[0].bounds, body);
    }
    Ok(())
}

#[test]
fn the_narrowest_usable_caption_can_be_wider_than_its_picture() -> Result<()> {
    let v = picture("upright", 2, "wrapped")?;
    let f = v.fragment(v.reference_location("ship").unwrap()).unwrap();
    assert_eq!(f.lines.iter().map(|l| l.text()).collect::<Vec<_>>(), ["Figura\u{a0}1. Costa.", "La luz del mar."]);
    let b = f.page_bounds();
    assert!((b.width - 62.54911).abs() < 0.00001);
    assert_eq!(b.height, 90.);
    let img = v.page(0).unwrap().images().next().unwrap();
    assert!((img.bounds.x - 28.).abs() < 1e-8);
    assert_eq!((img.bounds.y, img.bounds.width, img.bounds.height), (16., 48., 63.));
    assert_eq!(f.lines[1].bounds.bottom(), b.bottom());
    assert!(f.lines.iter().all(|l| l.bounds.right() <= b.right()));
    assert_eq!(v.resource_highlights(v.reference_location("ship").unwrap(), ResourceField::Caption, 0..22)?.len(), 2);
    Ok(())
}

#[test]
fn a_generated_counter_can_wrap_without_a_fictitious_editorial_source() -> Result<()> {
    let v = picture("upright", 1, "resolution")?;
    let f = v.fragment(v.reference_location("ship").unwrap()).unwrap();
    assert_eq!(f.lines.iter().map(|l| l.text()).collect::<Vec<_>>(), ["Fi-", "gu-", "ra", "1."]);
    assert!(f.lines[..2].iter().all(|l| l.line.word_divided.is_some()));
    assert!(f.lines.iter().all(|l| l.line.source.is_empty()));
    assert!(!v.diagnostics().iter().any(|d| d.code.starts_with("wordDivided")));
    let v = picture("upright", 1, "narrow")?;
    let f = v.fragment(v.reference_location("ship").unwrap()).unwrap();
    assert!((f.bounds.width - 34.45759).abs() < 0.00001);
    assert!(f.lines[0].bounds.width <= f.bounds.width);
    Ok(())
}

#[test]
fn a_wide_picture_uses_the_second_tier_on_the_citing_sheet() -> Result<()> {
    let v = picture("upright", 2, "wide")?;
    assert_eq!(v.page_count(), 1);
    let f = v.fragment(v.reference_location("ship").unwrap()).unwrap();
    assert_eq!(f.column, 1);
    assert_eq!(f.page_bounds(), Rect::new(44., 118., 272., 90.));
    let p = v.page(0).unwrap();
    assert_eq!(p.images().next().unwrap().bounds, Rect::new(44., 118., 272., 68.));
    assert!(!p.fragments.iter().any(|b| !b.floating && b.page_bounds().intersects(f.page_bounds())));
    Ok(())
}
