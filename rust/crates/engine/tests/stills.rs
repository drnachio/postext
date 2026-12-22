//! Ordinary images retain their authored aspect, crop and description in flow.
use postext_engine::{
    Chapter, Document, Edit, Engine, OpenOptions, Result, Snapshot,
    quality::MediaChange,
    vdt::{Fragment, Image, Object},
};
use serde_json::{Value, json};
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");

fn project(mut resource: Value, placement: Value, settings: Value, raw: &str) -> Result<(Engine, Document)> {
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
    Ok((engine, doc))
}
fn compose(resource: Value, placement: Value, settings: Value, raw: &str) -> Result<Snapshot> {
    let (engine, doc) = project(resource, placement, settings, raw)?;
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

#[test]
fn the_column_can_accept_a_local_size_without_altering_an_older_revision() -> Result<()> {
    let (engine, doc) =
        project(lamp(), json!({"position":"here"}), json!({"layout":{"fitFiguresToPage":true}}), INLINE)?;
    let mut session = engine.session(doc)?;
    let original = session.compose()?;
    close(art(&original).1.bounds.height, 145.);
    let long = "La luz de la mañana en el puerto de Cádiz";
    let next = session.edit(Edit::new(&original, 0, 0..4, long))?.snapshot;
    close(art(&next).1.bounds.height, 129.);
    close(art(&original).1.bounds.height, 145.);
    let para = "Luz.\n\n".repeat(7);
    let extent = long.len() + 3;
    let moved = session.edit(Edit::new(&next, 0, 0..extent, para.as_str()))?.snapshot;
    let (_, img) = art(&moved);
    // Fewer than half the natural fitted pixels remain. Move it and
    // restore the full height on the new page.
    close(img.bounds.height, 161.);
    assert!(matches!(moved.media_notices().last().unwrap().change, MediaChange::ResourceMoved { .. }));
    let restored = session.edit(Edit::new(&moved, 0, 0..para.len(), "Alba.\n\n"))?.snapshot;
    assert!(restored.pages().eq(original.pages()));
    assert_eq!(restored.diagnostics(), original.diagnostics());
    Ok(())
}

#[test]
fn a_body_width_legend_can_wrap_again_in_a_shorter_column() -> Result<()> {
    let mut picture = lamp();
    picture["caption"] = "La costa del norte.".into();
    picture["note"] = "Archivo.".into();
    let config = json!({"layout":{"fitFiguresToPage":true},
        "captionStyle":{"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"},
        "gap":{"value":3,"unit":"pt"},"note":{"fontSize":{"value":8,"unit":"pt"},"lineHeight":{"value":10,"unit":"pt"},"gap":{"value":2,"unit":"pt"}}}});
    let v = compose(picture, json!({"position":"here","captionMeasure":"body","align":"right"}), config, INLINE)?;
    let (frame, img) = art(&v);
    assert_eq!(frame.lines.len(), 3);
    close(frame.bounds.height, 160.);
    close(img.bounds.height, 121.);
    close(img.bounds.right(), 160.);
    for line in frame.lines.iter() {
        close(line.bounds.x, img.bounds.x);
        assert!(line.bounds.right() <= frame.bounds.right() + 1e-8);
    }
    Ok(())
}

#[test]
fn safe_cropping_works_without_the_optional_scaling_lever() -> Result<()> {
    let mut picture = lamp();
    picture["safeArea"] = json!({"x":0.2,"y":0.125,"width":0.6,"height":0.5});
    let v = compose(picture.clone(), json!({"position":"here"}), json!({}), INLINE)?;
    let (f, img) = art(&v);
    close(f.bounds.y, 48.);
    close(img.bounds.height, 145.);
    close(img.bounds.width, 144.);
    let crop = img.crop.unwrap();
    close(crop.height, 145. / 172.8);
    close(crop.y, (1. - crop.height) * 0.25);
    picture["safeArea"] = json!({"x":0.2,"y":0.01,"width":0.6,"height":0.98});
    let moved = compose(picture, json!({"position":"here"}), json!({}), INLINE)?;
    let (_, img) = art(&moved);
    close(img.bounds.height, 172.8);
    assert!(img.crop.is_none());
    Ok(())
}

#[test]
fn only_an_author_request_triggers_the_print_width_advice() -> Result<()> {
    for (policy, own, width, expected) in [
        (json!("file"), false, None, false),
        (json!("file"), true, None, true),
        (json!(36), false, None, true),
        (json!(50), false, None, false),
        (json!(36), false, Some(0.75), false),
    ] {
        let mut r = lamp();
        r["bitmap"]["fileResolution"] = 36.into();
        if own {
            r["bitmap"]["resolution"] = 36.into();
        }
        let v = compose(
            r,
            json!({"position":"here","width":width}),
            json!({"page":{"width":{"value":332,"unit":"pt"}},
            "layout":{"layoutType":"double","bitmapResolution":policy}}),
            INLINE,
        )?;
        let warnings = v.media_notices();
        let notice = warnings.iter().find(|m| matches!(m.change, MediaChange::PictureBelowPrintSize { .. }));
        assert_eq!(notice.is_some(), expected);
        if let Some(n) = notice {
            assert_eq!(
                n.change,
                MediaChange::PictureBelowPrintSize {
                    scale: 0.36,
                    print_width_px: 400,
                    width_px: 144,
                    page_width_px: 300
                }
            );
            assert_eq!(n.source.start.utf8, 7);
            assert_eq!(n.page, Some(0));
        }
    }
    Ok(())
}

#[test]
fn the_same_crop_has_stable_coordinates_in_flow_and_on_an_independent_plate() -> Result<()> {
    let mut resource = lamp();
    resource["crop"] = json!({"x":0.1,"y":0.2,"width":0.8,"height":0.5});
    let v = compose(resource.clone(), json!({"plate":"content"}), json!({}), INLINE)?;
    let picture = art(&v).1;
    let crop = picture.crop.unwrap();
    let w = 200. * crop.width;
    let h = 240. * crop.height;
    // The original frame survives JSON and binary VDT projections.
    // These equalities intentionally preserve the order of operations.
    assert_eq!(picture.bounds.width, 144.);
    assert_eq!(picture.bounds.height, 144. * h / w);
    assert_ne!(picture.bounds.height, 144. * (h / w));

    resource["bitmap"]["resolution"] = 150.into();
    let v = compose(resource, json!({"position":"here"}), json!({}), INLINE)?;
    let picture = art(&v).1;
    let scale = 72. / 150.;
    let natural = 200. * scale * crop.width;
    let height = 240. * scale * crop.height;
    assert_eq!(picture.bounds.width, natural);
    assert_eq!(picture.bounds.height, natural * (height / natural));
    Ok(())
}

#[test]
fn an_extreme_resolution_cannot_create_a_non_finite_aspect() -> Result<()> {
    let mut resource = lamp();
    resource["bitmap"]["resolution"] = json!(1.0e-305);
    let view = compose(resource, json!({"position":"here"}), json!({}), INLINE)?;
    let picture = art(&view).1;
    assert_eq!(picture.bounds.width, 144.);
    close(picture.bounds.height, 172.8);
    Ok(())
}
