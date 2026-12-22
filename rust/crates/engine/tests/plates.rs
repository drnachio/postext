use postext_engine::{
    Chapter, Command, DesignRole, Engine, OpenOptions, PlateArea, Point, Rect, ResourceField, Result, Snapshot, Target,
    vdt::LineRole,
};
use serde_json::{Value, json};
use std::sync::Arc;

const ROMAN: &[u8] = include_bytes!("../../../../apps/web/public/fonts/Lora-Regular.ttf");
const PNG: &[u8] = include_bytes!("../../../../packages/postext-idml/corpus/pictures/lamp.png");

fn compose(area: Value, placement: Value, text: &str) -> Result<Snapshot> {
    let source: Value = serde_json::from_str(include_str!("../../../migration/composed/reflow.json")).unwrap();
    let mut config = source["config"].clone();
    config["page"]["height"]["value"] = 224.into();
    config["page"]["cutLines"] = json!({"enabled":true,"bleed":{"value":3,"unit":"mm"}});
    config["resourceTypes"] = json!([{"id":"art","name":"Imagen","numberingTemplate":"{n}",
        "captionPrefix":"Lám. {n}","defaultPlacement":{"plate":area}}]);
    config["captionStyle"] = json!({"fontFamily":"Lora","fontSize":{"value":9,"unit":"pt"},
        "gap":{"value":3,"unit":"pt"},"lineHeight":{"value":12,"unit":"pt"},
        "note":{"fontSize":{"value":8,"unit":"pt"},"lineHeight":{"value":10,"unit":"pt"},"gap":{"value":2,"unit":"pt"}}});
    let resource = json!({"id":"lamp","kind":"bitmap","typeId":"art","altText":"Lámpara al amanecer",
        "caption":"Luz.","note":"Museo.","crop":{"x":0.1,"y":0.2,"width":0.8,"height":0.5},
        "bitmap":{"fileId":"lamp.png","width":200,"height":240,"format":"png"},"placement":placement});
    let spec = json!({"version":1,"id":"light","name":"Light","locale":"es","configVersion":postext_engine::CONFIG_VERSION,
        "markdown":"one.md","config":config,"resources":[resource]});
    let doc = OpenOptions::default().from_parts(
        spec,
        vec![Chapter::new("one.md", "", text)],
        [("lamp.png".into(), Arc::from(PNG))].into(),
    )?;
    let mut engine = Engine::new();
    for family in ["Lora", "EB Garamond", "Open Sans"] {
        engine.register_font(family, ROMAN)?;
    }
    engine.compose(&doc)
}

const SOURCE: &str = "Amanecer.\n\n::resource{id=\"lamp\"}\n\nEl museo.";

#[test]
fn an_edge_plate_keeps_the_author_crop_and_resolves_pixels_from_the_project() -> Result<()> {
    for area in [PlateArea::Trim, PlateArea::Bleed] {
        let v = compose(json!(area.as_str()), json!({"width":0.3,"rotate":"ccw"}), SOURCE)?;
        assert_eq!(v.page_count(), 2);
        let p = v.page(1).unwrap();
        let plate = v.plate(1).unwrap();
        let pic = plate.image;
        assert_eq!(v.design_role(1), Some(DesignRole::Plate));
        assert_eq!(plate.area, area);
        assert!(v.plate(0).is_none() && v.plate(2).is_none());
        assert_eq!(pic.bounds, if area == PlateArea::Trim { p.trim } else { p.bleed });
        assert_eq!(pic.alternative(v.document()), "Lámpara al amanecer");
        let crop = pic.crop.unwrap();
        assert!((crop.height - 0.5).abs() < 1e-8 && crop.width < 0.8);
        assert!((crop.center().x - 0.5).abs() < 1e-8 && (crop.center().y - 0.45).abs() < 1e-8);
        assert!((pic.destination().width * 0.8 / p.content.width - plate.scale).abs() < 1e-8);
        let report = v.preflight()?;
        let placed = &report.images[0];
        assert_eq!(placed.bounds, pic.bounds);
        assert_eq!(placed.page, 1);
        assert!((placed.ppi - 120. * 72. / pic.bounds.height).abs() < 1e-7);
        let (_, color) = **plate.fragment.caption_background.as_ref().unwrap();
        assert_eq!(color, postext_engine::Color::WHITE);
        assert!((plate.fragment.lines.last().unwrap().bounds.bottom() - p.content.bottom()).abs() < 1e-7);
    }
    Ok(())
}

#[test]
fn an_edge_tile_still_contains_the_picture_and_its_clip() -> Result<()> {
    let v = compose(json!("bleed"), json!({}), SOURCE)?;
    let plate = v.plate(1).unwrap();
    let edge = plate.image.bounds;
    let tile = Rect::new(edge.x + 1., edge.y + 1., 3., 3.);
    assert!(!plate.fragment.bounds.intersects(tile));
    let list = v.display_region(1, tile)?;
    assert!(list.commands.iter().any(|c| matches!(c,Command::Image(i) if std::ptr::eq(*i,plate.image))));
    assert!(list.commands.iter().any(|c| matches!(c,Command::Push(g)if g.clip==Some(edge))));
    assert_eq!(v.hit_test(1, tile.center()).unwrap().target, Target::Image);
    assert!(v.hit_test(1, Point::new(-1., 1.)).is_none());
    Ok(())
}

#[test]
fn the_note_on_the_paper_band_is_above_the_picture() -> Result<()> {
    let v = compose(json!("trim"), json!({}), SOURCE)?;
    let plate = v.plate(1).unwrap();
    let note = plate.fragment.lines.last().unwrap();
    assert_eq!(note.role, LineRole::ResourceNote);
    let point = note.advance_bounds().center();
    assert!(plate.image.bounds.contains(point));
    let hit = v.hit_test(1, point).unwrap();
    assert_eq!(hit.target, Target::Auxiliary(LineRole::ResourceNote));
    let caret = v.resource_caret_at(1, point).unwrap();
    assert_eq!(caret.target.field, ResourceField::Note);
    assert_eq!(caret.line.location, hit.location);
    let marks = v.resource_highlights(hit.location, ResourceField::Note, 0..5)?;
    assert!(marks.iter().any(|r| r.bounds.contains(point)));
    Ok(())
}

#[test]
fn content_plates_and_opt_outs_preserve_running_roles() -> Result<()> {
    let v = compose(json!(true), json!({}), SOURCE)?;
    let plate = v.plate(1).unwrap();
    assert_eq!(plate.area, PlateArea::Content);
    assert_eq!(v.design_role(1), Some(DesignRole::Body));
    assert!(plate.fragment.caption_background.is_none());
    assert_eq!(plate.image.crop, Some(Rect::new(0.1, 0.2, 0.8, 0.7 - 0.2)));
    for place in [json!({"plate":false}), json!({"position":"here"}), json!({"position":"paragraph"})] {
        let v = compose(json!("bleed"), place, SOURCE)?;
        assert!(v.pages().all(|p| v.plate(p.index).is_none()));
        assert!(v.pages().flat_map(|p| p.images()).any(|i| i.id.as_ref() == "lamp"));
    }
    Ok(())
}

#[cfg(feature = "raster")]
#[test]
fn the_print_crop_and_edge_pixels_are_identical_in_partial_paints() -> Result<()> {
    use postext_engine::{
        CancellationToken, ExportOptions, Format,
        publication::{Bitmap, Rasterizer},
    };
    let sample = |bmp: &Bitmap, x: u32, y: u32| -> [u8; 4] {
        let start = 4 * ((y - bmp.y) * bmp.width + x - bmp.x) as usize;
        bmp.rgba[start..start + 4].try_into().unwrap()
    };
    for area in ["trim", "bleed"] {
        let v = compose(json!(area), json!({}), SOURCE)?;
        let c = CancellationToken::new();
        let image = v.plate(1).unwrap().image;
        let edge = image.bounds;
        let mut raster = Rasterizer::new(&v);
        for dpi in [72., 144., 288.] {
            let options = ExportOptions { page: 1, dpi, ..Default::default() };
            let scale = dpi / 72.;
            let surface = raster.render(&options, &c)?;
            // Reference colours are from the three flat interiors in lamp.png.
            // The authored crop starts at source row 48, with 120 visible rows.
            for (x, y, colour) in [
                (edge.x + 2., edge.y + 2., [245, 240, 225, 255]),
                (edge.center().x, edge.y + edge.height * 0.14, [220, 150, 40, 255]),
                (edge.center().x, edge.y + edge.height * 0.64, [90, 70, 60, 255]),
            ] {
                let px = (x * scale) as u32;
                let py = (y * scale) as u32;
                assert_eq!(sample(&surface, px, py), colour, "{area} {dpi} {x} {y}");
                let tile = raster.render(
                    &ExportOptions { region: Some(Rect::new(x - 1., y - 1., 2., 2.)), ..options.clone() },
                    &c,
                )?;
                for j in tile.y..tile.y + tile.height {
                    for i in tile.x..tile.x + tile.width {
                        assert_eq!(sample(&tile, i, j), sample(&surface, i, j));
                    }
                }
            }
        }
        let svg = v.export_with(Format::Svg, &ExportOptions { page: 1, ..Default::default() }, &c, |_| {})?;
        let text = std::str::from_utf8(&svg.bytes).unwrap();
        assert!(text.contains("data:image/png;base64,") && text.contains("Lámpara al amanecer"));
    }
    Ok(())
}

#[cfg(feature = "publication")]
#[test]
fn the_background_paints_after_the_picture_and_before_its_text_in_both_editable_packages() -> Result<()> {
    use postext_engine::Format;
    for area in ["content", "trim", "bleed"] {
        let v = compose(json!(area), json!({}), SOURCE)?;
        let part = |format, name: &str, needle: &str| -> Result<String> {
            let file = v.export(format)?;
            let xml = postext_compress::unzip(&file.bytes, 8 << 20)
                .unwrap()
                .into_iter()
                .filter(|e| e.name.starts_with(name.as_bytes()))
                .map(|e| String::from_utf8(e.data).unwrap())
                .find(|s| s.contains(needle))
                .unwrap();
            Ok(xml)
        };
        let word = part(Format::DocxFacsimile, "word/document.xml", "ptx picture")?;
        let spread = part(Format::Idml, "Spreads/", "<Image ")?;
        let picture = word.find("ptx picture").unwrap();
        let label = word.find("ptx caption").unwrap();
        let band = &word[picture..label];
        let image = spread.find("</Image></Rectangle>").unwrap();
        let text = spread[image..].find("<TextFrame ").unwrap();
        let panel = &spread[image..image + text];
        assert_eq!(word.matches("ptx picture").count(), 1);
        assert_eq!(spread.matches("<Image ").count(), 1);
        let visible = usize::from(area != "content");
        assert_eq!(band.matches("ptx box").count(), visible, "{area}");
        assert_eq!(band.matches(r#"<a:srgbClr val="FFFFFF""#).count(), visible);
        assert_eq!(panel.matches(r#"ContentType="Unassigned""#).count(), visible);
    }
    Ok(())
}
