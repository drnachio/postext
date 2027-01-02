use super::{Content, Display, FloatPosition, Item, Plan};
use crate::{
    BlockId, Composer, Paragraph, Point, Rect, Result, WritingMode,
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
        out.push(PlacedLine::new(bounds, line.clone(), role));
        y += line.height;
    }
}
pub(super) fn value(v: &Value, default: f64) -> f64 {
    v.as_f64().filter(|n| n.is_finite() && *n > 0.0 && *n <= 1e7).unwrap_or(default)
}

pub(super) use crate::media::crop::{crop, crop_rect};
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum ImageSlot {
    /// Running illustration. Resolve the physical size before applying a crop.
    Flow,
    /// The author can override the width within a composed frame.
    Frame,
    /// Page art, table cells and furniture let their container set the width.
    Container,
}

pub(super) fn image(
    id: &str,
    spec: &Value,
    width: f64,
    height: f64,
    styles: &crate::Styles,
    align: Option<&str>,
    slot: ImageSlot,
) -> (Image, f64) {
    if spec["kind"] == "video" {
        return Image::video_poster(id, spec, width);
    }
    let bitmap = spec["bitmap"].is_object();
    let media = if bitmap {
        &spec["bitmap"]
    } else if spec["svg"].is_object() {
        &spec["svg"]
    } else {
        spec
    };
    let crop = crop_rect(&spec["crop"]);
    let w = value(&media["width"], 0.);
    let h = value(&media["height"], 0.);
    let known = w > 0. && h > 0.;
    let dpi = styles.page.dpi;
    let ppi = if bitmap && known {
        crate::project::resolution::layout_resolution(media, &styles.settings["layout"]["bitmapResolution"], dpi)
    } else {
        dpi
    };
    // Match the source builder's operation order in running flow. The
    // other slots derive their height from the placed width in pixels.
    // Reassociating these products changes retained crops and baselines.
    let flow = slot == ImageSlot::Flow;
    let scale = if flow { dpi / ppi } else { 1. };
    let sw = (w * scale) * crop.map_or(1., |r| r.width);
    let sh = (h * scale) * crop.map_or(1., |r| r.height);
    let drawn = spec["kind"] == "diagram";
    let normal = if drawn {
        w
    } else if !bitmap || !known {
        width
    } else if flow {
        sw
    } else {
        sw * dpi / ppi
    };
    let mut dw = match slot {
        ImageSlot::Container => normal,
        ImageSlot::Flow | ImageSlot::Frame => value(&spec["displayWidth"], normal),
    };
    // A drawing already has the size it is set at, which may be wider.
    if !drawn {
        dw = dw.min(width);
    }
    let mut dh = if known {
        if flow { dw * (sh / sw) } else { dw * sh / sw }
    } else if bitmap || spec["svg"].is_object() {
        dw * 0.75
    } else {
        dw * value(&media["height"], dw * 0.65) / value(&media["width"], dw)
    };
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
    let bounds = Rect::new((width - dw).max(0.) * factor, 0.0, dw, dh);
    let img = Image {
        id: id.into(),
        file: spec["file"].as_str().or_else(|| media["fileId"].as_str()).map(Arc::from),
        svg: spec["svg"].as_str().map(Arc::from),
        bounds,
        alt: text(spec.get("alt").unwrap_or(&spec["altText"])).into(),
        decorative: spec["decorative"] == true,
        crop,
        video: None,
        diagram: None,
        slices: None,
        labels: None,
        tint: None,
        intrinsic: if media["width"].is_number() && media["height"].is_number() {
            Some((w.round() as u32, h.round() as u32))
        } else {
            None
        },
    };
    (img, dh)
}

mod across;
mod diagram;
pub(crate) use diagram::Drawings;
pub(super) use diagram::{findings as diagram_findings, tell};
pub(super) mod divide;
mod legend;
pub(super) mod margin;
mod plate;
mod safe;
mod sizing;
mod still;
pub(super) use still::{PictureFit, Shrink};
mod table;
pub(crate) use legend::note_style;
#[cfg(feature = "publication")]
pub(crate) use table::{Rules as TableLook, header_rows};
pub(crate) use table::{cell_style, settings as table_settings};
mod video;

/// Physical frame inside the wider flow slot. The image within it
/// may be smaller again. Apply this translation only when placing it.
#[derive(Clone, Copy)]
pub(super) enum Frame {
    /// A page-wide reservation with an upright picture.
    Plate(crate::PlateArea),
    Narrow {
        /// The inline block retains the column, even when its art is narrower.
        full_slot: bool,
        offset: f64,
        width: f64,
    },
    /// Image and text remain horizontal in a vertical flow.
    Upright {
        offset: f64,
        width: f64,
        height: f64,
        /// The length of the column, and the share of its room before a table.
        extent: f64,
        share: f64,
        ignored: bool,
    },
    /// An actual quarter-turn on a horizontal sheet.
    Turn {
        clockwise: bool,
        // The upright width is already stored as the display depth.
        // Keep this frame as small as an upright frame for every item.
        full_slot: bool,
        offset: f64,
        extent: f64,
        height: f64,
    },
}
impl Display {
    /// The physical frame shared by a trial of a float and its final placement.
    pub(super) fn in_column(&self, mut bounds: Rect, writing: WritingMode, mirrored: bool) -> Rect {
        match self.frame {
            Some(Frame::Narrow { offset, width, .. }) => {
                bounds.x += if mirrored { bounds.width - offset - width } else { offset };
                bounds.width = width;
            }
            Some(Frame::Upright { offset, width, height, extent, share, .. }) => {
                if writing == WritingMode::VerticalRl {
                    bounds.x = bounds.right() - width;
                }
                bounds.y += offset + (extent - height).max(0.) * share;
                bounds.width = width;
                bounds.height = height;
            }
            _ => (),
        }
        bounds
    }
}

impl Frame {
    fn narrow(
        slot: f64,
        requested: &Value,
        dpi: f64,
        align: Option<&str>,
        floating: bool,
        full_slot: bool,
    ) -> Option<Self> {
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
        Some(Self::Narrow { full_slot, width, offset: (slot - width) * fraction })
    }
}

pub(super) fn inline(doc: &crate::Document, key: &str, spec: &Value) -> bool {
    let Some(resource) = doc.resource(key) else { return true };
    let position = spec["placement"].get("position").unwrap_or_else(|| resource.placement(doc, "position"));
    matches!(position.as_str(), Some("here" | "paragraph"))
}

pub(super) mod score;
pub(super) mod strip;
fn display_style(base: &crate::ParagraphStyle) -> crate::ParagraphStyle {
    let mut style = base.clone();
    style.first_indent = 0.0;
    style.indent = 0.0;
    style.runt.0 = 0.0;
    style.writing = WritingMode::Horizontal;
    style.before = style.text.leading * 0.5;
    style.after = style.before;
    style.snap = true;
    style
}

#[derive(Clone, Copy)]
pub(super) enum Measure<'a> {
    Column(f64),
    Slot(f64),
    /// In a box, with the depth that the boxes around it take. Without a box
    /// it stands in a group of columns alone.
    Inset(f64, &'a crate::ParagraphStyle, Option<f64>),
}

impl Measure<'_> {
    pub(super) fn slot(self, columns: usize, gutter: f64) -> f64 {
        match self {
            Self::Column(w) => w * columns as f64 + gutter * (columns - 1) as f64,
            Self::Slot(w) | Self::Inset(w, ..) => w,
        }
    }
}

/// An ordinary float and a picture inserted after a paragraph both
/// inherit any authored words for that resource in the current chapter.
pub(super) fn cited(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    key: &Arc<str>,
    resource: &crate::Resource,
    measure: Measure<'_>,
    fixed: Option<&super::flow::fixed::Format>,
) -> Result<Vec<Item>> {
    let entry = resource.with_figure_words(plan.chapters[id.chapter].figure_words(resource.id()));
    build(plan, worker, id, key, &entry, measure, fixed)
}

pub(super) fn build(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    key: &Arc<str>,
    spec: &Value,
    measure: Measure<'_>,
    fixed: Option<&super::flow::fixed::Format>,
) -> Result<Vec<Item>> {
    let entry = crate::project::media_entry(spec, plan.doc);
    let spec = entry.as_ref();
    let kind = if plan.doc.resource(key).is_some() || plan.doc.config().get("resourceTypes").is_some() {
        spec["typeId"].as_str().and_then(|id| plan.doc.type_for_resource(id))
    } else {
        None
    };
    let place = crate::project::Placement::new(spec, kind);
    let page = &plan.styles.page;
    // What leaves the text of a section does not take its pitch.
    let loose = fixed.is_none() && !place.inline();
    let plan = &Plan { styles: if loose { plan.main } else { plan.styles }, ..*plan };
    let inset = match measure {
        Measure::Inset(_, body, _) => Some(body),
        _ => None,
    };
    // Its words are set over the text of the box or of the frame.
    let around = inset.or_else(|| fixed.map(|f| f.body.as_ref()));
    let mut style = display_style(around.unwrap_or(&plan.styles.body));
    let placement = |key: &str| place.get(key);
    let writing = fixed.map_or(page.writing, |f| f.body.writing);
    let vertical = writing.vertical();
    let columns = if page.has_float_side() { 1 } else { page.columns };
    let plate = if fixed.is_none() && !vertical { place.plate_area() } else { None };
    // An inline picture takes the measure of its enclosing frame or
    // box. Only a picture set in the main flow can use the page span.
    style.span = plate.is_some() || fixed.is_none() && inset.is_none() && place.spans_page(columns, !vertical);
    let floating = match placement("position").as_str() {
        _ if plate.is_some() => Some(FloatPosition::Top),
        Some("here" | "paragraph") => None,
        Some("top") => Some(FloatPosition::Top),
        Some("bottom") => Some(FloatPosition::Bottom),
        Some("auto") | None => Some(FloatPosition::Auto),
        _ => Some(FloatPosition::Unrecognised),
    };
    let aside = floating.is_some()
        && fixed.is_none()
        && plate.is_none()
        && placement("span") == "side"
        && matches!(measure, Measure::Column(_))
        && page.has_float_side();
    let turn = if plate.is_some() || aside && !vertical { None } else { place.clockwise() };
    let across = vertical || turn.is_some();
    let area = page.content_area(0);
    let in_text = !matches!(measure, Measure::Inset(..));
    let columns =
        if floating.is_some() && placement("span") != "side" && !style.span { place.columns().min(columns) } else { 1 };
    let slot = if style.span {
        page.writing.measure(area)
    } else if aside {
        page.side_measure()
    } else {
        measure.slot(columns, page.gutter)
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
    // A figure of vertical text keeps its band whole.
    let stands = vertical && in_text && floating.is_none() && !aside && !style.span && columns == 1;
    // Lines may run beside it: then it takes its share of the column.
    let alongside = !across
        && !aside
        && !style.span
        && columns == 1
        && plate.is_none()
        && (floating.is_none() || matches!(placement("captionSide"), Value::Null | Value::Bool(false)));
    let alongside = if alongside { super::beside::Request::resource(spec, place, plan.styles) } else { None };
    let align = match &alongside {
        Some(asked) => Some(if asked.end { "right" } else { "left" }),
        None => align,
    };
    let own_width = alongside.as_ref().map_or(placement("width"), |asked| &asked.width);
    let is_table = spec["table"]["model"]["rows"].is_array();
    let picture = (fixed.is_none() || vertical)
        && !is_table
        && matches!(spec["kind"].as_str(), Some("bitmap" | "svg" | "video" | "diagram"));
    let fit_across = across && picture;
    let ordinary = !across && picture && plate.is_none();
    let inside = ordinary && placement("captionSide") == "inside";
    let mut frame = match plate {
        None if fit_across && !vertical && placement("width").is_object() => None,
        Some(area) => Some(Frame::Plate(area)),
        None => Frame::narrow(
            slot,
            own_width,
            page.dpi,
            align,
            floating.is_some(),
            floating.is_none() && (fixed.is_none() || !in_text) && !across,
        ),
    };
    let side_width = if inside {
        Some(match frame.take() {
            Some(Frame::Narrow { width, .. }) => width,
            _ => slot * 0.5,
        })
    } else {
        None
    };
    let (offset, slot_width) = match frame {
        Some(Frame::Narrow { offset, width, .. }) => (offset, width),
        _ => (0., slot),
    };
    let engraved = score::example(plan, spec, slot_width);
    let spec = engraved.as_ref();
    let grid = plan.styles.body.text.leading;
    // The local frame's width takes up flow depth on a turned sheet.
    // Keep the normal float gap and use a whole number of grid lines.
    let band = (((page.writing.depth(area) + 0.01) / grid).floor() * grid - grid).max(1.);
    let mut width = if vertical && let Some(format) = fixed {
        let own = format.rooms.as_ref().and_then(|rooms| rooms.get(&id).copied());
        let room = own.or(format.max_depth).unwrap_or_else(|| writing.depth(area).max(1.));
        match measure {
            Measure::Inset(_, _, Some(_)) => room.min(lying(plan, worker, id, key, spec, measure, format)?),
            _ => room,
        }
    } else if let Measure::Inset(_, _, margins) = measure
        && vertical
        && is_table
    {
        // It stands within the sides of its box.
        (band + grid - margins.unwrap_or(0.)).clamp(1., band)
    } else if across {
        band
    } else {
        slot_width
    };
    // A diagram is drawn for the room that its picture has.
    let (drawing, drawn) = diagram::example(plan, worker, spec, kind, side_width.unwrap_or(width));
    let spec = drawing.as_ref();
    let place = crate::project::Placement::new(spec, kind);
    let placement = |key: &str| place.get(key);
    let align = if drawn.is_some() && alongside.is_none() { placement("align").as_str() } else { align };
    let fits_page = diagram::Drawn::fits_page(drawn.as_ref());
    let mut lines = vec![];
    let maximum = width;
    let mut rows = None;
    let (mut object, mut depth) = if is_table {
        let grid = table::measure(plan, worker, id, &style, spec, width)?;
        let (table, depth) = grid.set(None, &mut lines);
        // A table in a box or in a frame of the page stays whole, unless it is
        // upright and too tall for the column of its box.
        if fixed.is_none() && if in_text { !vertical || floating.is_some() } else { vertical } {
            rows = Some((grid, table.clone()));
        }
        (Object::Table(table), depth)
    } else {
        let max_height = if fit_across {
            f64::MAX
        } else if across {
            slot_width.max(1.)
        } else if fixed.is_some()
            || plate.is_some()
            || matches!(spec["kind"].as_str(), Some("bitmap" | "svg" | "video" | "score" | "diagram"))
        {
            // An ordinary illustration has its natural height until the
            // caption and note have been measured. Plates and composed
            // frames also do their own fit.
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
        let slot = if ordinary {
            ImageSlot::Flow
        } else if plate.is_some() || fit_across {
            ImageSlot::Container
        } else {
            ImageSlot::Frame
        };
        let (mut img, h) = image(key, spec, width, max_height, plan.styles, align, slot);
        img.with_diagram(drawn);
        if across && !fit_across {
            width = width.min(img.bounds.width.max(1.));
        }
        (Object::Image(img), h)
    };
    if let Some(body) = around {
        // A box suppresses its outer gaps. The layout setting only
        // controls the extra line of space, never an authored margin.
        let layout = &plan.styles.settings["layout"];
        let gap = if layout["inlineResourceGapInBoxes"] == false { 0. } else { body.text.leading };
        style.before = gap.max(inset.map_or(0., |p| p.before));
        let below = if layout["inlineResourceGap"] == "above" { 0. } else { gap };
        style.after = below.max(inset.map_or(0., |p| p.after));
    } else if floating.is_none() {
        // A section with its own line pitch keeps the gap of the book.
        style.before = plan.main.body.text.leading;
        let boxed = !page.banded() && place.inline() && place.get("span") == "page";
        style.after = match boxed {
            true if plan.styles.settings["layout"]["inlineResourceGap"] == "above" => 0.,
            true => plan.main.body.text.leading,
            false => plan.styles.body.after,
        };
    }
    let legend = legend::Legend::new(plan, spec, kind, key, &style, vertical && fixed.is_some())?;
    let mut sizing_plan = None;
    let mut legend_slot = legend::Slot::full(width);
    let measured = if fit_across && let Object::Image(img) = &mut object {
        let fit = across::fit(worker, &legend, img.bounds, maximum, slot_width)?;
        img.bounds = fit.picture;
        width = fit.width;
        legend_slot = legend::Slot::full(width);
        depth = fit.picture.height;
        fit.legend
    } else if ordinary && let Object::Image(img) = &mut object {
        let smaller = plan.styles.settings["layout"]["fitFiguresToPage"] == true;
        let room = (fits_page || smaller).then_some(area.height - grid);
        let mut sizing = still::Measure::new(img, spec, place, (width, page), room, side_width);
        // Across the page it stands in a box, which never makes it smaller.
        sizing.inline = smaller && !(place.inline() && place.get("span") == "page");
        let (body, slot, measured) = sizing.measure(worker, &legend, f64::INFINITY)?;
        sizing_plan = Some(sizing);
        sizing.set_picture(img, body);
        depth = body.height;
        legend_slot = slot;
        measured
    } else {
        let measured = legend.measure(worker, width)?;
        if plate.is_some()
            && placement("captionMeasure") == "body"
            && let Object::Image(img) = &object
            && img.bounds.width > 0.
            && img.bounds.height > 0.
        {
            let edge = match placement("align").as_str() {
                Some("center") => 0.5,
                Some("right" | "end") => 1.,
                _ => 0.,
            };
            let (slot, measured) = plate::narrowed(worker, &legend, img.bounds, (width, band), edge, measured)?;
            legend_slot = slot;
            measured
        } else {
            measured
        }
    };
    if spec["kind"] == "video"
        && let Object::Image(img) = &mut object
    {
        img.video = Some(crate::vdt::Video::build(
            spec,
            &plan.styles.settings["videoStyle"],
            page.dpi,
            plan.doc.resource(key),
            img.bounds,
        ));
    }
    // The words can stand in the column of floats instead, level with the
    // figure. The placer decides once it knows what that column holds.
    let margin = placement("captionSide") == true
        && alongside.is_none()
        && page.has_float_side()
        && in_text
        && !(aside || across || style.span || inside)
        && fixed.is_none()
        && plate.is_none()
        && columns == 1
        && (floating.is_some() || plan.styles.settings["layout"]["inlineCaptionSide"] != false);
    let alone = margin.then(|| (margin::at_head(&object), lines.clone(), depth));
    let mut caption_background = legend.place(&measured, legend_slot, Some(&mut object), &mut depth, &mut lines);
    if vertical {
        let height = if fit_across {
            let share = match align {
                Some("right" | "end") => 1.,
                Some("center") => 0.5,
                _ => 0.,
            };
            let dy = (slot_width - depth).max(0.) * share;
            if dy > 0. {
                let by = Point::new(0., dy);
                object = translated(&object, by);
                for line in &mut lines {
                    line.bounds = line.bounds.translate(by);
                }
                if let Some(band) = &mut caption_background {
                    Arc::make_mut(band).0.y += dy;
                }
            }
            slot_width
        } else if fixed.is_some() {
            slot_width
        } else {
            depth
        };
        let share = match align {
            Some("right" | "end") if is_table && floating.is_some() => 1.,
            Some("center") if is_table && floating.is_some() => 0.5,
            _ => 0.,
        };
        frame = Some(Frame::Upright { offset, width, height, extent: slot_width, share, ignored: turn.is_some() });
        depth = width;
    } else if let Some(clockwise) = turn {
        frame = Some(Frame::Turn { clockwise, height: depth, full_slot: fit_across, offset, extent: slot_width });
        depth = width;
    }
    style.writing = writing;
    let mut display = Display {
        columns,
        frame,
        caption: legend.caption(),
        caption_background,
        resource_note: legend.note(),
        picture_fit: None,
        adjust: Default::default(),
        divided: None,
        margin: None,
        floating,
        wrap: None,
        refused: (stands && super::beside::Request::resource(spec, place, plan.styles).is_some())
            .then_some(super::beside::Refusal::Vertical),
        aside,
        object: Some(Arc::new(object)),
        lines: lines.into(),
        depth: depth.max(0.01),
    };
    // In a frame, as in a box, it keeps its share and its side alone.
    if let Some(asked) = alongside.filter(|_| in_text && fixed.is_none()) {
        let size = (slot_width, display.depth);
        match asked.granted(slot, size, floating.is_some()) {
            Ok(wrap) => display.wrap = Some(Arc::new(wrap)),
            Err(why) => display.refused = Some(why),
        }
        if let Some(wrap) = display.wrap.as_ref().filter(|_| floating.is_none()) {
            // It stands level with the line that follows.
            (style.before, style.after) = (0., wrap.gap);
        }
    }
    if let Some(alone) = alone {
        display.margin = margin::Margin::new(worker, &display, &legend, page.side_measure(), alone)?;
    }
    let mut whole = None;
    if display.margin.is_some() {
        // Both settings keep the size measured here.
    } else if let Some(rows) = rows {
        let words = divide::Words { legend, measured, kind, style: &style };
        display.divided = divide::Divided::new(plan, worker, rows, words, spec)?.map(Arc::new);
        if !in_text && let Some(table) = display.divided.take() {
            whole = Some(table);
        }
    } else if let Some(sizing) = sizing_plan {
        let shrink = still::Shrink::new(place, &plan.styles.settings["layout"]);
        display.picture_fit = sizing.retain(legend, &measured, worker, &display, shrink);
    } else if plate.is_some() {
        display.fit_plate(plan.doc, width, band, page.mirrored_flow);
    } else if fixed.is_some() && !across && (fits_page || plan.styles.settings["layout"]["fitFiguresToPage"] == true) {
        display.fit_picture_to_page(plan.doc, width, page.mirrored_flow, area.height - grid);
    }
    let item = Item {
        skip: 0.,
        id,
        role: if is_table { Role::Table } else { Role::Figure },
        anchor: Some(key.clone()),
        style: Arc::new(style),
        content: Content::Display(display),
    };
    Ok(whole.and_then(|table| table.stacked(&item)).unwrap_or_else(|| vec![item]))
}

/// The depth of an object in a box of a vertical frame when its lines run as
/// those of the text. 1.x sets it so, and never gives it less for the text
/// around it. Native makes it stand upright in the same room.
fn lying(
    plan: &Plan<'_>,
    worker: &mut Composer,
    id: BlockId,
    key: &Arc<str>,
    spec: &Value,
    measure: Measure<'_>,
    frame: &super::flow::fixed::Format,
) -> Result<f64> {
    let mut spec = spec.clone();
    if matches!(spec["placement"], Value::Object(_) | Value::Null) {
        spec["placement"]["rotate"] = "none".into();
    }
    let items = build(plan, worker, id, key, &spec, measure, Some(&frame.lying()))?;
    Ok(items.iter().map(|item| if let Content::Display(d) = &item.content { d.depth } else { 0. }).sum::<f64>().max(1.))
}

pub(super) fn translated(object: &Object, delta: Point) -> Object {
    match object {
        Object::Comic(c) => Object::Comic(c.translated(delta)),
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
                frame: table.frame.as_ref().map(|f| Arc::new(f.translated(delta))),
                cells,
                ..table.clone()
            })
        }
    }
}
