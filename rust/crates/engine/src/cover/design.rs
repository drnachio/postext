//! The design of a sheet as the decoration of its page template: grounds,
//! pictures and shapes placed by panel, the logos and the finishes over the
//! text, and the same drawing in SVG for the mirror bleed.
use super::read::{PREFIX, faded, hex, is, list, mm, n3, num, num_or, safe_id};
use super::shape::{self, Path};
use super::sheet::{Panel, Sheet};
use crate::{Point, Rect};
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write;

/// A bitmap of the book as a data address, and its size in pixels.
pub(super) struct Picture {
    pub href: String,
    pub size: (f64, f64),
}

pub(super) type Pictures<'a> = dyn Fn(&str) -> Option<Picture> + 'a;

/// The place of an element on a sheet, in millimetres from its corner. A
/// sheet without its panel, and without the board beside it, has none.
pub(super) fn place(sheet: &Sheet, el: &Value) -> Option<Rect> {
    let panel = sheet.standing(el["zone"].as_str()?)?.rect;
    let own = Rect::new(num(&el["x"]), num(&el["y"]), num(&el["width"]).max(0.), num(&el["height"]).max(0.));
    let picture = el["kind"] == "image";
    let (width, height) = (num(&el["basis"]["width"]), num(&el["basis"]["height"]));
    let end = el["to"]["zone"].as_str().filter(|_| !picture).and_then(|name| sheet.standing(name));
    if let Some(end) = end {
        // Across panels, each edge goes with its own.
        let sx = if width > 0. { panel.width / width } else { 1. };
        let sy = if height > 0. { panel.height / height } else { 1. };
        let to = &el["to"];
        let ex = Some(num(&to["basis"])).filter(|n| *n > 0.).map_or(1., |basis| end.rect.width / basis);
        let left = panel.x + own.x * sx;
        let right = end.rect.x + num(&to["x"]) * ex;
        return Some(Rect::new(left, panel.y + own.y * sy, (right - left).max(0.), own.height * sy));
    }
    let same = (width - panel.width).abs() < 0.01 && (height - panel.height).abs() < 0.01;
    if width <= 0. || height <= 0. || same {
        return Some(own.translate(panel.origin()));
    }
    let (sx, sy) = (panel.width / width, panel.height / height);
    if picture {
        // A picture keeps its proportions, and its centre goes with the panel.
        let k = sx.min(sy);
        let (cx, cy) = ((own.x + own.width / 2.) * sx, (own.y + own.height / 2.) * sy);
        let (w, h) = (own.width * k, own.height * k);
        return Some(Rect::new(panel.x + cx - w / 2., panel.y + cy - h / 2., w, h));
    }
    Some(Rect::new(panel.x + own.x * sx, panel.y + own.y * sy, own.width * sx, own.height * sy))
}

/// Its place, when it has an area.
fn visible(sheet: &Sheet, el: &Value) -> Option<Rect> {
    place(sheet, el).filter(|r| r.width > 0. && r.height > 0.)
}

/// The titles of a collection from one place to another, counted from 1.
pub(super) fn titles(
    collection: &Value,
    first: Option<f64>,
    last: Option<f64>,
) -> impl Iterator<Item = (usize, &Value)> {
    let all = list(&collection["catalogue"]);
    let from = first.filter(|n| n.is_finite()).map_or(1, |n| n.floor().max(1.) as usize);
    let to = last.filter(|n| n.is_finite()).map_or(all.len(), |n| n.floor().max(0.) as usize);
    all.iter().enumerate().map(|(i, title)| (i + 1, title)).filter(move |(at, _)| (from..=to).contains(at))
}

/// A catalogue as the pictures of its titles on a grid.
fn grid(el: &Value, collection: &Value) -> Vec<Value> {
    let titles: Vec<_> = titles(collection, el["first"].as_f64(), el["last"].as_f64()).collect();
    let count = titles.len();
    if count == 0 {
        return Vec::new();
    }
    let columns = num_or(&el["columns"], count as f64).floor().clamp(1., count as f64) as usize;
    let rows = count.div_ceil(columns);
    let gap = num_or(&el["gap"], 3.).max(0.);
    let w = (num(&el["width"]) - gap * (columns - 1) as f64) / columns as f64;
    let h = (num(&el["height"]) - gap * (rows - 1) as f64) / rows as f64;
    if !(w > 0. && h > 0.) {
        return Vec::new();
    }
    let id = el["id"].as_str().unwrap_or_default();
    let mut out = Vec::new();
    for (i, (_, title)) in titles.into_iter().enumerate() {
        let mut cell = Map::new();
        cell.insert("zone".into(), el["zone"].clone());
        cell.insert("x".into(), (num(&el["x"]) + (i % columns) as f64 * (w + gap)).into());
        cell.insert("y".into(), (num(&el["y"]) + (i / columns) as f64 * (h + gap)).into());
        cell.insert("width".into(), w.into());
        cell.insert("height".into(), h.into());
        for key in ["basis", "bleed"] {
            if is(&el[key]) {
                cell.insert(key.into(), el[key].clone());
            }
        }
        let with = |name: String, kind: &str, extra: &[(&str, &Value)]| {
            let mut item = cell.clone();
            item.insert("id".into(), name.into());
            item.insert("kind".into(), kind.into());
            for (key, value) in extra.iter().filter(|(_, value)| !value.is_null()) {
                item.insert((*key).into(), (*value).clone());
            }
            Value::Object(item)
        };
        if is(&title["resource"]) {
            let cover = Value::from("cover");
            let fit = if el["fit"].is_null() { &cover } else { &el["fit"] };
            let extra = [("resourceId", &title["resource"]), ("fit", fit), ("opacity", &el["opacity"])];
            out.push(with(format!("{id}-{}", i + 1), "image", &extra));
        }
        let volume = &collection["volume"];
        if is(&el["stroke"]) && !volume.is_null() && title["id"] == *volume {
            let extra = [("stroke", &el["stroke"]), ("radius", &el["radius"])];
            out.push(with(format!("{id}-{}-mark", i + 1), "box", &extra));
        }
    }
    out
}

/// A design with its catalogues as pictures.
pub(super) fn with_catalogue(mut design: Value, collection: &Value) -> Value {
    for key in ["elements", "effects"] {
        if let Some(items) = design.get_mut(key).and_then(Value::as_array_mut) {
            *items = std::mem::take(items)
                .into_iter()
                .flat_map(|el| if el["kind"] == "catalogue" { grid(&el, collection) } else { vec![el] })
                .collect();
        }
    }
    design
}

/// The elements under the text and then those over it.
pub(super) fn moving(design: &Value) -> impl Iterator<Item = &Value> {
    list(&design["elements"]).iter().chain(list(&design["effects"]))
}

/// A panel run out into the bleed at the edges of the sheet.
fn to_bleed(r: Rect, sheet: &Sheet) -> Rect {
    let t = sheet.trim;
    let x = if r.x <= t.x + 0.01 { 0. } else { r.x };
    let y = if r.y <= t.y + 0.01 { 0. } else { r.y };
    let right = if r.x + r.width >= t.x + t.width - 0.01 { sheet.width } else { r.x + r.width };
    let bottom = if r.y + r.height >= t.y + t.height - 0.01 { sheet.height } else { r.y + r.height };
    Rect::new(x, y, right - x, bottom - y)
}

/// The part of a sheet that the picture of the cover fills.
fn picture_area(sheet: &Sheet, image: &Value) -> Rect {
    let front = sheet.zone(Panel::Front).filter(|_| image["area"] == "front");
    front.map_or(sheet.whole(), |zone| to_bleed(zone.rect, sheet))
}

pub(super) fn on_sheet(r: Rect) -> Value {
    json!({"anchor": {"to": "bleed", "edge": "top-left"}, "offset": {"x": mm(r.x), "y": mm(r.y)},
        "size": {"width": mm(r.width), "height": mm(r.height)}})
}

/// Pictures that the cover makes of itself, by the element that they draw.
#[derive(Default)]
pub(super) struct Made {
    /// The place of a shape with its shadow.
    pub art: BTreeMap<String, Rect>,
    /// Pictures cut to an outline.
    pub cut: BTreeSet<String>,
}

pub(super) fn art_id(id: &Value) -> String {
    format!("{PREFIX}-art-{}", safe_id(id))
}

pub(super) fn cut_id(id: &Value) -> String {
    format!("{PREFIX}-clip-{}", safe_id(id))
}

fn key(el: &Value) -> &str {
    el["id"].as_str().unwrap_or_default()
}

/// An element of the page template, over the text or under it.
pub(super) fn drawing(sheet: &Sheet, el: &Value, prefix: &str, over: bool, made: &Made) -> Option<Value> {
    let rect = visible(sheet, el)?;
    let id = format!("{prefix}-{}", safe_id(&el["id"]));
    let mut out = if el["kind"] == "image" && is(&el["resourceId"]) {
        let resource = if made.cut.contains(key(el)) { cut_id(&el["id"]).into() } else { el["resourceId"].clone() };
        let fit = if el["fit"].is_null() { "contain".into() } else { el["fit"].clone() };
        json!({"kind": "image", "id": id, "resourceId": resource, "decorative": true, "fit": fit,
            "placement": on_sheet(rect)})
    } else if let Some(drawn) = made.art.get(key(el)) {
        json!({"kind": "image", "id": id, "resourceId": art_id(&el["id"]), "decorative": true, "fit": "contain",
            "placement": on_sheet(*drawn)})
    } else if plain(el) {
        json!({"kind": "box", "id": id, "placement": on_sheet(rect),
            "style": {"backgroundColor": faded(&el["color"], &el["opacity"])}})
    } else {
        let path = Path::of(el, rect)?;
        let filled = path.closed() && is(&el["color"]);
        let stroke = &el["stroke"];
        let width = num(&stroke["width"]);
        if !filled && width <= 0. {
            return None;
        }
        let mut out = shaped(&id, &path.data(|p| p));
        if filled {
            out["fill"] = faded(&el["color"], &el["opacity"]);
        }
        if width > 0. {
            out["stroke"] = faded(&stroke["color"], &el["opacity"]);
            out["width"] = mm(width);
        }
        out["placement"] = on_sheet(rect);
        out
    };
    if over {
        out["over"] = true.into();
    }
    Some(out)
}

/// A box that is only a colour.
fn plain(el: &Value) -> bool {
    el["kind"] == "box" && is(&el["color"]) && !is(&el["radius"]) && !is(&el["stroke"])
}

fn shaped(id: &str, d: &str) -> Value {
    json!({"kind": "path", "id": id, "d": d, "viewBox": [1, 1], "preserveAspectRatio": "none"})
}

/// Under the text: the ground, the picture, the grounds of the panels and
/// the elements. With a mirror, those that keep their bleed go over it.
pub(super) fn under(sheet: &Sheet, design: &Value, mirrored: bool, made: &Made) -> Vec<Value> {
    let mut out = Vec::new();
    let ground = |id: String, area, color: &Value| json!({"kind": "box", "id": id, "placement": on_sheet(area), "style": {"backgroundColor": color}});
    if is(&design["background"]) {
        out.push(ground("cover-ground".into(), sheet.whole(), &design["background"]));
    }
    let image = &design["image"];
    if is(&image["resourceId"]) {
        let mut element = json!({"kind": "image", "id": "cover-image", "resourceId": image["resourceId"],
            "decorative": true, "fit": "cover", "placement": on_sheet(picture_area(sheet, image))});
        if is(&image["focus"]) {
            element["focus"] = image["focus"].clone();
        }
        out.push(element);
    }
    for zone in &sheet.zones {
        let color = &design["zones"][zone.panel.name()];
        if is(color) {
            out.push(ground(format!("cover-zone-{}", zone.panel.name()), to_bleed(zone.rect, sheet), color));
        }
    }
    let elements = list(&design["elements"]).iter().filter(|el| !mirrored || el["bleed"] != "own");
    out.extend(elements.filter_map(|el| drawing(sheet, el, "cover-el", false, made)));
    out
}

/// Over the text: the effects and the logos.
pub(super) fn over(sheet: &Sheet, design: &Value, made: &Made) -> Vec<Value> {
    let effects = list(&design["effects"]).iter().filter_map(|el| drawing(sheet, el, "cover-fx", true, made));
    let bare = Made::default();
    let logos = list(&design["logos"]).iter().filter_map(|el| drawing(sheet, el, "cover-logo", true, &bare));
    effects.chain(logos).collect()
}

/// A picture that fills an area around a point of itself.
fn filling(area: Rect, (w, h): (f64, f64), focus: &Value) -> Rect {
    let s = (area.width / w).max(area.height / h);
    let (dw, dh) = (w * s, h * s);
    let at = |from: f64, length: f64, drawn: f64, focus: &Value| {
        (from + length / 2. - num_or(focus, 0.5) * drawn).max(from + length - drawn).min(from)
    };
    Rect::new(at(area.x, area.width, dw, &focus["x"]), at(area.y, area.height, dh, &focus["y"]), dw, dh)
}

/// A picture that fits in an area.
fn fitting(r: Rect, (w, h): (f64, f64)) -> Rect {
    let aspect = w / h;
    if !(aspect > 0. && aspect.is_finite()) {
        return r;
    }
    if r.width / r.height > aspect {
        let width = r.height * aspect;
        return Rect::new(r.x + (r.width - width) / 2., r.y, width, r.height);
    }
    let height = r.width / aspect;
    Rect::new(r.x, r.y + (r.height - height) / 2., r.width, height)
}

fn image(picture: &Picture, r: Rect) -> String {
    let (x, y, w, h) = (n3(r.x), n3(r.y), n3(r.width), n3(r.height));
    format!("<image href=\"{}\" x=\"{x}\" y=\"{y}\" width=\"{w}\" height=\"{h}\"/>", picture.href)
}

/// What the clip path of an outline draws in a box.
fn outline(r: Rect, outline: &Value) -> String {
    let (x, y, w, h) = (n3(r.x), n3(r.y), n3(r.width), n3(r.height));
    format!("<path transform=\"matrix({w} 0 0 {h} {x} {y})\" d=\"{}\"/>", shape::outline_data(outline))
}

/// A picture cut to an outline.
pub(super) fn cut(rect: Rect, clip: &Value, picture: &Picture) -> String {
    let area = Rect::new(0., 0., rect.width, rect.height);
    let (w, h) = (n3(rect.width), n3(rect.height));
    format!(
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}mm\" height=\"{h}mm\" viewBox=\"0 0 {w} {h}\">\
         <defs><clipPath id=\"shape\" clipPathUnits=\"userSpaceOnUse\">{}</clipPath></defs>\
         <g clip-path=\"url(#shape)\">{}</g></svg>",
        outline(area, clip),
        image(picture, filling(area, picture.size, &Value::Null))
    )
}

/// What a mirror folds out.
#[derive(Default)]
pub(super) struct Folded {
    pub content: String,
    pub defs: String,
    /// Pictures that cannot be read.
    pub missing: Vec<String>,
}

/// The design under the text as one drawing.
pub(super) fn folded(sheet: &Sheet, design: &Value, pictures: &Pictures<'_>) -> Folded {
    let mut out = Folded::default();
    let mut clips = 0;
    let mut clip = |defs: &mut String, inside: &str| {
        let id = format!("mc{clips}");
        clips += 1;
        _ = write!(defs, "<clipPath id=\"{id}\" clipPathUnits=\"userSpaceOnUse\">{inside}</clipPath>");
        id
    };
    if is(&design["background"]) {
        out.content += &shape::ground(sheet.whole(), &design["background"], 1.);
    }
    if let Some(id) = design["image"]["resourceId"].as_str().filter(|id| !id.is_empty()) {
        if let Some(picture) = pictures(id) {
            let area = picture_area(sheet, &design["image"]);
            let name = clip(&mut out.defs, &shape::rect(area, ""));
            let drawn = image(&picture, filling(area, picture.size, &design["image"]["focus"]));
            _ = write!(out.content, "<g clip-path=\"url(#{name})\">{drawn}</g>");
        } else {
            out.missing.push(id.to_owned());
        }
    }
    for zone in &sheet.zones {
        let color = &design["zones"][zone.panel.name()];
        if is(color) {
            out.content += &shape::ground(to_bleed(zone.rect, sheet), color, 1.);
        }
    }
    for el in list(&design["elements"]).iter().filter(|el| el["bleed"] != "own") {
        let Some(r) = visible(sheet, el) else { continue };
        if el["kind"] != "image" {
            if plain(el) && !shape::needs_art(el) {
                out.content += &shape::ground(r, &el["color"], num_or(&el["opacity"], 1.));
            } else if let Some(path) = Path::of(el, r) {
                let drawn = shape::art(r, &path, el, &format!("m-{}", safe_id(&el["id"])));
                out.content += &drawn.content;
                out.defs += &drawn.defs;
            }
            continue;
        }
        let Some(id) = el["resourceId"].as_str().filter(|id| !id.is_empty()) else { continue };
        let Some(picture) = pictures(id) else {
            out.missing.push(id.to_owned());
            continue;
        };
        if is(&el["clip"]) {
            let name = clip(&mut out.defs, &outline(r, &el["clip"]));
            let drawn = image(&picture, filling(r, picture.size, &Value::Null));
            _ = write!(out.content, "<g clip-path=\"url(#{name})\">{drawn}</g>");
        } else {
            out.content += &image(&picture, fitting(r, picture.size));
        }
    }
    out
}

/// The outline of a picture in fractions of it, from its contour or from
/// the rows of its opaque part.
fn contour(resource: &Value) -> Option<Vec<Point>> {
    let points = list(&resource["contour"]["points"]);
    if points.len() >= 3 && points.iter().all(|p| p["x"].is_number() && p["y"].is_number()) {
        return Some(points.iter().map(|p| Point::new(num(&p["x"]), num(&p["y"]))).collect());
    }
    let traced = &resource["contour"]["traced"];
    let rows = traced["rows"].as_u64().filter(|rows| *rows > 0)? as f64;
    let (mut left, mut right) = (Vec::new(), Vec::new());
    for (i, span) in list(&traced["spans"]).as_chunks::<2>().0.iter().enumerate() {
        let (from, to) = (num(&span[0]), num(&span[1]));
        if from < 0. || to < 0. {
            continue;
        }
        for y in [i as f64 / rows, (i + 1) as f64 / rows] {
            left.push(Point::new(from, y));
            right.push(Point::new(to, y));
        }
    }
    left.extend(right.into_iter().rev());
    (left.len() >= 4).then_some(left)
}

/// The ink of a varnish or a foil at its full tint, over the colours.
fn finish_ink(finish: &Value, process: &str) -> Value {
    let default = if process == "foil" {
        json!({"hex": "#b8962e", "model": "spot", "spot": {"name": "Gold foil", "cmyk": {"c": 0, "m": 20, "y": 60, "k": 25}}})
    } else {
        json!({"hex": "#f4f4ee", "model": "spot", "spot": {"name": "Varnish", "cmyk": {"c": 0, "m": 0, "y": 10, "k": 0}}})
    };
    let own = &finish["ink"];
    let named = own["model"] == "spot" && own["spot"]["name"].as_str().is_some_and(|name| !name.trim().is_empty());
    let mut ink = if named { own.clone() } else { default.clone() };
    ink["hex"] = hex(&ink, &hex(&default, "#000000"))[..7].into();
    let spot = &mut ink["spot"];
    spot["tint"] = 100.into();
    spot["overprint"] = true.into();
    spot["finish"] = json!({"kind": process});
    if is(&finish["sheen"]) {
        spot["finish"]["sheen"] = finish["sheen"].clone();
    }
    ink
}

fn finish(spec: &Value, rect: Rect, d: Option<&str>) -> Value {
    let id = format!("cover-finish-{}", safe_id(&spec["id"]));
    let process = spec["process"].as_str().unwrap_or_default();
    if matches!(process, "emboss" | "deboss") {
        let mut out = json!({"kind": "cut", "id": id, "process": process, "placement": on_sheet(rect)});
        if let Some(d) = d {
            out["d"] = d.into();
            out["viewBox"] = json!([1, 1]);
            out["preserveAspectRatio"] = "none".into();
        }
        return out;
    }
    let ink = finish_ink(spec, process);
    let mut out = match d {
        Some(d) => shaped(&id, d),
        None => json!({"kind": "box", "id": id, "style": {"backgroundColor": ink}}),
    };
    if d.is_some() {
        out["fill"] = ink;
    }
    out["over"] = true.into();
    out["placement"] = on_sheet(rect);
    out
}

/// The varnishes, foils and reliefs, with the shape of a box, of an outline
/// or of an element.
pub(super) fn finishes<'a>(sheet: &Sheet, design: &Value, resource: impl Fn(&str) -> Option<&'a Value>) -> Vec<Value> {
    let mut out = Vec::new();
    for spec in list(&design["finishes"]) {
        let shape = &spec["shape"];
        if !matches!(spec["process"].as_str(), Some("varnish" | "foil" | "emboss" | "deboss")) || !is(shape) {
            continue;
        }
        if shape.get("outline").is_some() {
            let d = shape::outline_data(&shape["outline"]);
            if let Some(rect) = visible(sheet, &shape["box"]).filter(|_| !d.is_empty()) {
                out.push(finish(spec, rect, Some(&d)));
            }
            continue;
        }
        if shape.get("box").is_some() {
            out.extend(visible(sheet, &shape["box"]).map(|rect| finish(spec, rect, None)));
            continue;
        }
        let mut all = moving(design).chain(list(&design["logos"]));
        let Some(target) = all.find(|el| el["id"] == shape["element"]) else { continue };
        let Some(rect) = visible(sheet, target) else { continue };
        let own = if target["kind"] == "image" {
            shape::outline_data(&target["clip"])
        } else {
            Path::of(target, rect).map(|path| path.data(|p| p)).unwrap_or_default()
        };
        if !own.is_empty() {
            out.push(finish(spec, rect, Some(&own)));
            continue;
        }
        let picture = target["resourceId"].as_str().filter(|_| target["kind"] == "image").and_then(&resource);
        let Some((picture, points)) = picture.and_then(|p| Some((p, contour(p)?))) else {
            out.push(finish(spec, rect, None));
            continue;
        };
        // Over the picture as it fits in its box.
        let size = if picture["bitmap"].is_object() { &picture["bitmap"] } else { &picture["svg"] };
        let drawn = fitting(rect, (num(&size["width"]), num(&size["height"])));
        let points: Vec<_> = points.iter().map(|p| json!({"x": p.x, "y": p.y})).collect();
        out.push(finish(spec, drawn, Some(&shape::outline_data(&json!([points])))));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cover::sheet::{SheetForm, Zone};

    fn sheet() -> Sheet {
        let zone = |panel, x, width| {
            let rect = Rect::new(x, 3., width, 200.);
            Zone { panel, rect, safe: rect.expand(-5.) }
        };
        Sheet {
            form: SheetForm::Softcover,
            width: 316.,
            height: 206.,
            trim: Rect::new(3., 3., 310., 200.),
            bleed: 3.,
            zones: vec![zone(Panel::Back, 3., 150.), zone(Panel::Spine, 153., 10.), zone(Panel::Front, 163., 150.)],
            lines: Vec::new(),
            spine: 10.,
        }
    }

    #[test]
    fn an_element_goes_with_its_panel() {
        let at = |el: Value| place(&sheet(), &el);
        let basis = json!({"width": 75, "height": 200});
        let el = json!({"kind": "box", "zone": "front", "x": 10, "y": 10, "width": 20, "height": 20, "basis": basis});
        assert_eq!(at(el.clone()), Some(Rect::new(183., 13., 40., 20.)));
        let mut picture = el.clone();
        picture["kind"] = "image".into();
        assert_eq!(at(picture), Some(Rect::new(193., 13., 20., 20.)));
        let mut across = el;
        across["zone"] = "flapBack".into();
        across["to"] = json!({"zone": "front", "x": 5});
        assert_eq!(at(across), Some(Rect::new(23., 13., 145., 20.)));
        assert_eq!(at(json!({"zone": "flyleaf"})), None);
    }

    #[test]
    fn a_catalogue_is_a_grid_that_marks_its_volume() {
        let collection = json!({"volume": "b", "catalogue": [{"id": "a", "resource": "x"}, {"id": "b", "resource": "y"}, {"id": "c"}]});
        let el = json!({"id": "g", "kind": "catalogue", "zone": "back", "width": 103, "height": 53, "columns": 2,
            "stroke": {"width": 1}});
        let design = with_catalogue(json!({"elements": [el]}), &collection);
        let ids: Vec<_> =
            list(&design["elements"]).iter().map(|el| (key(el), num(&el["x"]), num(&el["width"]))).collect();
        assert_eq!(ids, [("g-1", 0., 50.), ("g-2", 53., 50.), ("g-2-mark", 53., 50.)]);
        assert_eq!(titles(&collection, Some(2.), Some(9.)).map(|(at, _)| at).collect::<Vec<_>>(), [2, 3]);
    }

    #[test]
    fn a_finish_takes_the_shape_of_its_element() {
        let design = json!({
            "elements": [{"id": "p", "kind": "image", "resourceId": "r", "zone": "front", "width": 100, "height": 50}],
            "finishes": [{"id": "f\"", "process": "foil", "shape": {"element": "p"}},
                {"id": "e", "process": "emboss", "shape": {"box": {"zone": "front", "width": 5, "height": 5}}},
                {"id": "no", "process": "glitter", "shape": {"element": "p"}}],
        });
        let resource = json!({"bitmap": {"width": 10, "height": 10}, "contour": {"points": [{"x": 0, "y": 0}, {"x": 1, "y": 0}, {"x": 0, "y": 1}]}});
        let out = finishes(&sheet(), &design, |_| Some(&resource));
        assert_eq!(out.len(), 2);
        assert_eq!((&out[0]["d"], &out[0]["id"]), (&json!("M 0 0 L 1 0 L 0 1 Z"), &json!("cover-finish-f-")));
        assert_eq!(out[0]["placement"]["offset"]["x"]["value"], 188);
        assert_eq!((&out[1]["kind"], &out[1]["process"]), (&json!("cut"), &json!("emboss")));
    }
}
