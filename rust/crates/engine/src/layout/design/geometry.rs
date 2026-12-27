//! An element can refer to a later one. Resolve the graph without
//! recursion, then return to authored order for painting.
use crate::{
    Point, Rect,
    composed::{Pin, pins},
    style::dim,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(in crate::layout) fn references(e: &Value) -> [&Value; 5] {
    let p = &e["placement"];
    let size = &p["size"];
    [&p["anchor"], &size["width"], &size["height"], &size["maxWidth"], &size["minHeight"]]
}

pub(in crate::layout) struct Order<'a> {
    pub steps: Vec<usize>,
    pub issues: Vec<(usize, &'static str)>,
    names: BTreeMap<&'a str, usize>,
}

impl<'a> Order<'a> {
    pub fn new(defs: &'a [Value], mut include: impl FnMut(usize, &Value) -> bool) -> Self {
        let mut names = BTreeMap::new();
        let mut state = vec![0; defs.len()];
        let mut issues = Vec::new();
        for (i, e) in defs.iter().enumerate() {
            if !include(i, e) {
                state[i] = 2;
                continue;
            }
            if let Some(id) = e["id"].as_str()
                && let Some(previous) = names.insert(id, i)
            {
                state[previous] = 2;
                issues.push((i, "duplicateElement"));
            }
        }
        let mut steps = Vec::with_capacity(names.len());
        let mut pending = Vec::new();
        for i in 0..defs.len() {
            if state[i] != 0 {
                continue;
            }
            pending.push((i, false));
            while let Some((n, leaving)) = pending.pop() {
                if state[n] == 2 {
                    continue;
                }
                if leaving {
                    state[n] = 2;
                    steps.push(n);
                    continue;
                }
                if state[n] == 1 {
                    issues.push((n, "cyclicAnchor"));
                    continue;
                }
                state[n] = 1;
                pending.push((n, true));
                for (j, reference) in references(&defs[n]).iter().enumerate().rev() {
                    let Some(id) = reference["to"].as_str().and_then(|s| s.strip_prefix('#')) else { continue };
                    if let Some(&next) = names.get(id) {
                        if j == 0 || n != next {
                            pending.push((next, false))
                        }
                    } else if j == 0 {
                        issues.push((n, "danglingAnchor"));
                    }
                }
            }
        }
        Self { steps, issues, names }
    }
    pub fn relative(&self, to: &str, boxes: &[Option<Rect>]) -> Option<Target> {
        boxes[*self.names.get(to.strip_prefix('#')?)?].map(Target::Element)
    }
}

/// A box that an element is placed against or sized to.
#[derive(Clone, Copy, Debug)]
pub(in crate::layout) enum Target {
    Element(Rect),
    /// A frame of the page. Inside it an element fills it, as it does its
    /// own band, and beside it an element stands as beside another.
    Frame(Rect),
}

/// All dimensions are local to the writing frame, including the trim
/// and bleed rectangles when probing at a provisional origin.
#[derive(Clone, Copy)]
pub(in crate::layout) struct Frames {
    pub band: Rect,
    pub page: Rect,
    pub bleed: Rect,
    /// The outer margin beside a running head. A title has none and takes
    /// its band.
    pub outer: Option<Rect>,
    /// Lines start on the right. A start edge is then the right one, and
    /// an offset from it runs towards the left.
    pub start_right: bool,
    pub dpi: f64,
}

/// The edge on the sheet that a start or end edge names, when the lines
/// start on the right.
fn turned(edge: &str) -> Option<&'static str> {
    Some(match edge {
        "top-start" => "top-right",
        "start" => "right",
        "bottom-start" => "bottom-right",
        "top-end" => "top-left",
        "end" => "left",
        "bottom-end" => "bottom-left",
        "align-start" => "align-right",
        "align-end" => "align-left",
        _ => return None,
    })
}

pub(in crate::layout) struct Placement {
    point: Point,
    x: Pin,
    y: Pin,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub room: f64,
    pub depth: f64,
    pub align: Option<&'static str>,
    anchored: bool,
    widest: f64,
}

fn side(anchored: bool, width: Option<f64>, pin: Pin) -> Option<&'static str> {
    match (anchored, width, pin) {
        (true, None, Pin::Start) => Some("left"),
        (true, None, Pin::End) => Some("right"),
        _ => None,
    }
}

impl Placement {
    /// The place of a text set down the page, in a frame turned a quarter
    /// turn: its lines run down the box and are stacked from the right.
    pub fn turned(self) -> Self {
        let y = match self.x {
            Pin::Start => Pin::End,
            Pin::End => Pin::Start,
            Pin::Middle => Pin::Middle,
        };
        Self {
            point: Point::new(self.point.y, -self.point.x),
            x: self.y,
            y,
            width: self.height,
            height: self.width,
            room: self.depth.min(self.widest),
            depth: self.room,
            align: side(self.anchored, self.height, self.y),
            ..self
        }
    }

    pub fn rect(&self, width: f64, height: f64) -> Rect {
        Rect::new(self.point.x - self.x.shift(width), self.point.y - self.y.shift(height), width, height)
    }
}

fn extent(pin: Pin, from: f64, at: f64) -> f64 {
    match pin {
        Pin::Start => at - from,
        Pin::End => from - at,
        Pin::Middle => 2. * (at - from).abs(),
    }
    .max(0.)
}

pub(super) fn fraction(value: &Value) -> Option<f64> {
    match value.as_str() {
        Some("start") => Some(0.),
        Some("center") => Some(0.5),
        Some("end") => Some(1.),
        _ => value.as_f64().map(|n| n.clamp(0., 1.)),
    }
}

impl Target {
    fn rect(self) -> Rect {
        let (Self::Element(r) | Self::Frame(r)) = self;
        r
    }
}

impl Frames {
    pub fn placement(&self, e: &Value, relative: impl Fn(&str) -> Option<Target>) -> Placement {
        let p = &e["placement"];
        let anchor = &p["anchor"];
        let to = anchor["to"].as_str().unwrap_or_default();
        let frame = |to: &str| match to {
            "page" => Some(self.page),
            "bleed" => Some(self.bleed),
            "outer" => Some(self.outer.unwrap_or(self.band)),
            "container" => Some(self.band),
            _ => None,
        };
        let written = anchor["edge"].as_str().unwrap_or("top-left");
        let target = frame(to).map_or_else(|| relative(to), |_| None);
        let beside =
            |edge: &str| edge.ends_with("-of") || edge.starts_with("align-") || edge == "below" || edge == "above";
        // The box beside or along which the element stands.
        let (area, reference) = match target {
            Some(Target::Frame(r)) if !beside(written) => (r, None),
            Some(Target::Element(r) | Target::Frame(r)) => (self.band, Some(r)),
            None => (frame(to).unwrap_or(self.band), None),
        };
        let along = target.map(Target::rect);
        let turned = self.start_right.then(|| turned(written)).flatten();
        let edge = turned.unwrap_or(written);
        // An edge of a container says nothing of a place beside an element,
        // which is then set on its top left.
        let own = if reference.is_some() && !beside(edge) { "top-left" } else { edge };
        let (mut point, mut x, mut y) = pins(own, reference.unwrap_or(area), reference.is_some());
        // The band of a title is in flow coordinates. Its start is at the
        // left even on a mirrored sheet, before the final projection.
        if let (Some(r), Some(at)) = (along, fraction(&anchor["at"])) {
            match edge {
                "left" | "right" | "start" | "end" | "left-of" | "right-of" | "align-left" | "align-right"
                | "align-start" | "align-end" => {
                    point.y = r.y + at * r.height;
                    y = Pin::Middle;
                }
                "top" | "top-left" | "top-right" | "top-start" | "top-end" | "bottom" | "bottom-left"
                | "bottom-right" | "bottom-start" | "bottom-end" | "align-top" | "align-bottom" | "above" | "below" => {
                    point.x = r.x + if self.start_right { 1. - at } else { at } * r.width;
                    x = Pin::Middle;
                }
                _ => {}
            }
        }
        // The built-in size of a text is 8 pt.
        let built_in = self.dpi / if e["kind"] == "text" { 9. } else { 6. };
        let em = dim(&e["fontSize"], self.dpi, built_in, built_in);
        let shift = dim(&p["offset"]["x"], self.dpi, em, 0.);
        point.x += if turned.is_some() { -shift } else { shift };
        point.y += dim(&p["offset"]["y"], self.dpi, em, 0.);
        let w = x.room(point.x, area.x, area.right());
        let h = y.room(point.y, area.y, area.bottom());
        let size = |name: &str, horizontal: bool| {
            let v = &p["size"][name];
            let room = if horizontal { w } else { h };
            if v == "fill" {
                return Some(room);
            }
            // Half of a reference says nothing, and the element has its own size.
            if let (Some(id), Some(edge)) = (v["to"].as_str(), v["edge"].as_str()) {
                let Some(r) = frame(id).or_else(|| relative(id).map(Target::rect)) else { return Some(room) };
                return Some(match (horizontal, edge) {
                    (true, "left") => extent(x, point.x, r.x),
                    (true, "right") => extent(x, point.x, r.right()),
                    (true, "center") => extent(x, point.x, r.center().x),
                    (false, "top") => extent(y, point.y, r.y),
                    (false, "bottom") => extent(y, point.y, r.bottom()),
                    (false, "center") => extent(y, point.y, r.center().y),
                    _ => room,
                });
            }
            (v.is_number() || !v["value"].is_null()).then(|| dim(v, self.dpi, em, 0.).max(0.))
        };
        let width = size("width", true);
        let mut height = size("height", false);
        if p["size"]["height"] != "fill"
            && let Some(floor) = size("minHeight", false)
        {
            height = height.map(|h| h.max(floor));
        }
        let widest = size("maxWidth", true).unwrap_or(f64::INFINITY);
        let anchored = reference.is_some();
        let align = side(anchored, width, x);
        Placement { point, x, y, width, height, align, anchored, widest, room: w.min(widest), depth: h }
    }
}
