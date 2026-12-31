//! A sheet as a page: its size, the template with the design and the frames
//! of the text, and the pictures that it draws for itself.
use super::Notice;
use super::design::{self, Made, Picture};
use super::read::{PREFIX, is, list, mm, num, num_or, safe_id};
use super::shape::{self, Path};
use super::sheet::{Panel, Sheet};
use super::text::{self, Boxes, Lettering};
use super::{isbn, mirror};
use crate::{Document, Rect, media::ImageInfo};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use serde_json::{Value, json};
use std::collections::BTreeSet;

pub(super) struct Request<'a> {
    pub doc: &'a Document,
    pub sheet: &'a Sheet,
    pub design: &'a Value,
    pub inherited: bool,
    pub lettering: Lettering,
    pub isbn: Option<&'a str>,
    pub add_on: Option<&'a str>,
    /// Text over the barcode.
    pub work: Option<String>,
    pub barcode_box: Option<Rect>,
    pub vertical: bool,
    /// The page is laid out from the right.
    pub mirrored: bool,
}

#[derive(Default)]
pub(super) struct Page {
    pub page: Value,
    pub template: Value,
    /// Drawings and their declarations.
    pub pictures: Vec<(Value, String)>,
    /// Names of the frames.
    pub slots: Vec<String>,
    /// Text boxes of the shared design reserved for other sheets.
    pub elsewhere: BTreeSet<String>,
    pub notices: Vec<Notice>,
}

impl Page {
    fn picture(&mut self, id: &str, (width, height): (f64, f64), svg: String) {
        let px = |mm: f64| mm / 25.4 * 96.;
        let spec = json!({"id": id, "typeId": "figure", "kind": "svg",
            "svg": {"fileId": format!("{id}.svg"), "width": px(width), "height": px(height)}});
        self.pictures.push((spec, svg));
    }

    fn note(&mut self, kind: &'static str, data: Value) {
        self.notices.push(Notice::new(kind, data));
    }
}

/// A bitmap of the book for a drawing. Only formats that every reader of
/// SVG takes.
fn picture(doc: &Document, id: &str) -> Option<Picture> {
    let resource = doc.resource(id)?;
    let bytes = doc.file(resource.file()?).ok()?;
    let kind = if bytes.starts_with(b"\x89PNG") {
        "png"
    } else if bytes.starts_with(b"\xff\xd8\xff") {
        "jpeg"
    } else {
        return None;
    };
    let (width, height) = ImageInfo::read(&bytes)?.pixels?;
    let href = format!("data:image/{kind};base64,{}", STANDARD.encode(&bytes));
    (width > 0 && height > 0).then(|| Picture { href, size: (width.into(), height.into()) })
}

pub(super) fn make(request: &Request<'_>) -> Page {
    let Request { doc, sheet, design, .. } = *request;
    let mut out = Page::default();
    let pictures = |id: &str| picture(doc, id);
    let spine = &request.lettering;
    let filled = sheet.zones.iter().filter(|zone| Panel::FILLED.contains(&zone.panel));
    let mut frames: Vec<Value> = filled
        .filter_map(|zone| {
            let align = &design["verticalAlign"][zone.panel.name()];
            text::frame(zone, sheet, spine, align, request.vertical, request.barcode_box)
        })
        .collect();
    let mut boxes = Boxes::read(design, sheet, request.inherited.then_some(&mut out.elsewhere));
    frames.extend(boxes.frames(sheet));
    out.notices.append(&mut boxes.notices);
    if let Some(area) = request.barcode_box {
        let items = text::clutter(sheet, design, &boxes, area);
        if !items.is_empty() {
            out.note("coverBarcodeZoneBusy", json!({ "items": items }));
        }
    }
    out.slots = frames.iter().filter_map(|frame| frame["name"].as_str().map(str::to_owned)).collect();
    if request.mirrored {
        frames = frames.into_iter().map(text::mirrored).collect();
    }
    let trim = sheet.trim;
    let folds = sheet.lines.iter().map(|line| line.0 - trim.x).filter(|x| *x > 0.01 && *x < trim.width - 0.01);
    let folds: Vec<_> = folds.map(mm).collect();
    let mut marks = json!({"enabled": true, "bleed": mm(sheet.bleed)});
    if !folds.is_empty() {
        marks["foldMarks"] = folds.into();
    }
    out.page = json!({"sizePreset": "custom", "width": mm(trim.width), "height": mm(trim.height),
        "margins": {"top": mm(0.), "bottom": mm(0.), "left": mm(0.), "right": mm(0.)}, "cutLines": marks});
    // The mirror goes over the design as it is and under the text.
    let mut folded = None;
    if let Some(margin) = design["mirrorMargin"].as_f64()
        && mirror::fold(sheet, margin, "", "").is_some()
    {
        let under = design::folded(sheet, design, &pictures);
        if !under.missing.is_empty() {
            // It would leave a hole, so the design reaches the edge.
            let mut seen = BTreeSet::new();
            let missing: Vec<_> = under.missing.iter().filter(|id| seen.insert(*id)).collect();
            out.note("coverMirrorSkipped", json!({ "resources": missing }));
        } else if !under.content.is_empty() {
            folded = mirror::fold(sheet, margin, &under.content, &under.defs);
        }
    }
    if folded.as_ref().is_some_and(|mirror| mirror.capped) {
        out.note("coverMirrorCapped", json!({}));
    }
    let made = own_pictures(sheet, design, &pictures, &mut out);
    let mut elements = design::under(sheet, design, folded.is_some(), &made);
    if let Some(mirror) = folded {
        let id = format!("{PREFIX}-mirror");
        out.picture(&id, (sheet.width, sheet.height), mirror.svg);
        elements.push(json!({"kind": "image", "id": "cover-mirror", "resourceId": id, "decorative": true,
            "fit": "contain", "placement": design::on_sheet(sheet.whole())}));
        let own = list(&design["elements"]).iter().filter(|el| el["bleed"] == "own");
        elements.extend(own.filter_map(|el| design::drawing(sheet, el, "cover-el", false, &made)));
    }
    elements.extend(design::over(sheet, design, &made));
    if let Some(isbn) = request.isbn {
        elements.extend(barcode(request, isbn, &mut out));
    }
    elements.extend(design::finishes(sheet, design, |id| Some(doc.resource(id)?.metadata())));
    out.template = json!({"id": PREFIX, "area": "trim", "frames": frames, "header": false, "footer": false});
    if !elements.is_empty() {
        out.template["decoration"] = json!({ "elements": elements });
    }
    out
}

/// The shapes with effects and the pictures cut to an outline.
fn own_pictures(sheet: &Sheet, design: &Value, pictures: &design::Pictures<'_>, out: &mut Page) -> Made {
    let mut made = Made::default();
    let place = |el| design::place(sheet, el).filter(|r| r.width > 0. && r.height > 0.);
    for el in design::moving(design).filter(|el| el["kind"] != "image" && shape::needs_art(el)) {
        let Some((rect, path)) = place(el).and_then(|rect| Some((rect, Path::of(el, rect)?))) else { continue };
        let drawn = shape::art(rect, &path, el, &format!("a-{}", safe_id(&el["id"])));
        let size = (drawn.bounds.width, drawn.bounds.height);
        out.picture(&design::art_id(&el["id"]), size, drawn.svg());
        made.art.insert(el["id"].as_str().unwrap_or_default().to_owned(), drawn.bounds);
    }
    let mut skipped = Vec::new();
    for el in design::moving(design).filter(|el| el["kind"] == "image" && is(&el["clip"])) {
        let Some(id) = el["resourceId"].as_str().filter(|id| !id.is_empty()) else { continue };
        let Some(rect) = place(el) else { continue };
        if let Some(picture) = pictures(id) {
            let svg = design::cut(rect, &el["clip"], &picture);
            out.picture(&design::cut_id(&el["id"]), (rect.width, rect.height), svg);
            made.cut.insert(el["id"].as_str().unwrap_or_default().to_owned());
        } else if !skipped.contains(&id) {
            skipped.push(id);
        }
    }
    if !skipped.is_empty() {
        out.note("coverClipSkipped", json!({ "resources": skipped }));
    }
    made
}

/// The barcode, by default in the corner of the back cover by the spine and
/// the foot, or in the box of the printer.
fn barcode(request: &Request<'_>, number: &str, out: &mut Page) -> Vec<Value> {
    let (sheet, design) = (request.sheet, request.design);
    let Some(back) = sheet.zone(Panel::Back) else { return Vec::new() };
    let asked = num_or(&design["barcodeMagnification"], 1.);
    if asked < 0.8 {
        out.note("coverBarcodeSize", json!({ "asked": asked }));
    }
    let Some(code) = isbn::barcode(number, request.add_on, asked) else {
        out.note("coverIsbnInvalid", json!({ "isbn": number }));
        return Vec::new();
    };
    let (width, height) = (code.width, code.height);
    let id = format!("{PREFIX}-isbn");
    out.picture(&id, (width, height), code.svg);
    if let Some((spec, _)) = out.pictures.last_mut() {
        spec["altText"] = format!("ISBN {number}").into();
    }
    let spec = &design["barcode"];
    let (x, y) = if let Some(area) = request.barcode_box.filter(|_| !is(spec)) {
        (area.x + (area.width - width) / 2., area.y + (area.height - height) / 2.)
    } else {
        let zone = spec["zone"].as_str().and_then(|name| sheet.standing(name)).unwrap_or(back);
        let edge = spec["edge"].as_str().filter(|edge| text::EDGES.contains(edge)).unwrap_or("bottom-right");
        let s = zone.safe;
        let (at, pin) = text::anchor(edge, s);
        let (x, y) = (at.x - width * pin.x + num(&spec["x"]), at.y - height * pin.y + num(&spec["y"]));
        let inside =
            x >= s.x - 0.01 && y >= s.y - 0.01 && x + width <= s.right() + 0.01 && y + height <= s.bottom() + 0.01;
        if !inside {
            out.note("coverBarcodeOutside", json!({"zone": zone.panel.name()}));
        }
        (x, y)
    };
    let place = |y: f64, height: f64| {
        json!({"anchor": {"to": "page", "edge": "top-left"},
            "offset": {"x": mm(x - sheet.trim.x), "y": mm(y - sheet.trim.y)},
            "size": {"width": mm(width), "height": mm(height)}})
    };
    let mut elements = vec![json!({"kind": "image", "id": "cover-isbn", "resourceId": id, "decorative": true,
        "over": true, "placement": place(y, height)})];
    if let Some(work) = &request.work {
        elements.push(json!({"kind": "text", "id": "cover-isbn-work", "over": true,
            "content": text::without_fields(work), "fontSize": {"value": 6.5, "unit": "pt"},
            "color": {"hex": "#000000", "model": "hex"}, "align": "center", "verticalAlign": "bottom",
            "placement": place(y - 3.5, 3.5)}));
    }
    elements
}
