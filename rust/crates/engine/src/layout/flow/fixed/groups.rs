//! Resolve positions from measured content in the template's dependency
//! order. Inputs and outputs are indexed by the same frame array.
use crate::{
    Point, Rect,
    composed::{Areas, Template},
    style::dim,
};
use serde_json::Value;
use std::collections::BTreeMap;

fn declared(group: &Value) -> bool {
    group["placement"].is_object() || group["grid"].is_object()
}

mod modules;
mod stack;
#[derive(Default)]
pub(super) struct Sizing {
    pub heights: Vec<f64>,
    pub first_module: usize,
    pub turn: Option<Box<super::fit::continued::Turn>>,
    pub grown: BTreeMap<usize, f64>,
    pub redistribute: std::collections::BTreeSet<usize>,
}
impl Sizing {
    pub fn hidden(&self, k: usize) -> bool {
        self.turn.as_ref().is_some_and(|t| t.hidden.contains(&k))
    }
    pub fn leaving(&self, k: usize) -> bool {
        self.turn.as_ref().is_some_and(|t| t.leaving.contains(&k))
    }
    fn height(&self, index: usize) -> f64 {
        self.heights.get(index).copied().unwrap_or_default()
    }
}
pub(super) struct Boxes {
    pub rects: Vec<Rect>,
    pub short: BTreeMap<usize, f64>,
    pub modules: Vec<Option<Rect>>,
    pub first: usize,
    pub next: Option<usize>,
    pub omitted: Vec<bool>,
}
impl Boxes {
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

fn cells(g: &Value, design: &Template, members: &[usize]) -> Vec<Vec<usize>> {
    if let Some(items) = g["items"].as_array() {
        let by_name =
            members.iter().filter_map(|&i| Some((design.frames()[i]["name"].as_str()?, i))).collect::<BTreeMap<_, _>>();
        items
            .iter()
            .map(|item| {
                item["frames"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|n| by_name.get(n.as_str()?).copied())
                    .collect::<Vec<_>>()
            })
            .filter(|cell| !cell.is_empty())
            .collect()
    } else {
        members.iter().map(|&i| vec![i]).collect()
    }
}
fn grid(areas: Areas, design: &Template, g: &Value, members: &[usize], box_: Rect, placed: &mut [Option<Rect>]) {
    let columns = (g["columns"].as_f64().unwrap_or(1.) as usize).max(1);
    let gap = dim(&g["gap"], areas.dpi, areas.em, 0.);
    let dx = dim(&g["columnGap"], areas.dpi, areas.em, gap);
    let dy = dim(&g["rowGap"], areas.dpi, areas.em, gap);
    let width = ((box_.width - (columns - 1) as f64 * dx) / columns as f64).max(1.);
    let mut y = box_.y;
    let cells = cells(g, design, members);
    for row in cells.chunks(columns) {
        let mut heights = vec![];
        let mut row_height = 0.0f64;
        for (i, cell) in row.iter().enumerate() {
            let x = box_.x + i as f64 * (width + dx);
            let start = placed[cell[0]].unwrap();
            let delta = Point::new(x - start.x, y - start.y);
            let mut height = 0.0f64;
            for &j in cell {
                let mut r = placed[j].unwrap().translate(delta);
                if j == cell[0] {
                    r.width = width;
                }
                height = height.max(r.bottom() - y);
                placed[j] = Some(r);
            }
            heights.push(height);
            row_height = row_height.max(height);
        }
        for (cell, h) in row.iter().zip(heights) {
            let extra = row_height - h;
            let shift = match g["rowAlign"].as_str() {
                Some("end") => extra,
                Some("center") => extra / 2.,
                Some("start") => 0.,
                _ => {
                    placed[cell[0]].as_mut().unwrap().height += extra;
                    0.
                }
            };
            for &i in cell {
                let r = placed[i].as_mut().unwrap();
                r.y = (r.y + shift).min(box_.bottom());
                r.height = r.height.min((box_.bottom() - r.y).max(0.));
            }
        }
        y += row_height + dy;
    }
}

pub(super) fn solve(areas: Areas, design: &Template, sizing: &Sizing, fit: impl Fn(&Value, &mut Rect)) -> Boxes {
    let mut solver = Solver {
        design,
        sizing,
        fit: &fit,
        short: BTreeMap::new(),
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
        omitted = vec![sizing.first_module != 0; design.frames().len()];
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
        rects: solver.placed.into_iter().map(Option::unwrap_or_default).collect(),
        short: solver.short,
        modules: solver.modules,
    }
}

struct Solver<'a> {
    design: &'a Template,
    sizing: &'a Sizing,
    fit: &'a dyn Fn(&Value, &mut Rect),
    short: BTreeMap<usize, f64>,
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
        let simple = group.is_some_and(|g| g["kind"] != "grid");
        let active;
        let mut members = step.frames.as_ref();
        if group.is_some() && sizing.turn.is_some() && members.iter().any(|&i| sizing.hidden(i)) {
            active = members.iter().copied().filter(|&i| !sizing.hidden(i)).collect::<Vec<_>>();
            members = &active;
        }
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
            let reference = to.and_then(|n| groups.get(n)).copied().or_else(|| design.reference(areas, placed, anchor));
            // An unpositioned child inherits its group's containing area.
            // Explicit anchors and grid references retain the sheet axes.
            let ctx = if simple && !collapsed && !declared(anchor) {
                Areas { area: own.unwrap_or(areas.area), ..areas }
            } else {
                areas
            };
            let mut original = ctx.member(
                frame,
                &design.settings()["grid"],
                reference,
                None,
                |_| sizing.height(i),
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
        let Some(g) = group else { return };
        let first = members.iter().find(|&&i| design.frames()[i]["pin"] != true).or_else(|| members.first());
        let Some(first) = first.and_then(|&i| placed[i]) else { return };
        let r = own.unwrap_or_else(|| {
            Rect::new(first.x, first.y, (areas.area.right() - first.x).max(0.), (areas.area.bottom() - first.y).max(0.))
        });
        if g["kind"] == "grid" {
            grid(areas, design, g, members, r, placed);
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
