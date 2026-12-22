//! Ordinary images retain their authored aspect, crop and description in flow.
use postext_engine::{
    Chapter, Engine, OpenOptions, Result, Snapshot,
    vdt::{Fragment, Image, Object},
};
use serde_json::{Value, json};
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");

fn compose(mut resource: Value, placement: Value, settings: Value, raw: &str) -> Result<Snapshot> {
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    for (field, val) in settings.as_object().unwrap() {
        for (k, v) in val.as_object().unwrap() {
            config[field][k] = v.clone();
        }
    }
    if config["captionStyle"].is_null() {
        config["captionStyle"] = json!({"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},
        "gap":{"value":3,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"}});
    }
    resource["id"] = "ship".into();
    resource["altText"] = "Lámpara al amanecer".into();
    resource["typeId"] = "figure".into();
    if resource["caption"].is_null() {
        resource["caption"] = "Costa.".into();
    }
    resource["placement"] = placement;
    let manifest = json!({"name":"Puerto","version":1,"id":"puerto","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"es","markdown":"one.md","config":config,"resources":[resource]});
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("one.md", "", raw)],
        [("lamp.png".into(), Arc::from(PNG))].into(),
    )?;
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, ROMAN)?;
    }
    engine.compose(&doc)
}

fn art(v: &Snapshot) -> (&Fragment, &Image) {
    v.pages()
        .flat_map(|p| p.fragments.iter())
        .find_map(|f| match f.object.as_deref() {
            Some(Object::Image(i)) if i.id.as_ref() == "ship" => Some((f, i)),
            _ => None,
        })
        .unwrap()
}

const INLINE: &str = "Alba.\n\n::resource{id=\"ship\"}\n\nSur.";
const OPENING: &str = "::resource{id=\"ship\"}\n\nSur.";

fn lamp() -> Value {
    json!({"kind":"bitmap","bitmap":{"fileId":"lamp.png","width":200,"height":240,"format":"png"}})
}
fn close(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-8, "{a} != {b}");
}

#[test]
fn the_lamp_is_taller_than_the_former_two_row_limit() -> Result<()> {
    for spec in [lamp(), json!({"kind":"svg","svg":{"width":200,"height":240,"fileId":"lamp.svg"}})] {
        let v = compose(spec, json!({"position":"here"}), json!({}), INLINE)?;
        let (f, img) = art(&v);
        close(f.bounds.height, 187.8);
        close(img.bounds.width, 144.);
        close(img.bounds.height, 172.8);
        close(f.lines.last().unwrap().bounds.y, img.bounds.bottom() + 3.);
        assert_eq!(v.page_count(), 3);
        assert!(
            v.display_list(1)?
                .commands
                .iter()
                .any(|c| matches!(c,postext_engine::Command::Image(i) if i.bounds==img.bounds))
        );
        assert!(!v.diagnostics().iter().any(|d| d.code == "frame-overflow"));
    }
    Ok(())
}

#[test]
fn file_metadata_affects_natural_size_without_mutating_the_resource() -> Result<()> {
    for (policy, header, explicit, width) in [
        (json!("file"), 180., None, 80.),
        (json!("file"), 96.1, None, 144.),
        (json!(144), 200., None, 100.),
        (json!("document"), 180., None, 144.),
        (json!(144), 200., Some(240.), 60.),
    ] {
        let mut r = lamp();
        r["bitmap"]["fileResolution"] = header.into();
        if let Some(ppi) = explicit {
            r["bitmap"]["resolution"] = Value::from(ppi);
        }
        let v = compose(
            r,
            json!({"position":"here","align":"right"}),
            json!({"layout":{"bitmapResolution":policy}}),
            OPENING,
        )?;
        let (_, img) = art(&v);
        close(img.bounds.width, width);
        close(img.bounds.right(), 160.);
        close(img.bounds.height, 1.2 * width);
        let b = &v.document().resource("ship").unwrap().metadata()["bitmap"];
        assert_eq!(b["resolution"].as_f64(), explicit);
        assert_eq!(b["fileResolution"].as_f64(), Some(header));
    }
    Ok(())
}

#[test]
fn an_inside_caption_uses_the_side_opposite_the_picture() -> Result<()> {
    let mut r = lamp();
    r["note"] = "Archivo.".into();
    for (align, x, text) in [("right", 88., 16.), ("left", 16., 100.)] {
        let v = compose(
            r.clone(),
            json!({"position":"here","width":0.5,"align":align,"captionSide":"inside"}),
            json!({}),
            INLINE,
        )?;
        let (f, img) = art(&v);
        close(img.bounds.x, x);
        close(img.bounds.width, 72.);
        close(f.bounds.height, 86.4);
        close(f.lines[0].bounds.x, text);
        close(f.lines[0].bounds.y, img.bounds.y);
        assert!(f.lines.iter().all(|l| !l.bounds.intersects(img.bounds)));
        assert!(f.resource_note.is_some());
    }
    Ok(())
}

#[test]
fn optional_fit_reserves_one_row_and_a_legend_and_crops_inside_the_original() -> Result<()> {
    let cfg = json!({"layout":{"fitFiguresToPage":true}});
    let v = compose(lamp(), json!({"position":"here","align":"center"}), cfg.clone(), OPENING)?;
    let (frame, img) = art(&v);
    close(frame.bounds.height, 176.);
    close(img.bounds.height, 161.);
    close(img.bounds.x, 16. + (144. - 161. / 1.2) / 2.);
    let mut r = lamp();
    r["crop"] = json!({"x":0.125,"y":0.0625,"width":0.75,"height":0.875});
    r["safeArea"] = json!({"x":0.25,"y":0.125,"width":0.5,"height":0.5});
    let v = compose(r, json!({"position":"here"}), cfg, OPENING)?;
    let (_, img) = art(&v);
    close(img.bounds.height, 161.);
    close(img.bounds.width, 144.);
    let c = img.crop.unwrap();
    close(c.x, 0.125);
    close(c.width, 0.75);
    assert!(c.y >= 0.0625 && c.y <= 0.125 && c.bottom() >= 0.625 && c.bottom() <= 0.9375);
    close(200. * c.width / img.bounds.width, 240. * c.height / img.bounds.height);
    Ok(())
}

#[test]
fn a_bottom_float_can_start_above_the_body_and_keeps_the_overflow_notice() -> Result<()> {
    let mut picture = lamp();
    picture["bitmap"]["height"] = 400.into();
    let v = compose(picture, json!({"position":"bottom"}), json!({}), INLINE)?;
    let (f, img) = art(&v);
    assert!(f.floating);
    close(img.bounds.height, 288.);
    close(f.bounds.y, -95.8);
    let overs: Vec<_> = v.diagnostics().iter().filter(|d| d.code == "frame-overflow").collect();
    assert_eq!(overs.len(), 1);
    assert_eq!(overs[0].page, Some(1));
    assert!(overs[0].source.is_some());
    Ok(())
}
