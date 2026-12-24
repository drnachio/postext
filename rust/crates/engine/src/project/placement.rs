//! Resolve one resource's place before measuring it for a page or
//! a flowing publication. Explicit inline positions suppress rotation.
use super::{Document, Resource};
use serde_json::Value;

#[derive(Clone, Copy)]
pub(crate) struct Placement<'a> {
    spec: &'a Value,
    defaults: &'a Value,
}

impl<'a> Placement<'a> {
    pub fn new(spec: &'a Value, kind: Option<&'a Value>) -> Self {
        Self { spec, defaults: kind.map_or(&Value::Null, |v| &v["defaultPlacement"]) }
    }

    pub fn get(self, key: &str) -> &'a Value {
        self.spec["placement"].get(key).filter(|v| !v.is_null()).unwrap_or(&self.defaults[key])
    }

    pub fn inline(self) -> bool {
        matches!(self.get("position").as_str(), Some("here" | "paragraph"))
    }

    /// Called only for a running, horizontal picture. File-backed resources
    /// may still have the compact form during VDT lookup.
    pub fn plate_area(self) -> Option<crate::PlateArea> {
        use crate::PlateArea;
        let area = match self.get("plate") {
            Value::Bool(true) => PlateArea::Content,
            other => match other.as_str()? {
                "content" => PlateArea::Content,
                "trim" => PlateArea::Trim,
                "bleed" => PlateArea::Bleed,
                _ => return None,
            },
        };
        let picture = matches!(self.spec["kind"].as_str(), Some("bitmap" | "svg" | "video" | "diagram"))
            || self.spec["file"].is_string();
        (picture && !self.inline()).then_some(area)
    }

    pub fn clockwise(self) -> Option<bool> {
        if self.inline() {
            return None;
        }
        match self.get("rotate").as_str() {
            Some("cw") => Some(true),
            Some("ccw") => Some(false),
            _ => None,
        }
    }

    pub fn columns(self) -> usize {
        let n = self.get("columns");
        n.as_f64()
            .or_else(|| n.as_str()?.trim().parse().ok())
            .filter(|n| n.is_finite() && *n >= 1.)
            .map_or(1, |v| v.round() as usize)
    }

    pub fn spans_page(self, columns: usize, allow_rotation: bool) -> bool {
        let span = self.get("span");
        span == "page"
            || self.spec["span"] == "page"
            || (allow_rotation && self.clockwise().is_some())
            || (columns > 1 && (span.is_null() || span == "column") && !self.inline() && self.columns() >= columns)
    }
}

impl Resource {
    pub(crate) fn placement_in<'a>(&'a self, doc: &'a Document) -> Placement<'a> {
        Placement::new(&self.spec, doc.type_for_resource(self.type_id()))
    }
}
