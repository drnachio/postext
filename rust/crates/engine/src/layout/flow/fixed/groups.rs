//! Resolve positions from measured content in the template's dependency
//! order. Inputs and outputs are indexed by the same frame array.
use crate::{
    Rect,
    composed::{Areas, Template},
    style::dim,
};
use serde_json::Value;
use std::collections::BTreeMap;

fn declared(group: &Value) -> bool {
    group["placement"].is_object() || group["grid"].is_object()
}

mod grid;
mod modules;
mod stack;
#[derive(Default)]
pub(super) struct Sizing {
    pub heights: Vec<f64>,
    pub widths: BTreeMap<usize, f64>,
    /// The heights of the turned frames, whose text is deep to the side.
    pub turned: BTreeMap<usize, f64>,
    pub first_module: usize,
    pub final_module_turn: bool,
    pub turn: Option<Box<super::fit::continued::Turn>>,
    pub grown: BTreeMap<usize, f64>,
    /// The scale found for the text of a chain, by its story.
    pub linked: BTreeMap<usize, super::fit::Sizes>,
    pub redistribute: std::collections::BTreeSet<usize>,
    /// The scale chosen for the pictures of a frame, and who asked for it.
    pub pictures: BTreeMap<usize, (f64, usize)>,
    /// The boxes of the page while the drawing of its template is solved.
    pub settled: Option<Settled>,
}
impl Sizing {
    pub fn short(&self, input: &super::Prepared, k: usize, boxes: &Boxes) -> bool {
        let format = &input.formats[k];
        let mode = format.body.writing;
        boxes.missing(k) > 0.5
            || self.heights[k] - super::fit::padding(format) - mode.depth(format.column(boxes.rects[k], 0)) > 0.5
            || self.turn.as_ref().is_some_and(|t| t.squeezes(input, k, boxes))
    }
    pub fn hidden(&self, k: usize) -> bool {
        self.turn.as_ref().is_some_and(|t| t.hidden.contains(&k))
    }
    pub fn leaving(&self, k: usize) -> bool {
        self.settled.is_none() && self.turn.as_ref().is_some_and(|t| t.leaving.contains(&k))
    }
    fn width(&self, index: usize, room: f64) -> f64 {
        self.widths.get(&index).map_or(room, |w| w.min(room))
    }
    fn height(&self, index: usize) -> f64 {
        let own = self.turned.get(&index).or_else(|| self.heights.get(index));
        own.copied().unwrap_or_default()
    }
}
/// The boxes that a page came to, on the axes of its template.
#[derive(Clone)]
pub(super) struct Settled {
    pub frames: Vec<Rect>,
    pub modules: Vec<Option<Rect>>,
}
#[derive(Clone, Default)]
pub(super) struct Boxes {
    pub linked: BTreeMap<usize, super::fit::Sizes>,
    pub rects: Vec<Rect>,
    pub short: BTreeMap<usize, f64>,
    pub clipped: BTreeMap<usize, usize>,
    /// The frames cut at the foot of a track of modules, before the cut and
    /// on the axes of the template.
    pub uncut: BTreeMap<usize, Rect>,
    pub modules: Vec<Option<Rect>>,
    /// Groups by name, in the axes of the template.
    pub groups: Box<[(std::sync::Arc<str>, Rect)]>,
    pub first: usize,
    pub next: Option<usize>,
    pub omitted: Vec<bool>,
    /// Frames that take no room on this sheet.
    pub hidden: std::collections::BTreeSet<usize>,
    pub drawn: super::fit::Drawn,
}
impl Boxes {
    /// The boxes of a page added for a story, which has none of the modules.
    pub fn later(&self, design: &Template) -> Self {
        let mut next = self.clone();
        next.omitted.resize(design.frames().len(), false);
        for k in design.instances().iter().flat_map(|m| m.frames()) {
            next.omitted[k] = true;
        }
        next.first = design.instances().len();
        next.next = None;
        next.modules.fill(None);
        next
    }
    pub fn skip(&self, k: usize) -> bool {
        self.omitted.get(k).copied().unwrap_or(false)
    }
    pub fn missing(&self, index: usize) -> f64 {
        self.short.get(&index).copied().unwrap_or_default()
    }
}

fn distribute(sizes: &mut [f64], weights: &[f64], limits: &[f64], amount: f64, eps: f64) {
    let sign = amount.signum();
    let mut left = amount.abs();
    for _ in 0..sizes.len() {
        if left <= eps {
            break;
        }
        let weight = (0..sizes.len()).filter(|&i| (limits[i] - sizes[i]) * sign > eps).map(|i| weights[i]).sum::<f64>();
        if weight <= 0. {
            break;
        }
        let share = left / weight;
        let mut used = 0.;
        for (i, size) in sizes.iter_mut().enumerate() {
            let room = ((limits[i] - *size) * sign).max(0.);
            if room <= eps {
                continue;
            }
            let part = room.min(share * weights[i]);
            *size += sign * part;
            used += part;
        }
        if used <= 1e-8 {
            break;
        }
        left -= used;
    }
}

fn row(
    areas: Areas,
    design: &Template,
    g: &Value,
    members: &[usize],
    bounds: Rect,
    placed: &mut [Option<Rect>],
    pins: &[Rect],
) {
    let flow = members.iter().copied().filter(|&i| design.frames()[i]["pin"] != true).collect::<Vec<_>>();
    if flow.is_empty() {
        return;
    }
    let px = |v: &Value, d| dim(v, areas.dpi, areas.em, d);
    let mut gap = px(&g["gap"], 0.);
    let mut widths = Vec::with_capacity(flow.len());
    let mut grow = Vec::with_capacity(flow.len());
    let mut max = Vec::with_capacity(flow.len());
    let mut row_height = 0.0f64;
    for &i in &flow {
        let f = &design.frames()[i];
        let own = placed[i].unwrap();
        let fill = f["height"] == "fill";
        widths.push(own.width);
        if !fill {
            row_height = row_height.max(own.height);
        }
        grow.push(f["grow"].as_f64().unwrap_or_default().max(if fill { 1. } else { 0. }));
        max.push(px(&f["maxWidth"], f64::INFINITY).max(px(&f["minWidth"], 0.)));
    }
    let room = bounds.width - gap * (flow.len() - 1) as f64;
    let mut cursor = bounds.x;
    if declared(g) {
        row_height = bounds.height;
        let spare = room - widths.iter().sum::<f64>();
        if spare > 0. {
            distribute(&mut widths, &grow, &max, spare, 1e-8);
        }
        let rest = room - widths.iter().sum::<f64>();
        if pins.is_empty() && rest > 0. {
            match g["align"].as_str() {
                Some("end") => cursor += rest,
                Some("center") => cursor += rest / 2.,
                Some("space-between") if flow.len() > 1 => gap += rest / (flow.len() - 1) as f64,
                _ => (),
            }
        }
    }
    for (i, width) in flow.into_iter().zip(widths) {
        let f = &design.frames()[i];
        let r = placed[i].as_mut().unwrap();
        r.width = width;
        r.y = bounds.y;
        r.height = if f["height"].is_string() {
            row_height.min(px(&f["maxHeight"], f64::INFINITY)).max(px(&f["minHeight"], 0.))
        } else {
            r.height.min(row_height)
        };
        for _ in 0..pins.len() {
            let before = cursor;
            for pin in pins {
                if r.y < pin.bottom()
                    && r.bottom() > pin.y
                    && cursor - gap < pin.right()
                    && cursor + width + gap > pin.x
                {
                    cursor = cursor.max(pin.right() + gap);
                }
            }
            if before == cursor {
                break;
            }
        }
        r.x = cursor;
        cursor += width + gap;
    }
}

pub(super) fn solve(areas: Areas, design: &Template, sizing: &Sizing, fit: impl Fn(&Value, &mut Rect)) -> Boxes {
    let mut solver = Solver {
        design,
        sizing,
        fit: &fit,
        short: BTreeMap::new(),
        clipped: BTreeMap::new(),
        uncut: BTreeMap::new(),
        drift: Default::default(),
        pins: Vec::new(),
        placed: vec![None; design.frames().len()],
        groups: BTreeMap::new(),
        modules: vec![None; design.instances().len()],
        next: None,
    };
    for step in design.order() {
        solver.step(areas, step);
    }
    let mut omitted = vec![];
    if sizing.first_module != 0 || solver.next.is_some() {
        // Only active instances have frames on a continuation. Ordinary
        // page content is owned by the first leaf.
        // A story that goes on beside them keeps the frames of the page.
        omitted = vec![sizing.first_module != 0 && sizing.turn.is_none(); design.frames().len()];
        for (i, m) in design.instances().iter().enumerate() {
            let skip = i < sizing.first_module || solver.next.is_some_and(|j| i >= j);
            for k in m.frames() {
                omitted[k] = skip;
            }
        }
        solver.short.retain(|&k, _| !omitted[k]);
    }
    Boxes {
        first: sizing.first_module,
        next: solver.next,
        omitted,
        hidden: Default::default(),
        drawn: Default::default(),
        rects: solver.placed.into_iter().map(Option::unwrap_or_default).collect(),
        short: solver.short,
        clipped: solver.clipped,
        uncut: solver.uncut,
        linked: BTreeMap::new(),
        modules: solver.modules,
        groups: solver.groups.into_iter().map(|(name, r)| (name.into(), r)).collect(),
    }
}

struct Solver<'a> {
    design: &'a Template,
    sizing: &'a Sizing,
    fit: &'a dyn Fn(&Value, &mut Rect),
    short: BTreeMap<usize, f64>,
    clipped: BTreeMap<usize, usize>,
    uncut: BTreeMap<usize, Rect>,
    /// From the settled place of the module being drawn to its own.
    drift: crate::Point,
    pins: Vec<Rect>,
    placed: Vec<Option<Rect>>,
    groups: BTreeMap<&'a str, Rect>,
    modules: Vec<Option<Rect>>,
    next: Option<usize>,
}
impl Solver<'_> {
    fn step(&mut self, areas: Areas, step: &crate::composed::Step) {
        let design = self.design;
        let sizing = self.sizing;
        let fit = self.fit;
        let group = step.group.and_then(|k| design.groups().get(k));
        let own = group.filter(|g| declared(g)).map(|g| {
            let target = design.reference(areas, &self.placed, g);
            areas.place(g, &design.settings()["grid"], target, None, |_| 0.)
        });
        if let Some(k) = step.group
            && design.groups()[k]["modules"] == true
        {
            self.modules(areas, k, own);
            return;
        }
        let Self { placed, groups, short, pins, .. } = self;
        if let Some(settled) = sizing.settled.as_ref().filter(|_| group.is_some_and(|g| g["kind"] == "grid")) {
            // The cells of a grid are the drawing of its template.
            let cell = |i: usize| {
                let r = settled.frames[i];
                Rect { x: r.x + self.drift.x, y: r.y + self.drift.y, ..r }
            };
            for &i in &step.frames {
                placed[i] = Some(cell(i));
            }
            let bounds = own.or_else(|| step.frames.iter().map(|&i| cell(i)).reduce(Rect::union));
            if let (Some(name), Some(bounds)) = (group.and_then(|g| g["name"].as_str()), bounds) {
                groups.insert(name, bounds);
            }
            return;
        }
        let simple = group.is_some_and(|g| g["kind"] != "grid");
        let active;
        let mut members = step.frames.as_ref();
        if group.is_some() && sizing.turn.is_some() && members.iter().any(|&i| sizing.hidden(i)) {
            active = members.iter().copied().filter(|&i| !sizing.hidden(i)).collect::<Vec<_>>();
            members = &active;
        }
        let order = step.group.filter(|&k| design.groups()[k]["kind"] == "grid").map(|k| design.grid_order(k, members));
        // A self-contained, declared grid reads none of the provisional
        // frame boxes. External anchors, implicit areas and hidden cells
        // still need those boxes before the first row is measured.
        let direct =
            own.is_some() && members.len() == step.frames.len() && order.as_deref().is_some_and(|o| o.independent);
        if !direct {
            let lead = step
                .frames
                .first()
                .copied()
                .filter(|&k| sizing.hidden(k))
                .map(|k| &design.frames()[k])
                .filter(|f| f["placement"].is_object());
            for &i in &step.frames {
                let frame = &design.frames()[i];
                let collapsed = sizing.hidden(i);
                let anchor = lead.filter(|_| members.first() == Some(&i) && !declared(frame)).unwrap_or(frame);
                let to = anchor["placement"]["anchor"]["to"].as_str().and_then(|s| s.strip_prefix('#'));
                let reference =
                    to.and_then(|n| groups.get(n)).copied().or_else(|| design.reference(areas, placed, anchor));
                // An unpositioned child inherits its group's containing area.
                // Explicit anchors and grid references retain the sheet axes.
                let ctx = if simple && !collapsed && !declared(anchor) {
                    Areas { area: own.unwrap_or(areas.area), ..areas }
                } else {
                    areas
                };
                let mut grown;
                let measured = if let Some(&floor) = sizing.grown.get(&i) {
                    grown = frame.clone();
                    grown["height"] = Value::from("auto");
                    grown["minHeight"] = serde_json::json!({"unit":"px","value":floor});
                    &grown
                } else {
                    frame
                };
                // A pinned frame keeps the least height that it declares.
                let least = !collapsed && frame["pin"] == true && frame["minHeight"].is_object();
                let mut original = ctx.member(
                    measured,
                    &design.settings()["grid"],
                    reference,
                    Some(&mut |room| sizing.width(i, room)),
                    |_| if least { 0. } else { sizing.height(i) },
                    (&anchor["placement"], collapsed),
                );
                if group.is_none() || simple {
                    fit(frame, &mut original);
                }
                if !collapsed && frame["pin"] == true {
                    pins.push(original);
                }
                placed[i] = Some(original);
            }
        }
        let (Some(g), Some(group_id)) = (group, step.group) else { return };
        let r = if let Some(bounds) = own {
            if members.is_empty() {
                return;
            }
            bounds
        } else {
            let first = members.iter().find(|&&i| design.frames()[i]["pin"] != true).or_else(|| members.first());
            let Some(first) = first.and_then(|&i| placed[i]) else { return };
            Rect::new(first.x, first.y, (areas.area.right() - first.x).max(0.), (areas.area.bottom() - first.y).max(0.))
        };
        if let Some(order) = order {
            grid::Grid { design, areas, sizing }.solve(g, &order, r, placed, |i| {
                self.clipped.insert(i, group_id);
            });
        } else if g["kind"] == "row" {
            row(areas, design, g, members, r, placed, pins);
        } else if let Some(group) = step.group {
            stack::Context { areas, template: design, sizing, pins }.stack(group, members, r, placed, short);
        }
        if !simple {
            for &i in members {
                if let Some(rect) = &mut placed[i] {
                    fit(&design.frames()[i], rect);
                }
            }
        }
        if let Some(name) = g["name"].as_str() {
            let bounds = own.or_else(|| members.iter().filter_map(|&i| placed[i]).reduce(Rect::union));
            groups.insert(name, bounds.unwrap_or(r));
        }
    }
}
