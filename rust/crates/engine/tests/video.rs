//! Physical resources use the poster for printing and the movie only for playback.
use postext_engine::{
    Chapter, Engine, OpenOptions, Rect, Result, Snapshot,
    vdt::{Fragment, Image, Object},
};
use serde_json::{Value, json};
use std::sync::Arc;

#[path = "video/controls.rs"]
mod controls;
#[cfg(feature = "publication")]
#[path = "video/publication.rs"]
mod publication;

const ROMAN: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");

const SOURCE: &str = "Alba.\n\n::resource{id=\"ship\"}\n\nSur.";

fn compose(resource: Value, placement: Value) -> Result<Snapshot> {
    sample(resource, placement, SOURCE, |_| {})
}

fn sample(
    mut resource: Value,
    placement: Value,
    source_text: &str,
    configure: impl FnOnce(&mut Value),
) -> Result<Snapshot> {
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    config["captionStyle"] = json!({"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},
        "gap":{"value":3,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"}});
    configure(&mut config);
    resource["id"] = "ship".into();
    resource["altText"] = "Lámpara al amanecer".into();
    resource["typeId"] = "figure".into();
    resource["caption"] = "Costa.".into();
    resource["placement"] = placement;
    let manifest = json!({"name":"Puerto","version":1,"id":"puerto","configVersion":postext_engine::CONFIG_VERSION,
        "locale":"es","markdown":"one.md","config":config,"resources":[resource]});
    let doc = OpenOptions::default().from_parts(
        manifest,
        vec![Chapter::new("one.md", "", source_text)],
        [("lamp.png".into(), Arc::from(PNG)), ("Reel.MP4".into(), Arc::from(&b"playback only"[..]))].into(),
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

fn poster() -> Value {
    json!({"kind":"video","video":{"fileId":"Reel.MP4","width":160,"height":90,
      "poster":{"width":200,"height":240,"format":"png","resolution":600,"fileId":"lamp.png"}}})
}

#[test]
fn the_poster_is_set_at_the_measure_and_reaches_preflight() -> Result<()> {
    let mut r = poster();
    r["crop"] = json!({"x":0.1,"y":0.25,"width":0.8,"height":0.5});
    let v = compose(r, json!({"position":"here"}))?;
    let (frame, pic) = art(&v);
    assert_eq!(pic.file.as_deref(), Some("lamp.png"));
    assert_eq!(pic.intrinsic, Some((200, 240)));
    assert_eq!(pic.bounds.width, 144.);
    assert_eq!(pic.bounds.height, 108.);
    assert_eq!(frame.bounds.height, 123.);
    assert_eq!(pic.crop, Some(Rect::new(0.1, 0.25, 0.8, 0.5)));
    let report = v.preflight()?;
    assert_eq!(report.images.len(), 1);
    assert_eq!(report.images[0].bounds, pic.bounds);
    assert!((report.images[0].ppi - 80.).abs() < 1e-8);
    Ok(())
}

#[test]
fn a_movie_without_a_poster_never_becomes_a_bitmap() -> Result<()> {
    for (video, height) in [
        (json!({"width":60,"height":25}), 60.),
        (json!({"width":60}), 81.),
        (json!({"height":25}), 81.),
        (json!({}), 81.),
    ] {
        let r = json!({"file":"Reel.MP4","video":video,"crop":{"x":0.25,"y":0.25,"width":0.5,"height":0.5}});
        let v = compose(r, json!({"position":"here"}))?;
        let (_, img) = art(&v);
        assert!(img.file.is_none() && img.svg.is_none() && img.intrinsic.is_none() && img.crop.is_none());
        assert_eq!((img.bounds.width, img.bounds.height), (144., height));
        assert!(v.preflight()?.images.is_empty());
    }
    Ok(())
}

#[test]
fn the_outer_box_keeps_the_column_and_the_caption_keeps_the_inner_origin() -> Result<()> {
    for (kind, input, w, h) in [
        ("video", poster(), 72., 86.4),
        (
            "bitmap",
            json!({"kind":"bitmap","bitmap":{"width":200,"height":240,"fileId":"lamp.png","resolution":600}}),
            24.,
            28.8,
        ),
    ] {
        let v = compose(input, json!({"position":"here","width":0.5,"align":"right"}))?;
        let (f, img) = art(&v);
        assert_eq!((f.bounds.x, f.bounds.width), (16., 144.), "{kind}");
        assert_eq!(img.bounds.right(), f.bounds.right());
        assert!((img.bounds.width - w).abs() < 1e-8 && (img.bounds.height - h).abs() < 1e-8);
        assert_eq!(f.lines[0].bounds.x, 88.);
    }
    Ok(())
}

#[test]
fn a_compact_movie_expands_to_the_same_visible_plate_as_the_nested_poster() -> Result<()> {
    for mode in ["content", "trim", "bleed"] {
        let compact = compose(json!({"file":"Reel.MP4","poster":"lamp.png"}), json!({"plate":mode}))?;
        let nested = compose(poster(), json!({"plate":mode}))?;
        let a = compact.plate(1).unwrap();
        let b = nested.plate(1).unwrap();
        assert_eq!(a.image.file.as_deref(), Some("lamp.png"));
        assert_eq!(a.image.bounds, b.image.bounds);
        assert_eq!(a.image.crop, b.image.crop);
        assert!((a.scale - b.scale).abs() < 1e-8, "{mode}");
    }
    Ok(())
}

#[cfg(feature = "raster")]
#[test]
fn the_poster_paints_without_a_video_decoder() -> Result<()> {
    use postext_engine::{CancellationToken, ExportOptions, Format, publication::Rasterizer};
    let v = compose(json!({"file":"Reel.MP4","poster":"lamp.png"}), json!({"position":"here","width":0.5}))?;
    let c = CancellationToken::new();
    let options = ExportOptions { page: 0, dpi: 72., ..Default::default() };
    let surface = Rasterizer::new(&v).render(&options, &c)?;
    let b = art(&v).1.bounds;
    let i = 4 * ((b.y + b.height * 0.14) as u32 * surface.width + b.center().x as u32) as usize;
    assert_eq!(&surface.rgba[i..i + 4], &[220, 150, 40, 255]);
    let svg = v.export_with(Format::Svg, &options, &c, |_| {})?;
    let svg = std::str::from_utf8(&svg.bytes).unwrap();
    assert!(svg.contains("data:image/png;base64,") && svg.contains("Lámpara al amanecer"));
    assert!(!svg.contains("Reel.MP4"));
    Ok(())
}

#[test]
fn the_oversized_float_cannot_carry_the_next_paragraph_to_another_sheet() -> Result<()> {
    for columns in [1, 2] {
        let mut r = poster();
        r["video"]["poster"]["width"] = 64.into();
        r["video"]["poster"]["height"] = 84.into();
        let v = sample(r, json!({"position":"top"}), SOURCE, |cfg| {
            if columns == 2 {
                cfg["layout"]["layoutType"] = "double".into();
                cfg["page"]["width"]["value"] = 332.into();
                cfg["layout"]["gutterWidth"] = json!({"unit":"pt","value":12});
            }
        })?;
        let (f, image) = art(&v);
        assert!(f.floating);
        assert_eq!(f.bounds, Rect::new(16., 16., 144., 204.));
        assert_eq!(image.bounds.height, 189.);
        assert_eq!(v.pages().count(), 2);
        assert_eq!(v.page(0).unwrap().fragments.len(), 2);
        assert_eq!(v.page(1).unwrap().fragments.len(), 1);
        assert_eq!(v.diagnostics().iter().map(|d| (d.code, d.page)).collect::<Vec<_>>(), [("frame-overflow", Some(1))]);
    }
    Ok(())
}

#[test]
fn a_closing_slot_cannot_evict_the_line_that_makes_it_available() -> Result<()> {
    let mut r = poster();
    r["video"]["poster"]["width"] = 64.into();
    r["video"]["poster"]["height"] = 84.into();
    r["crop"] = json!({"x":0.125,"y":0.25,"width":0.75,"height":0.5});
    for (first, page) in [("Alba", 0), ("La luz de la mañana en el puerto de Cádiz", 1)] {
        let v = sample(r.clone(), json!({"position":"top"}), &SOURCE.replace("Alba", first), |_| {})?;
        assert!(v.diagnostics().is_empty(), "{:?}", v.diagnostics());
        assert_eq!(v.page(page).unwrap().images().count(), 1);
        assert_eq!(v.page(0).unwrap().fragments.iter().filter(|f| !f.floating).count(), 2);
    }
    Ok(())
}

#[test]
fn an_isolated_image_after_a_forced_break_keeps_its_physical_float_height() -> Result<()> {
    let v = sample(
        json!({"file":"Reel.MP4"}),
        json!({"position":"top"}),
        "Alba.\n\n:::pagebreak\n\n::resource{id=\"ship\"}",
        |_| {},
    )?;
    let (f, _) = art(&v);
    assert!(f.floating);
    assert_eq!(f.bounds.height, 96.);
    assert_eq!(v.page(1).unwrap().images().count(), 1);
    Ok(())
}

#[test]
fn running_art_uses_the_proportions_of_the_still() -> Result<()> {
    let v = sample(poster(), json!({}), "Alba.", |cfg| {
        cfg["header"]["elements"] = json!([{"id":"seal","kind":"image","resourceId":"ship",
            "placement":{"size":{"width":10}}}]);
    })?;
    let pic = v
        .page(0)
        .unwrap()
        .decorations
        .iter()
        .find_map(|d| match d {
            postext_engine::vdt::Decoration::Image(img) => Some(img),
            _ => None,
        })
        .unwrap();
    assert_eq!(pic.file.as_deref(), Some("lamp.png"));
    assert_eq!((pic.bounds.width, pic.bounds.height), (10., 12.));
    Ok(())
}
