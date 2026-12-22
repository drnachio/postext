use super::{Content, Display, FloatPosition, Item, Plan};
use crate::{
    Alignment, BlockId, Color, Composer, Paragraph, Point, Rect, Result, WritingMode,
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
pub(super) fn value(v: &Value, default: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.0 && *n <= 1e7).unwrap_or(default)
}

/// Compose fractional image coordinates, including an optional authored crop.
pub(super) fn crop(parent: Option<Rect>, child: Rect) -> Rect {
    let r = parent.unwrap_or(Rect::new(0., 0., 1., 1.));
    Rect::new(r.x + child.x * r.width, r.y + child.y * r.height, child.width * r.width, child.height * r.height)
}
pub(super) fn crop_rect(spec: &Value) -> Option<Rect> {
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
pub(super) fn image(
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

mod plate;
mod sizing;
mod table;
use table::table;

/// Physical frame inside the wider flow slot. The image within it
/// may be smaller again. Apply this translation only when placing it.
#[derive(Clone, Copy)]
pub(super) enum Frame {
    /// A page-wide reservation with an upright picture.
    Plate(crate::PlateArea),
    Narrow {
        offset: f64,
        width: f64,
    },
    /// Image and text remain horizontal in a vertical flow.
    Upright {
        offset: f64,
        width: f64,
        height: f64,
        ignored: bool,
    },
    /// An actual quarter-turn on a horizontal sheet.
    Turn {
        clockwise: bool,
        width: f64,
        height: f64,
    },
}
impl Frame {
    fn narrow(slot: f64, requested: &Value, dpi: f64, align: Option<&str>, floating: bool) -> Option<Self> {
        let width = if let Some(share) = requested.as_f64().filter(|n| *n > 0. && *n < 1.) {
            slot * share
        } else if matches!(requested["unit"].as_str(), Some("mm" | "cm" | "in" | "pt")) {
            let px = dim(requested, dpi, 1., slot);
            if px <= 0. || px >= slot * (1. - 1e-9) {
                return None;
            }
            // The inline path resolves a minimum one percent share.
            // A floating length remains physical until slot placement.
            if floating { px } else { px.max(slot * 0.01) }
        } else {
            return None;
        };
        let fraction = match align {
            Some("right" | "end") => 1.,
            Some("center") => 0.5,
            _ => 0.,
        };
        Some(Self::Narrow { width, offset: (slot - width) * fraction })
    }
}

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
    fixed: Option<&super::flow::fixed::Format>,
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
        spec["typeId"].as_str().and_then(|id| plan.doc.type_for_resource(id))
    } else {
        None
    };
    let place = crate::project::Placement::new(spec, kind);
    let placement = |key: &str| place.get(key);
    let writing = fixed.map_or(page.writing, |f| f.body.writing);
    let vertical = writing.vertical();
    let columns = if page.side.is_some() || !page.flow { 1 } else { page.columns };
    let plate = if fixed.is_none() && !vertical { place.plate_area() } else { None };
    style.span = plate.is_some() || place.spans_page(columns, !vertical);
    let floating = match placement("position").as_str() {
        _ if plate.is_some() => Some(FloatPosition::Top),
        Some("here" | "paragraph") => None,
        Some("top") => Some(FloatPosition::Top),
        Some("bottom") => Some(FloatPosition::Bottom),
        _ => Some(FloatPosition::Auto),
    };
    let turn = if plate.is_some() { None } else { place.clockwise() };
    let across = vertical || turn.is_some();
    let area = page.content_area(0);
    let columns =
        if floating.is_some() && placement("span") != "side" && !style.span { place.columns().min(columns) } else { 1 };
    let slot = if style.span {
        page.writing.measure(area)
    } else {
        width * columns as f64 + page.gutter * (columns - 1) as f64
    };
    let align = placement("align").as_str();
    let align = if fixed.is_some() && page.mirrored_flow && !across {
        match align {
            Some("right" | "end") => Some("left"),
            Some("left" | "start") => Some("right"),
            None if spec["bitmap"].is_object() => Some("right"),
            other => other,
        }
    } else {
        align
    };
    let mut frame = match plate {
        Some(area) => Some(Frame::Plate(area)),
        None => Frame::narrow(slot, placement("width"), page.dpi, align, floating.is_some()),
    };
    let (offset, slot_width) = match frame {
        Some(Frame::Narrow { offset, width }) => (offset, width),
        _ => (0., slot),
    };
    let grid = plan.styles.body.text.leading;
    // The local frame's width takes up flow depth on a turned sheet.
    // Keep the normal float gap and use a whole number of grid lines.
    let band = (((page.writing.depth(area) + 0.01) / grid).floor() * grid - grid).max(1.);
    let mut width = if vertical && let Some(format) = fixed {
        format.max_depth.unwrap_or_else(|| writing.depth(area).max(1.))
    } else if across {
        band
    } else {
        slot_width
    };
    let mut lines = vec![];
    let is_table = spec["table"]["model"]["rows"].is_array();
    let (mut object, mut depth) = if is_table {
        table(plan, worker, &style, spec, width, &mut lines)?
    } else {
        let max_height = if across {
            slot_width.max(1.)
        } else if fixed.is_some() || plate.is_some() {
            // A composed frame can cross the gutter or occupy the trim.
            // Applying the running text inset here changes the ladder's
            // original size and its discrete 2.5% rungs.
            f64::MAX
        } else {
            (area.height - style.text.leading * 2.).max(1.)
        };
        let align = if across { Some("left") } else { align };
        if across
            && !vertical
            && placement("width").is_object()
            && matches!(placement("width")["unit"].as_str(), Some("mm" | "cm" | "in" | "pt"))
        {
            let limit = dim(placement("width"), page.dpi, 1., width);
            if limit > 0. {
                width = width.min(limit);
            }
        }
        let (mut img, mut h) = image(key, spec, width, max_height, page.dpi, align, plate.is_none());
        if plate.is_some() && spec["kind"] == "video" {
            // The poster provides the aspect ratio, never a print size.
            let video = &spec["video"];
            let (w, height) = if video["poster"].is_object() {
                (img.bounds.width, img.bounds.height)
            } else {
                img.crop = None;
                (value(&video["width"], 16.), value(&video["height"], 9.))
            };
            h = width * height / w;
            img.bounds = Rect::new(0., 0., width, h);
        }
        if across {
            width = width.min(img.bounds.width.max(1.));
        }
        (Object::Image(img), h)
    };
    if let Some(format) = fixed {
        let leading = format.body.text.leading;
        // A composed frame is a box. Its own leading governs both
        // margins, which collapse at the first and last child.
        let layout = &plan.styles.settings["layout"];
        style.before = if layout["inlineResourceGapInBoxes"] == false { 0. } else { leading };
        style.after = if layout["inlineResourceGap"] == "above" { 0. } else { style.before };
    } else if floating.is_none() {
        style.before = style.text.leading;
        style.after = 0.;
    }
    let mut resolved = None;
    let mut caption_background = None;
    let cs = plan.styles.caption_style(kind)?;
    let alignment = |value: &Value| match value.as_str() {
        Some("center") => Alignment::Center,
        Some("end" | "right") => Alignment::Right,
        Some("justify") => Alignment::Justify,
        _ if vertical && fixed.is_some() => Alignment::Left,
        _ => Alignment::Start,
    };
    let caption = text(&spec["caption"]);
    let entry = plan.outline.resources.get(key);
    let label = entry.map_or("", |s| s.caption.as_str());
    if !caption.trim().is_empty() || kind.is_some_and(|k| k["captionPrefix"].as_str().is_some_and(|s| !s.is_empty())) {
        let settings = cs.as_ref();
        let mut c = style.overlay(settings, page)?;
        c.align = alignment(&settings["align"]);
        c.hyphenate = settings["hyphenation"] == true;
        c.text.bold_color = c.text.color;
        c.text.italic_color = c.text.color;
        let own = !label.is_empty() && settings["labelLine"] == "own" && entry.is_some_and(|s| !s.number.is_empty());
        let separator = if own { "\u{2028}" } else { entry.map_or("", |s| s.separator(settings)) };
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
        let label_style = (!label.is_empty()).then(|| {
            (
                Color::read(&settings["labelColor"], c.text.color),
                own.then(
                    || if settings["labelAlign"].is_string() { alignment(&settings["labelAlign"]) } else { c.align },
                ),
            )
        });
        let painted = settings["backgroundEnabled"] == true;
        let pad = if painted { dim(&settings["padding"], page.dpi, c.text.size, 0.).max(0.) } else { 0. };
        let paragraph =
            worker.legend(&full, caption.encode_utf16().count(), &c, (width - 2. * pad).max(1.), label_style)?;
        let gap = dim(&settings["gap"], page.dpi, c.text.size, 0.);
        let height = paragraph.depth + 2. * pad;
        let top = if settings["position"] == "above" {
            let by = Point::new(0., height + gap);
            object = translated(&object, by);
            for line in &mut lines {
                line.bounds = line.bounds.translate(by);
            }
            0.
        } else {
            depth + gap
        };
        if painted {
            caption_background =
                Some(Arc::new((Rect::new(0., top, width, height), Color::read(&settings["background"], Color::WHITE))));
        }
        paragraph_lines(&paragraph, pad, top + pad, LineRole::Caption, &mut lines);
        depth += height + gap;
        resolved = Some(Arc::new(full));
    }
    let note = text(&spec["note"]);
    let resource_note = if note.trim().is_empty() {
        None
    } else {
        let settings = &cs["note"];
        let mut c = style.overlay(settings, page)?;
        if let Some(f) = cs["fontFamily"].as_str() {
            c.text.family = f.into();
        }
        c.align = alignment(&settings["align"]);
        c.hyphenate = settings["hyphenation"] == true;
        c.text.bold_color = c.text.color;
        c.text.italic_color = c.text.color;
        #[cfg(feature = "csl")]
        let resolved = plan.outline.citation_pages.as_ref().and_then(|v| v.resource_notes.get(key));
        #[cfg(not(feature = "csl"))]
        let resolved: Option<&crate::markup::Text> = None;
        let source = resolved.cloned().unwrap_or_else(|| crate::Parser::snippet(note, plan.doc.config()));
        let paragraph = worker.legend(&source, note.encode_utf16().count(), &c, width, None)?;
        if !paragraph.lines.is_empty() {
            depth += dim(&settings["gap"], page.dpi, c.text.size, 0.0);
            paragraph_lines(&paragraph, 0., depth, LineRole::ResourceNote, &mut lines);
            depth += paragraph.depth;
        }
        Some(Arc::new(source))
    };
    if vertical {
        frame = Some(Frame::Upright { offset, width, height: depth, ignored: turn.is_some() });
        depth = width;
    } else if let Some(clockwise) = turn {
        frame = Some(Frame::Turn { clockwise, width, height: depth });
        depth = width;
    }
    style.writing = writing;
    let mut display = Display {
        columns,
        frame,
        caption: resolved,
        caption_background,
        resource_note,
        floating,
        object: Some(Arc::new(object)),
        lines: lines.into(),
        depth: depth.max(0.01),
    };
    if plate.is_some() {
        display.fit_plate(plan.doc, width, band, page.mirrored_flow);
    } else if fixed.is_some() && !across && plan.styles.settings["layout"]["fitFiguresToPage"] == true {
        display.fit_picture_to_page(plan.doc, width, page.mirrored_flow, area.height - grid);
    }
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
