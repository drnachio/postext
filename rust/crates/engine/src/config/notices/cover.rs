//! The design of the covers: parts that the cover leaves out or changes
//! when it draws them.
use super::{Review, fields, items, quoted, words};
use serde_json::Value;
use std::collections::BTreeSet;

const KEYS: &str = "background image zones elements effects logos finishes textBoxes verticalAlign mirrorMargin \
    barcodeMagnification barcode sheets";
const SHEETS: &str = "cover case jacket endpapers endpaperFront endpaperBack";
const ZONES: &str = "flapBack back jointBack spine jointFront front flapFront pastedown flyleaf hinge";
const EDGES: &str = "top-left top top-right left center right bottom-left bottom bottom-right";
const BESIDE: &str = "right-of left-of below above";
const BOX: &str = "name rect rotate verticalAlign anchor next maxHeight fit";

fn one_of(value: &Value, list: &str) -> bool {
    value.as_str().is_some_and(|name| words(list).any(|word| word == name))
}

/// A name that can be written into the picture of the cover.
fn safe(value: &Value) -> Option<&str> {
    let plain = |s: &&str| s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    value.as_str().filter(|s| !s.is_empty()).filter(plain)
}

fn hex(value: &Value) -> bool {
    let digits = value["hex"].as_str().and_then(|s| s.strip_prefix('#'));
    digits.is_some_and(|s| matches!(s.len(), 6 | 8) && s.bytes().all(|b| b.is_ascii_hexdigit()))
}

fn within(value: &Value, from: f64, to: f64) -> bool {
    value.as_f64().is_some_and(|n| n >= from && n <= to)
}

/// One design: that of the covers, or the one of a sheet.
struct Design<'a> {
    review: &'a mut Review,
    path: String,
}

impl Review {
    pub(super) fn cover(&mut self, settings: &Value) {
        let Some(cover) = settings.get("cover") else { return };
        if cover.is_object() {
            Design { review: self, path: "cover".into() }.check(cover, true);
        } else {
            self.bad("cover", cover.to_string(), "");
        }
    }
}

impl Design<'_> {
    fn bad(&mut self, path: &str, value: &Value, used: &str) {
        self.review.bad(format!("{}.{path}", self.path), quoted(value), used);
    }
    /// The same for a value that can be missing where one is needed.
    fn lacks(&mut self, path: &str, node: &Value, key: &str, used: &str) {
        let written = node.get(key).map_or_else(|| "undefined".into(), quoted);
        self.review.bad(format!("{}.{path}.{key}", self.path), written, used);
    }
    fn name(&mut self, path: &str, name: &str) {
        self.review.bad(format!("{}.{path}", self.path), name, "");
    }
    /// A setting that need not be there.
    fn field(&mut self, node: &Value, path: &str, key: &str, used: &str, reads: impl Fn(&Value) -> bool) {
        if let Some(value) = node.get(key).filter(|v| !reads(v)) {
            let at = if path.is_empty() { key.to_owned() } else { format!("{path}.{key}") };
            self.bad(&at, value, used);
        }
    }

    fn check(&mut self, cover: &Value, top: bool) {
        for (key, _) in fields(cover) {
            if !words(KEYS).any(|word| word == key) || (!top && key == "sheets") {
                let path = format!("{}.{key}", self.path);
                let mut notice = super::SettingNotice::new("unknownConfigKey", path, key.as_str(), "");
                notice.suggestion = super::closest(key, words(KEYS));
                self.review.0.push(notice);
            }
        }
        if top {
            self.field(cover, "", "sheets", "", Value::is_object);
            for (name, design) in fields(&cover["sheets"]) {
                let path = format!("sheets.{name}");
                if !words(SHEETS).any(|word| word == name) {
                    self.name(&path, name);
                } else if design.is_object() {
                    let path = format!("{}.{path}", self.path);
                    Design { review: self.review, path }.check(design, false);
                } else {
                    self.bad(&path, design, "");
                }
            }
        }
        self.field(cover, "", "background", "#000000", hex);
        for (zone, _) in fields(&cover["zones"]) {
            if words(ZONES).any(|word| word == zone) {
                self.field(&cover["zones"], "zones", zone, "#000000", hex);
            } else {
                self.name(&format!("zones.{zone}"), zone);
            }
        }
        let mut ids = BTreeSet::new();
        for list in ["elements", "effects", "logos"] {
            self.field(cover, "", list, "", Value::is_array);
            for (i, element) in items(&cover[list]) {
                self.element(element, &format!("{list}[{i}]"), &mut ids);
            }
        }
        let mut finishes = BTreeSet::new();
        for (i, finish) in items(&cover["finishes"]) {
            self.finish(finish, &format!("finishes[{i}]"), &mut finishes, &ids);
        }
        self.boxes(&cover["textBoxes"]);
        self.field(cover, "", "mirrorMargin", "2", |v| within(v, 2., f64::MAX));
        let large = cover["barcodeMagnification"].as_f64().is_some_and(|n| n > 2.);
        self.field(cover, "", "barcodeMagnification", if large { "2" } else { "0.8" }, |v| within(v, 0.8, 2.));
        self.field(cover, "", "barcode", "", Value::is_object);
        let barcode = &cover["barcode"];
        for (key, _) in fields(barcode).filter(|(key, _)| !matches!(key.as_str(), "zone" | "edge" | "x" | "y")) {
            self.name(&format!("barcode.{key}"), key);
        }
        self.field(barcode, "barcode", "zone", "back", |v| one_of(v, ZONES));
        self.field(barcode, "barcode", "edge", "bottom-right", |v| one_of(v, EDGES));
        self.field(barcode, "barcode", "x", "0", Value::is_number);
        self.field(barcode, "barcode", "y", "0", Value::is_number);
    }

    fn element<'a>(&mut self, element: &'a Value, at: &str, ids: &mut BTreeSet<&'a str>) {
        if !element.is_object() {
            return self.bad(at, element, "");
        }
        let known = element["id"].as_str().is_some_and(|id| !ids.insert(id));
        if known || safe(&element["id"]).is_none() {
            self.lacks(at, element, "id", "");
        }
        if !one_of(&element["zone"], ZONES) {
            self.lacks(at, element, "zone", "");
        }
        self.field(element, at, "kind", "", |v| one_of(v, "image box shape catalogue"));
        self.field(element, at, "color", "#000000", hex);
        if element["kind"] == "catalogue" {
            for key in ["columns", "first", "last"] {
                self.field(element, at, key, "", |v| v.as_f64().is_some_and(|n| n >= 1. && n.fract() == 0.));
            }
            self.field(element, at, "gap", "3", |v| within(v, 0., f64::MAX));
        }
    }

    fn finish<'a>(&mut self, finish: &'a Value, at: &str, seen: &mut BTreeSet<&'a str>, ids: &BTreeSet<&str>) {
        if !finish.is_object() {
            return self.bad(at, finish, "");
        }
        let known = finish["id"].as_str().is_some_and(|id| !seen.insert(id));
        if known || safe(&finish["id"]).is_none() {
            self.lacks(at, finish, "id", "");
        }
        let process = finish["process"].as_str().unwrap_or_default();
        if !matches!(process, "varnish" | "foil" | "emboss" | "deboss") {
            self.lacks(at, finish, "process", "");
        }
        let used = match process {
            "foil" => "Gold foil",
            "varnish" => "Varnish",
            _ => "",
        };
        let spot = |v: &Value| v["model"] == "spot" && v["spot"]["name"].as_str().is_some_and(|s| !s.is_empty());
        self.field(finish, at, "ink", used, |v| used.is_empty() || spot(v));
        let shape = &finish["shape"];
        self.field(shape, &format!("{at}.shape"), "element", "", |v| v.as_str().is_none_or(|id| ids.contains(id)));
    }

    fn boxes(&mut self, list: &Value) {
        let all: BTreeSet<_> = items(list).filter_map(|(_, b)| b["name"].as_str()).collect();
        let mut names: BTreeSet<_> = words(ZONES).collect();
        for (i, item) in items(list) {
            let at = format!("textBoxes[{i}]");
            if !safe(&item["name"]).is_some_and(|name| names.insert(name)) {
                self.lacks(&at, item, "name", "");
            }
            if item.is_object() {
                self.text_box(item, &at, &all);
            }
        }
    }

    fn text_box(&mut self, item: &Value, at: &str, boxes: &BTreeSet<&str>) {
        for (key, _) in fields(item).filter(|(key, _)| !words(BOX).any(|word| word == key.as_str())) {
            self.name(&format!("{at}.{key}"), key);
        }
        let turned = matches!(item["rotate"].as_f64(), Some(90. | -90.));
        self.field(item, at, "rotate", "0", |_| turned);
        self.field(item, at, "verticalAlign", "top", |v| one_of(v, "top middle bottom"));
        self.field(item, at, "anchor", "", Value::is_object);
        let another = |v: &Value| v.as_str().is_some_and(|name| boxes.contains(name)) && *v != item["name"];
        if let Some(anchor) = item.get("anchor").filter(|v| v.is_object()) {
            let path = format!("{at}.anchor");
            let beside = another(&anchor["to"]);
            if !beside && !one_of(&anchor["to"], ZONES) {
                self.lacks(&path, anchor, "to", "");
            } else if !one_of(&anchor["edge"], EDGES) && !(beside && one_of(&anchor["edge"], BESIDE)) {
                self.lacks(&path, anchor, "edge", "");
            }
            self.field(anchor, &path, "x", "0", Value::is_number);
            self.field(anchor, &path, "y", "0", Value::is_number);
        }
        self.field(item, at, "next", "", another);
        let height = item["rect"]["height"].as_f64();
        self.field(item, at, "maxHeight", "", |v| {
            v.as_f64().is_some_and(|most| height.is_none_or(|h| most >= h)) && !turned
        });
        self.field(item, at, "fit", "", Value::is_object);
        let path = format!("{at}.fit");
        self.field(&item["fit"], &path, "shrinkText", "true", Value::is_boolean);
        self.field(&item["fit"], &path, "minScale", "0.9", |v| v.as_f64().is_some_and(|n| n > 0. && n <= 1.));
    }
}
