//! A heading can refer to a later element. Resolve the graph without
//! recursion, then return to authored order for painting.
use crate::{
    Point, Rect,
    composed::{Pin, pins},
    style::dim,
};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) fn references(e: &Value) -> [&Value; 5] {
    let p = &e["placement"];
    let size = &p["size"];
    [&p["anchor"], &size["width"], &size["height"], &size["maxWidth"], &size["minHeight"]]
}

pub(super) struct Order<'a> {
    pub steps: Vec<usize>,
    pub issues: Vec<(usize, &'static str)>,
    names: BTreeMap<&'a str, usize>,
}

impl<'a> Order<'a> {
    pub fn new(defs: &'a [Value], mut include: impl FnMut(&Value) -> bool) -> Self {
        let mut names = BTreeMap::new();
        let mut state = vec![0; defs.len()];
        let mut issues = Vec::new();
        for (i, e) in defs.iter().enumerate() {
            if !include(e) {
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
    pub fn relative(&self, to: &str, boxes: &[Option<Rect>]) -> Option<Rect> {
        boxes[*self.names.get(to.strip_prefix('#')?)?]
    }
}

/// All dimensions are local to the writing frame, including the trim
/// and bleed rectangles when probing at a provisional origin.
#[derive(Clone, Copy)]
pub(super) struct Frames {
    pub band: Rect,
    pub page: Rect,
    pub bleed: Rect,
    pub dpi: f64,
}

pub(super) struct Placement {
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

fn fraction(value: &Value) -> Option<f64> {
    match value.as_str() {
        Some("start") => Some(0.),
        Some("center") => Some(0.5),
        Some("end") => Some(1.),
        _ => value.as_f64().map(|n| n.clamp(0., 1.)),
    }
}

impl Frames {
    pub fn placement(&self, e: &Value, relative: impl Fn(&str) -> Option<Rect>) -> Placement {
        let p = &e["placement"];
        let anchor = &p["anchor"];
        let to = anchor["to"].as_str().unwrap_or_default();
        let frame = |to: &str| match to {
            "page" => Some(self.page),
            "bleed" => Some(self.bleed),
            "container" | "outer" => Some(self.band),
            _ => None,
        };
        let area = frame(to).unwrap_or(self.band);
        let reference = relative(to);
        let edge = anchor["edge"].as_str().unwrap_or("top-left");
        let (mut point, mut x, mut y) = pins(edge, reference.unwrap_or(area), reference.is_some());
        // The entire band is in flow coordinates. Its start is at the
        // left even on a mirrored sheet, before the final projection.
        if let (Some(r), Some(at)) = (reference, fraction(&anchor["at"])) {
            match edge {
                "left" | "right" | "start" | "end" | "left-of" | "right-of" | "align-left" | "align-right"
                | "align-start" | "align-end" => {
                    point.y = r.y + at * r.height;
                    y = Pin::Middle;
                }
                "top" | "top-left" | "top-right" | "top-start" | "top-end" | "bottom" | "bottom-left"
                | "bottom-right" | "bottom-start" | "bottom-end" | "align-top" | "align-bottom" | "above" | "below" => {
                    point.x = r.x + at * r.width;
                    x = Pin::Middle;
                }
                _ => {}
            }
        }
        let em = dim(&e["fontSize"], self.dpi, self.dpi / 6., self.dpi / 6.);
        point.x += dim(&p["offset"]["x"], self.dpi, em, 0.);
        point.y += dim(&p["offset"]["y"], self.dpi, em, 0.);
        let w = x.room(point.x, area.x, area.right());
        let h = y.room(point.y, area.y, area.bottom());
        let size = |name: &str, horizontal: bool| {
            let v = &p["size"][name];
            let room = if horizontal { w } else { h };
            if v == "fill" {
                return Some(room);
            }
            if let Some(id) = v["to"].as_str() {
                let Some(r) = frame(id).or_else(|| relative(id)) else { return Some(room) };
                return Some(match (horizontal, v["edge"].as_str().unwrap_or_default()) {
                    (true, "left") => extent(x, point.x, r.x),
                    (true, "right") => extent(x, point.x, r.right()),
                    (true, "center") => extent(x, point.x, r.center().x),
                    (false, "top") => extent(y, point.y, r.y),
                    (false, "bottom") => extent(y, point.y, r.bottom()),
                    (false, "center") => extent(y, point.y, r.center().y),
                    _ => room,
                });
            }
            (v.is_number() || v.is_object()).then(|| dim(v, self.dpi, em, 0.).max(0.))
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
