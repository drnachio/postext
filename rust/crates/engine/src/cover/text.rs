//! The text of a cover: a frame of the page template for each panel and
//! text box, and the Markdown that fills them. A front or a spine left
//! empty takes the title, subtitle and author of the book.
use super::Notice;
use super::design::titles;
use super::read::{PREFIX, is, is_safe_id, list, mm, num, number, round};
use super::sheet::{Panel, Sheet, Zone};
use crate::numerals::format_numeral;
use crate::{Point, Rect};
use serde_json::{Value, json};
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

fn offset(x: f64, y: f64) -> Value {
    json!({"x": mm(x), "y": mm(y)})
}

/// The spine lettering of a version over that of the language.
pub(super) struct Lettering {
    pub rising: bool,
    pub least: f64,
}

/// The frame of a panel. A spine too thin for text has none.
pub(super) fn frame(
    zone: &Zone,
    sheet: &Sheet,
    spine: &Lettering,
    align: &Value,
    vertical: bool,
    barcode: Option<Rect>,
) -> Option<Value> {
    let s = zone.safe;
    let mut width = s.width;
    let mut height = s.height;
    let mut at = s.origin();
    let turned = zone.panel == Panel::Spine && !vertical;
    if zone.panel == Panel::Spine && zone.rect.width < spine.least {
        return None;
    }
    if turned {
        // It is laid out along the spine and turned round its centre.
        (width, height) = (height, width);
        at = Point::new(at.x + s.width / 2. - width / 2., at.y + s.height / 2. - height / 2.);
    }
    if let Some(barcode) = barcode.filter(|r| zone.panel == Panel::Back && meets(s, *r)) {
        height = (barcode.y - s.y).max(0.);
    }
    let mut out = json!({"name": zone.panel.name(), "width": mm(width), "height": mm(height),
        "placement": {"anchor": {"to": "container", "edge": "top-left"}, "offset": offset(at.x - sheet.trim.x, at.y - sheet.trim.y)},
        "optional": true});
    if vertical {
        out["writingMode"] = "vertical-rl".into();
    }
    if turned {
        out["rotate"] = (if spine.rising { -90 } else { 90 }).into();
        out["verticalAlign"] = "middle".into();
    } else if zone.panel != Panel::Spine && (align == "middle" || align == "bottom") {
        out["verticalAlign"] = align.clone();
    }
    Some(out)
}

pub(super) fn meets(a: Rect, b: Rect) -> bool {
    a.x < b.x + b.width - 0.01
        && b.x < a.x + a.width - 0.01
        && a.y < b.y + b.height - 0.01
        && b.y < a.y + a.height - 0.01
}

pub(super) const EDGES: [&str; 9] =
    ["top-left", "top", "top-right", "left", "center", "right", "bottom-left", "bottom", "bottom-right"];
const BESIDE: [&str; 4] = ["right-of", "left-of", "below", "above"];

/// The point of a box that an edge names, and the share of what hangs from
/// it that lies before that point.
pub(super) fn anchor(edge: &str, r: Rect) -> (Point, Point) {
    let half = |edge: &str| {
        let side = |first, last| {
            if first {
                0.
            } else if last {
                1.
            } else {
                0.5
            }
        };
        let across = side(edge.ends_with("left"), edge.ends_with("right"));
        Point::new(across, side(edge.starts_with("top"), edge.starts_with("bottom")))
    };
    let (share, pin) = match edge {
        "right-of" => (Point::new(1., 0.), Point::ZERO),
        "left-of" => (Point::ZERO, Point::new(1., 0.)),
        "below" => (Point::new(0., 1.), Point::ZERO),
        "above" => (Point::ZERO, Point::new(0., 1.)),
        _ => (half(edge), half(edge)),
    };
    (Point::new(r.x + r.width * share.x, r.y + r.height * share.y), pin)
}

/// The text boxes of a design on a sheet.
#[derive(Default)]
pub(super) struct Boxes<'a> {
    kept: Vec<(&'a str, &'a Value)>,
    /// Where each one stands before it grows.
    pub places: BTreeMap<&'a str, Rect>,
    /// The panel or box that it hangs from.
    anchors: BTreeMap<&'a str, (&'a str, bool)>,
    next: BTreeMap<&'a str, &'a str>,
    pub notices: Vec<Notice>,
}

fn own_rect(spec: &Value) -> Rect {
    let r = &spec["rect"];
    Rect::new(num(&r["x"]), num(&r["y"]), num(&r["width"]).max(0.), num(&r["height"]).max(0.))
}

fn turn(spec: &Value) -> Option<i64> {
    spec["rotate"].as_f64().filter(|turn| turn.abs() == 90.).map(|turn| turn as i64)
}

impl<'a> Boxes<'a> {
    pub fn read(design: &'a Value, sheet: &Sheet, elsewhere: Option<&mut BTreeSet<String>>) -> Self {
        let mut out = Self::default();
        for spec in list(&design["textBoxes"]) {
            let name = spec["name"].as_str().unwrap_or_default();
            let taken = Panel::FILLED.iter().any(|panel| panel.name() == name)
                || out.kept.iter().any(|(other, _)| *other == name);
            if taken || !is_safe_id(name) {
                out.notices.push(Notice::new("coverTextBoxName", json!({ "name": name })));
            } else {
                out.kept.push((name, spec));
            }
        }
        if let Some(elsewhere) = elsewhere {
            // A shared design spans sheets with different panels. Omit
            // boxes hanging from a panel this sheet lacks, including
            // indirect anchors in either declaration order. Unknown names
            // and cycles still go through normal validation and fallback.
            let mut children = BTreeMap::<&str, Vec<&str>>::new();
            for &(name, spec) in &out.kept {
                if let Some(to) = spec["anchor"]["to"].as_str() {
                    children.entry(to).or_default().push(name);
                }
            }
            let mut pending: Vec<_> =
                Panel::FILLED.iter().filter(|&&p| sheet.zone(p).is_none()).map(|p| p.name()).collect();
            while let Some(parent) = pending.pop() {
                for name in children.remove(parent).into_iter().flatten() {
                    elsewhere.insert(name.to_owned());
                    pending.push(name);
                }
            }
            out.kept.retain(|(name, _)| !elsewhere.contains(*name));
        }
        for i in 0..out.kept.len() {
            out.place(i, sheet, &mut Vec::new());
        }
        for (name, spec) in out.kept.clone() {
            let Some(to) = spec.get("next").filter(|to| !to.is_null()) else { continue };
            let to = to.as_str().unwrap_or_default();
            // A chain that comes back to this box has no end.
            let mut at = Some(to);
            while at.is_some_and(|at| at != name) {
                at = at.and_then(|at| out.next.get(at).copied());
            }
            let known = out.kept.iter().any(|(other, _)| *other == to);
            if at.is_some() || !known || out.next.values().any(|other| *other == to) {
                out.notices.push(Notice::new("coverTextBoxNext", json!({"name": name, "next": to})));
            } else {
                out.next.insert(name, to);
            }
        }
        out
    }

    fn place(&mut self, i: usize, sheet: &Sheet, open: &mut Vec<usize>) -> Rect {
        let (name, spec) = self.kept[i];
        if let Some(place) = self.places.get(name) {
            return *place;
        }
        let mut place = own_rect(spec);
        let hook = &spec["anchor"];
        if let Some(to) = hook["to"].as_str() {
            let edge = hook["edge"].as_str().unwrap_or_default();
            let zone = sheet.named(to);
            let other = self.kept.iter().position(|(name, _)| *name == to);
            let grid = EDGES.contains(&edge);
            let from = match (zone, other) {
                (Some(zone), _) if grid => Some(zone.safe),
                (None, Some(other)) if (grid || BESIDE.contains(&edge)) && other != i && !open.contains(&other) => {
                    open.push(i);
                    let place = self.place(other, sheet, open);
                    open.pop();
                    Some(place)
                }
                _ => None,
            };
            if let Some(from) = from {
                let (at, pin) = anchor(edge, from);
                place.x = at.x + num(&hook["x"]) - place.width * pin.x;
                place.y = at.y + num(&hook["y"]) - place.height * pin.y;
                self.anchors.insert(name, (to, zone.is_some()));
            } else {
                self.notices.push(Notice::new("coverTextBoxAnchor", json!({"name": name, "to": to})));
            }
        }
        self.places.insert(name, place);
        place
    }

    /// The frames of the boxes. One that hangs from another keeps its
    /// anchor, so it moves when that one grows, unless either is turned.
    pub fn frames(&self, sheet: &Sheet) -> impl Iterator<Item = Value> {
        self.kept.iter().map(|(name, spec)| self.frame(name, spec, sheet))
    }

    fn frame(&self, name: &str, spec: &Value, sheet: &Sheet) -> Value {
        let r = self.places[name];
        let turn = turn(spec);
        let (w, h) = if turn.is_some() { (r.height, r.width) } else { (r.width, r.height) };
        let hook = &spec["anchor"];
        let edge = hook["edge"].as_str().unwrap_or_default();
        let (x, y) = (num(&hook["x"]), num(&hook["y"]));
        let turned = |name: &str| self.kept.iter().any(|(other, spec)| *other == name && self::turn(spec).is_some());
        let place = |to: &str, edge: &str, x, y| json!({"anchor": {"to": to, "edge": edge}, "offset": offset(x, y)});
        let placement = match self.anchors.get(name).filter(|_| turn.is_none()) {
            Some((to, true)) => {
                // A panel is not a frame. The same point of the page, moved
                // onto that of the panel, lets the box grow away from it.
                let zone = sheet.named(to).map_or(sheet.trim, |zone| zone.safe);
                let on_zone = anchor(edge, zone).0;
                let on_page = anchor(edge, sheet.trim).0;
                place("container", edge, on_zone.x - on_page.x + x, on_zone.y - on_page.y + y)
            }
            Some((to, false)) if !turned(to) => place(&format!("#{to}"), edge, x, y),
            _ => {
                let (cx, cy) = (r.x + r.width / 2., r.y + r.height / 2.);
                place("container", "top-left", cx - w / 2. - sheet.trim.x, cy - h / 2. - sheet.trim.y)
            }
        };
        let mut out = json!({"name": name, "width": mm(w), "height": mm(h), "placement": placement, "optional": true});
        if let Some(turn) = turn {
            out["rotate"] = turn.into();
        }
        if spec["verticalAlign"] == "middle" || spec["verticalAlign"] == "bottom" {
            out["verticalAlign"] = spec["verticalAlign"].clone();
        }
        if let Some(most) = spec["maxHeight"].as_f64().filter(|most| turn.is_none() && *most > h) {
            out["maxHeight"] = mm(most);
        }
        let mut fit = serde_json::Map::new();
        if spec["fit"]["shrinkText"] == false {
            fit.insert("shrinkText".into(), false.into());
        }
        if let Some(least) = spec["fit"]["minScale"].as_f64().filter(|least| *least > 0. && *least <= 1.) {
            fit.insert("minScale".into(), number(least));
        }
        if !fit.is_empty() {
            out["fit"] = fit.into();
        }
        if let Some(next) = self.next.get(name) {
            out["next"] = (*next).into();
        }
        out
    }
}

/// A frame of a page that is laid out from the right.
pub(super) fn mirrored(mut frame: Value) -> Value {
    let place = &mut frame["placement"];
    let edge = place["anchor"]["edge"].as_str().unwrap_or_default();
    let other = if edge.contains("left") { edge.replace("left", "right") } else { edge.replace("right", "left") };
    place["anchor"]["edge"] = other.into();
    let x = &mut place["offset"]["x"]["value"];
    *x = number(round(-num(x), 1000.));
    frame
}

/// The value of `name=value` in the attributes of a fence.
fn attribute<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    let mut from = 0;
    while let Some(at) = text[from..].find(name).map(|at| from + at) {
        from = at + name.len();
        if !text[..at].chars().next_back().is_none_or(char::is_whitespace) {
            continue;
        }
        let Some(value) = text[from..].trim_start().strip_prefix('=').map(str::trim_start) else { continue };
        for quote in ['"', '\''] {
            if let Some((inside, _)) = value.strip_prefix(quote).and_then(|value| value.split_once(quote)) {
                return Some(inside);
            }
        }
        let end = value.find(|c: char| c.is_whitespace() || matches!(c, '"' | '\'')).unwrap_or(value.len());
        if end > 0 {
            return Some(&value[..end]);
        }
    }
    None
}

/// A line without its indentation, when that does not make it code.
fn directive(line: &str) -> Option<&str> {
    let bare = line.trim_start_matches([' ', '\t']);
    (line.len() - bare.len() <= 3).then(|| bare.trim_end_matches([' ', '\t']))
}

/// What is between the braces that end a line.
fn braces(rest: &str) -> Option<&str> {
    let inside = rest.trim_start_matches([' ', '\t']).strip_prefix('{')?.strip_suffix('}')?;
    (!inside.contains('}')).then_some(inside)
}

struct Fence<'a> {
    slot: &'a str,
    sheets: Option<Vec<&'a str>>,
    range: Range<usize>,
}

fn fences<'a>(text: &'a str) -> Vec<Fence<'a>> {
    let mut out = Vec::new();
    let mut start = 0;
    for line in text.split('\n') {
        let range = start..start + line.len();
        start = range.end + 1;
        let Some(bare) = directive(line) else { continue };
        let name = bare.trim_start_matches(':');
        if bare.len() - name.len() < 3 {
            continue;
        }
        let Some(inside) = name.trim_start_matches([' ', '\t']).strip_prefix("frame").and_then(braces) else {
            continue;
        };
        let Some(slot) = attribute(inside, "slot") else { continue };
        let split = |list: &'a str| -> Vec<&'a str> {
            list.split(|c: char| c.is_whitespace() || c == ',').filter(|name| !name.is_empty()).collect()
        };
        out.push(Fence { slot, sheets: attribute(inside, "sheet").map(split), range });
    }
    out
}

/// Text that Markdown reads back as it is written.
fn literal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for (i, word) in text.split_whitespace().enumerate() {
        if i > 0 {
            out.push(' ');
        }
        for c in word.chars() {
            if matches!(c, '*' | '_' | '^' | '~' | '+' | '`' | '@' | '$') {
                out.push('\\');
            }
            out.push(c);
        }
    }
    out
}

pub(super) fn plain(value: &Value) -> String {
    match value {
        Value::String(text) => text.trim().to_owned(),
        Value::Number(n) => n.to_string(),
        _ => String::new(),
    }
}

fn styled(style: &str, text: &str) -> String {
    format!(":::paragraphs{{style=\"{style}\"}}\n{}\n:::", literal(text))
}

/// The Markdown of a sheet and what of it has no place there.
pub(super) fn source(
    markdown: &str,
    slots: &[&str],
    metadata: &Value,
    sheets: &[&str],
    elsewhere: &BTreeSet<String>,
) -> (String, Vec<Notice>) {
    const SHEETS: [&str; 6] = ["cover", "case", "jacket", "endpapers", "endpaperFront", "endpaperBack"];
    let own = markdown.trim();
    let fences = fences(own);
    let mut notices = Vec::new();
    let mut filled = BTreeSet::new();
    let mut kept = String::with_capacity(own.len());
    kept.push_str(&own[..fences.first().map_or(own.len(), |fence| fence.range.start)]);
    let here = |fence: &Fence<'_>| fence.sheets.as_ref().is_none_or(|names| names.iter().any(|n| sheets.contains(n)));
    let special: BTreeSet<_> =
        fences.iter().filter(|fence| fence.sheets.is_some() && here(fence)).map(|fence| fence.slot).collect();
    for (i, fence) in fences.iter().enumerate() {
        let mut note = |kind, name: &str, value: &str| {
            let data = json!({name: value, "sourceStart": fence.range.start, "sourceEnd": fence.range.end});
            notices.push(Notice::new(kind, data));
        };
        let strange = fence.sheets.iter().flatten().find(|name| !SHEETS.contains(name));
        if let Some(name) = strange {
            note("coverFrameSheetUnknown", "sheet", name);
        }
        let mut take = here(fence) && (fence.sheets.is_some() || !special.contains(fence.slot));
        if take && !slots.contains(&fence.slot) {
            // The panel of another sheet is not a mistake.
            if !Panel::FILLED.iter().any(|panel| panel.name() == fence.slot)
                && (fence.sheets.is_some() || !elsewhere.contains(fence.slot))
            {
                note("coverSlotUnknown", "slot", fence.slot);
            }
            take = false;
        } else if take && !filled.insert(fence.slot) {
            note("coverSlotRepeated", "slot", fence.slot);
            take = false;
        }
        let part = &own[fence.range.start..fences.get(i + 1).map_or(own.len(), |next| next.range.start)];
        if take {
            kept.push_str(part);
        } else {
            // What follows keeps its place in the source.
            kept.extend(part.bytes().map(|byte| if byte == b'\n' { '\n' } else { ' ' }));
        }
    }
    let mut parts = Vec::new();
    if !kept.trim().is_empty() {
        parts.push(kept);
    }
    let [title, subtitle, author] = ["title", "subtitle", "author"].map(|key| plain(&metadata[key]));
    let empty = |slot: &str| slots.contains(&slot) && !filled.contains(slot);
    let front = [("cover-title", &title), ("cover-subtitle", &subtitle), ("cover-author", &author)];
    let front: Vec<_> = front.iter().filter(|(_, text)| !text.is_empty()).map(|(id, text)| styled(id, text)).collect();
    if empty("front") && !front.is_empty() {
        parts.push(format!(":::frame{{slot=\"front\"}}\n{}\n:::", front.join("\n\n")));
    }
    let spine: Vec<_> = [title, author].into_iter().filter(|text| !text.is_empty()).collect();
    if empty("spine") && !spine.is_empty() {
        parts.push(format!(":::frame{{slot=\"spine\"}}\n{}\n:::", styled("cover-spine", &spine.join(" · "))));
    }
    (format!("::::page{{template=\"{PREFIX}\"}}\n{}\n::::", parts.join("\n\n")), notices)
}

/// A number in one of the series of a numbering template.
fn counter(n: usize, style: &str, locale: &str) -> String {
    let n = u32::try_from(n).unwrap_or(u32::MAX);
    if let Some(words) = crate::numerals::Spelled::parse(style) {
        return words.format(n, locale);
    }
    format_numeral(n.into(), crate::math::numbering::series(style, locale))
}

/// Each `::catalogue` line as the titles of the collection.
pub(super) fn with_titles<'a>(markdown: &'a str, collection: &Value, locale: &str) -> Cow<'a, str> {
    if !markdown.contains("::catalogue") {
        return markdown.into();
    }
    let expand = |line: &str| {
        let rest = directive(line)?.strip_prefix("::catalogue")?;
        let inside = if rest.is_empty() { "" } else { braces(rest)? };
        let place = |key| {
            attribute(inside, key).filter(|text| !text.is_empty()).map(|text| text.trim().parse().unwrap_or(f64::NAN))
        };
        let style = attribute(inside, "numbers").map(str::trim).filter(|style| !style.is_empty()).unwrap_or("1");
        let indent = &line[..line.len() - line.trim_start_matches([' ', '\t']).len()];
        let lines = titles(collection, place("first"), place("last")).map(|(at, title)| {
            let own = !collection["volume"].is_null() && title["id"] == collection["volume"];
            let number = if style == "none" {
                String::new()
            } else {
                format!("{}\u{2002}", literal(&counter(at, style, locale)))
            };
            let id = if own { "cover-catalogue-current" } else { "cover-catalogue" };
            let text = literal(title["title"].as_str().unwrap_or_default());
            format!("{indent}:::paragraphs{{style=\"{id}\"}}\n{indent}{number}{text}\n{indent}:::")
        });
        Some(lines.collect::<Vec<_>>().join("\n\n"))
    };
    let line = |line| expand(line).map_or(Cow::Borrowed(line), Cow::Owned);
    markdown.split('\n').map(line).collect::<Vec<_>>().join("\n").into()
}

/// The paragraph styles of the book over those of a cover.
pub(super) fn paragraph_styles(own: &Value, body: f64) -> Value {
    let pt = |k: f64| json!({"value": number(round(body * k, 10.)), "unit": "pt"});
    let style = |id: &str, size, leading, bold: bool, align: &str| {
        let mut out = json!({"id": id, "fontSize": pt(size), "lineHeight": pt(leading), "textAlign": align, "hyphenation": false});
        if bold {
            out["fontWeight"] = 700.into();
        }
        out
    };
    let mut defaults = vec![
        style("cover-title", 2.4, 2.8, true, "center"),
        style("cover-subtitle", 1.4, 1.8, false, "center"),
        style("cover-author", 1.2, 1.6, false, "center"),
        style("cover-spine", 1., 1.2, false, "center"),
        style("cover-catalogue", 1., 1.4, false, "left"),
        style("cover-catalogue-current", 1., 1.4, true, "left"),
    ];
    let mut out = Vec::new();
    for style in list(own) {
        let mut merged = style.clone();
        if let Some(at) = defaults.iter().position(|default| default["id"] == style["id"]) {
            merged = defaults.remove(at);
            for (key, value) in style.as_object().into_iter().flatten() {
                merged[key] = value.clone();
            }
        }
        out.push(merged);
    }
    out.append(&mut defaults);
    out.into()
}

/// Text of a template without fields.
pub(super) fn without_fields(text: &str) -> String {
    text.replace('{', "{{").replace('}', "}}")
}

/// Pictures, logos and text boxes over the place of a barcode.
pub(super) fn clutter(sheet: &Sheet, design: &Value, boxes: &Boxes<'_>, area: Rect) -> Vec<String> {
    let elements = super::design::moving(design).chain(list(&design["logos"]));
    let mut out: Vec<String> = elements
        .filter(|el| el["kind"] == "image" || el["kind"] == "catalogue")
        .filter(|el| is(&el["id"]) && super::design::place(sheet, el).is_some_and(|r| meets(r, area)))
        .map(|el| plain(&el["id"]))
        .collect();
    let named = boxes.kept.iter().filter(|(name, _)| meets(boxes.places[name], area));
    out.extend(named.map(|(name, _)| (*name).to_owned()));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_frame_of_this_sheet_goes_before_one_of_all() {
        let text = "Lost\n\n:::frame{slot=\"front\"}\nÁll\n:::\n\n  ::::frame { slot='front' sheet=\"case, jacket\" }\nCase\n::::\n\n:::frame{slot=wat}\nx\n:::";
        let slots = ["front", "spine"];
        let (out, notices) =
            source(text, &slots, &json!({"title": "A_b", "author": 7}), &["case", "cover"], &BTreeSet::new());
        assert!(out.starts_with("::::page{template=\"postext-cover\"}\nLost\n\n"), "{out}");
        assert!(!out.contains("ll\n") && out.contains("Case") && !out.contains("cover-title"));
        assert!(
            out.ends_with(":::frame{slot=\"spine\"}\n:::paragraphs{style=\"cover-spine\"}\nA\\_b · 7\n:::\n:::\n::::")
        );
        assert_eq!(notices.iter().map(|n| n.kind).collect::<Vec<_>>(), ["coverSlotUnknown"]);
        let (out, notices) = source(text, &slots, &Value::Null, &["cover"], &BTreeSet::new());
        assert!(out.contains("Áll") && !out.contains("Case"));
        assert_eq!(notices.len(), 1);
        // The offsets of the kept text do not move.
        assert_eq!(
            out.find("Áll").unwrap() - "::::page{template=\"postext-cover\"}\n".len(),
            text.find("Áll").unwrap()
        );
        let twice = ":::frame{slot=front sheet=box}\n:::\n:::frame{slot=front}\n:::\n:::frame{slot=front}\n:::";
        let (_, notices) = source(twice, &slots, &Value::Null, &["cover"], &BTreeSet::new());
        assert_eq!(notices.iter().map(|n| n.kind).collect::<Vec<_>>(), ["coverFrameSheetUnknown", "coverSlotRepeated"]);
    }

    #[test]
    fn the_titles_of_a_collection_are_paragraphs() {
        let collection =
            json!({"volume": "b", "catalogue": [{"id": "a", "title": "One*"}, {"id": "b", "title": "Two"}]});
        let out = with_titles("x\n ::catalogue{numbers=I first=\"2\"}\ny", &collection, "en");
        assert_eq!(out, "x\n :::paragraphs{style=\"cover-catalogue-current\"}\n II\u{2002}Two\n :::\ny");
        assert!(with_titles("::catalogue{numbers=none}", &collection, "en").contains("\nOne\\*\n"));
        assert_eq!(with_titles("a ::catalogue", &collection, "en"), "a ::catalogue");
    }

    #[test]
    fn a_style_of_the_book_keeps_the_size_of_the_cover() {
        let styles = paragraph_styles(&json!([{"id": "note"}, {"id": "cover-title", "color": 1}]), 10.5);
        let ids: Vec<_> = list(&styles).iter().map(|style| style["id"].as_str().unwrap()).collect();
        assert_eq!(ids[..3], ["note", "cover-title", "cover-subtitle"]);
        assert_eq!((&styles[1]["fontSize"]["value"], &styles[1]["color"]), (&json!(25.2), &json!(1)));
        assert_eq!(ids.len(), 7);
    }

    #[test]
    fn a_right_to_left_page_swaps_the_sides() {
        let frame = json!({"placement": {"anchor": {"edge": "right-of"}, "offset": {"x": mm(2.5)}}});
        let out = mirrored(frame);
        assert_eq!(
            (&out["placement"]["anchor"]["edge"], &out["placement"]["offset"]["x"]["value"]),
            (&json!("left-of"), &json!(-2.5))
        );
    }
}
