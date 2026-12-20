use super::{Content, Display, FloatPosition, Item, Plan};
use crate::{
    Alignment, BlockId, Color, Composer, Measures, Paragraph, Point, Rect, Result, WritingMode,
    markup::Marks,
    style::dim,
    vdt::{Cell, Image, LineRole, Object, PlacedLine, Role, Table},
};
use serde_json::Value;
use std::sync::Arc;

pub(super) fn text(v: &Value) -> &str {
    v.as_str().or_else(|| v["text"].as_str()).unwrap_or_default()
}
pub(super) fn paragraph_lines(p: &Paragraph, left: f64, top: f64, role: LineRole, out: &mut Vec<PlacedLine>) {
    let mut y = top;
    for line in p.lines.iter() {
        let bounds = Rect::new(left + line.offset, y, line.natural, line.height);
        out.push(PlacedLine { bounds, line: line.clone(), role });
        y += line.height;
    }
}
fn value(v: &Value, default: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.0 && *n <= 1e7).unwrap_or(default)
}

fn crop_rect(spec: &Value) -> Option<Rect> {
    let x = spec["x"].as_f64()?;
    let y = spec["y"].as_f64()?;
    let right = (x + spec["width"].as_f64()?).clamp(0., 1.);
    let bottom = (y + spec["height"].as_f64()?).clamp(0., 1.);
    let x = x.clamp(0., 1.);
    let y = y.clamp(0., 1.);
    let w = right - x;
    let h = bottom - y;
    (w >= 0.02 && h >= 0.02 && (w < 1. - 1e-6 || h < 1. - 1e-6)).then(|| Rect::new(x, y, w, h))
}
fn image(
    id: &str,
    spec: &Value,
    width: f64,
    height: f64,
    dpi: f64,
    align: Option<&str>,
    standalone: bool,
) -> (Image, f64) {
    let poster = &spec["video"]["poster"];
    let bitmap = spec["bitmap"].is_object() || poster.is_object();
    let media = if poster.is_object() {
        poster
    } else if bitmap {
        &spec["bitmap"]
    } else if spec["svg"].is_object() {
        &spec["svg"]
    } else {
        spec
    };
    let crop = crop_rect(&spec["crop"]);
    let w = value(&media["width"], width);
    let h = value(&media["height"], w * if spec["svg"].is_object() { 0.75 } else { 0.65 });
    let sw = w * crop.map_or(1., |r| r.width);
    let sh = h * crop.map_or(1., |r| r.height);
    let normal = if bitmap { sw * dpi / value(&media["resolution"], dpi) } else { width };
    let mut dw = if standalone { value(&spec["displayWidth"], normal) } else { normal }.min(width);
    let mut dh = dw * sh / sw;
    if dh > height && dh > 0.0 {
        dw *= height / dh;
        dh = height
    }
    let factor = match align {
        Some("right" | "end") => 1.,
        Some("center") => 0.5,
        None if !bitmap => 0.5,
        _ => 0.,
    };
    let bounds = Rect::new((width - dw) * factor, 0.0, dw, dh);
    let img = Image {
        id: id.into(),
        file: spec["file"].as_str().or_else(|| media["fileId"].as_str()).map(Arc::from),
        svg: spec["svg"].as_str().map(Arc::from),
        bounds,
        alt: text(spec.get("alt").unwrap_or(&spec["altText"])).into(),
        decorative: spec["decorative"] == true,
        crop,
        intrinsic: if media["width"].is_number() && media["height"].is_number() {
            Some((w.round() as u32, h.round() as u32))
        } else {
            None
        },
    };
    (img, dh)
}

mod table;
use table::table;

pub(super) fn inline(plan: &Plan<'_>, key: &str, spec: &Value) -> bool {
    let Some(resource) = plan.doc.resource(key) else { return true };
    let position = spec["placement"].get("position").unwrap_or_else(|| resource.placement(plan.doc, "position"));
    matches!(position.as_str(), Some("here" | "paragraph"))
}

pub(super) fn build(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    key: &Arc<str>,
    spec: &Value,
    width: f64,
) -> Result<Vec<Item>> {
    let entry = crate::project::media_entry(spec, plan.doc);
    let spec = entry.as_ref();
    let page = &plan.styles.page;
    let mut style = plan.styles.body.as_ref().clone();
    style.first_indent = 0.0;
    style.indent = 0.0;
    style.runt.0 = 0.0;
    style.writing = WritingMode::Horizontal;
    style.before = style.text.leading * 0.5;
    style.after = style.before;
    style.snap = true;
    let kind = if plan.doc.resource(key).is_some() || plan.doc.config().get("resourceTypes").is_some() {
        spec["typeId"].as_str().and_then(|id| plan.doc.resource_type(id))
    } else {
        None
    };
    let defaults = kind.map_or(&Value::Null, |t| &t["defaultPlacement"]);
    let placement = |key: &str| spec["placement"].get(key).unwrap_or(&defaults[key]);
    style.span = placement("span") == "page" || spec["span"] == "page";
    let floating = if page.writing.vertical() {
        None
    } else {
        match placement("position").as_str() {
            Some("here" | "paragraph") => None,
            Some("top") => Some(FloatPosition::Top),
            Some("bottom") => Some(FloatPosition::Bottom),
            _ => Some(FloatPosition::Auto),
        }
    };
    let width = if style.span { page.content_area(0).width } else { width };
    let mut lines = vec![];
    let is_table = spec["table"]["model"]["rows"].is_array();
    let (object, mut depth) = if is_table {
        table(plan, worker, &style, spec, width, &mut lines)?
    } else {
        let (img, h) = image(
            key,
            spec,
            width,
            (page.content_area(0).height - style.text.leading * 2.0).max(1.0),
            page.dpi,
            placement("align").as_str(),
            true,
        );
        (Object::Image(img), h)
    };
    if floating.is_none() {
        style.before = style.text.leading;
        style.after = 0.;
    }
    let mut resolved = None;
    let caption = text(&spec["caption"]);
    let label = plan.outline.resources.get(key).map_or("", |s| s.caption.as_str());
    if !caption.is_empty() || kind.is_some_and(|k| k["captionPrefix"].as_str().is_some_and(|s| !s.is_empty())) {
        let settings = &plan.styles.settings["captionStyle"];
        let mut c = style.overlay(settings, page)?;
        c.align = match settings["align"].as_str() {
            Some("center") => Alignment::Center,
            Some("right") => Alignment::Right,
            _ => Alignment::Start,
        };
        c.hyphenate = settings["hyphenation"] == true;
        c.text.bold_color = Color::read(&settings["labelColor"], c.text.color);
        c.text.italic_color = c.text.color;
        let separator = settings["labelSeparator"].as_str().unwrap_or(". ");
        let prefix = if label.is_empty() { String::new() } else { format!("{label}{separator}") };
        let plain = crate::Parser::snippet(caption, plan.doc.config());
        #[cfg(feature = "csl")]
        let source = plan.outline.citation_pages.as_ref().and_then(|v| v.captions.get(key)).unwrap_or(&plain);
        #[cfg(not(feature = "csl"))]
        let source = &plain;
        let full = source.captioned(
            if caption.is_empty() { prefix.trim_end() } else { &prefix },
            Marks { bold: settings["labelBold"] != false, italic: settings["labelItalic"] == true, ..Marks::default() },
            settings["descriptionItalic"] == true,
        );
        let paragraph = worker.text(&full, full.units(), &c, &Measures::uniform(&width))?;
        depth += dim(&settings["gap"], page.dpi, c.text.size, 0.0);
        paragraph_lines(&paragraph, 0.0, depth, LineRole::Caption, &mut lines);
        depth += paragraph.depth;
        resolved = Some(Arc::new(full));
    }
    let note = text(&spec["note"]);
    let resource_note = if note.trim().is_empty() {
        None
    } else {
        let cs = &plan.styles.settings["captionStyle"];
        let settings = &cs["note"];
        let mut c = style.overlay(settings, page)?;
        if let Some(f) = cs["fontFamily"].as_str() {
            c.text.family = f.into();
        }
        c.align = match settings["align"].as_str() {
            Some("center") => Alignment::Center,
            Some("right") => Alignment::Right,
            Some("justify") => Alignment::Justify,
            _ => Alignment::Start,
        };
        c.hyphenate = settings["hyphenation"] == true;
        c.text.bold_color = c.text.color;
        c.text.italic_color = c.text.color;
        #[cfg(feature = "csl")]
        let resolved = plan.outline.citation_pages.as_ref().and_then(|v| v.resource_notes.get(key));
        #[cfg(not(feature = "csl"))]
        let resolved: Option<&crate::markup::Text> = None;
        let source = resolved.cloned().unwrap_or_else(|| crate::Parser::snippet(note, plan.doc.config()));
        let paragraph = worker.text(&source, note.encode_utf16().count(), &c, &Measures::uniform(&width))?;
        if !paragraph.lines.is_empty() {
            depth += dim(&settings["gap"], page.dpi, c.text.size, 0.0);
            paragraph_lines(&paragraph, 0., depth, LineRole::ResourceNote, &mut lines);
            depth += paragraph.depth;
        }
        Some(Arc::new(source))
    };
    let display = Display {
        caption: resolved,
        resource_note,
        floating,
        object: Some(Arc::new(object)),
        lines: lines.into(),
        depth: depth.max(0.01),
    };
    Ok(vec![Item {
        id,
        role: if is_table { Role::Table } else { Role::Figure },
        anchor: Some(key.clone()),
        style: Arc::new(style),
        content: Content::Display(display),
    }])
}

pub(super) fn translated(object: &Object, delta: Point) -> Object {
    match object {
        Object::Image(image) => Object::Image(Image { bounds: image.bounds.translate(delta), ..image.clone() }),
        Object::Vector { bounds, svg, alt } => {
            Object::Vector { bounds: bounds.translate(delta), svg: svg.clone(), alt: alt.clone() }
        }
        Object::Table(table) => {
            let cells = table
                .cells
                .iter()
                .map(|c| Cell {
                    bounds: c.bounds.translate(delta),
                    image: c
                        .image
                        .as_ref()
                        .map(|i| Arc::new(Image { bounds: i.bounds.translate(delta), ..(**i).clone() })),
                    ..c.clone()
                })
                .collect();
            Object::Table(Table {
                bounds: table.bounds.translate(delta),
                rules: table.rules.translated(delta),
                cells,
                ..table.clone()
            })
        }
    }
}
