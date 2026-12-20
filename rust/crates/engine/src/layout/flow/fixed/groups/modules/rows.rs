//! Resolve widths before shaping and lay nested groups without recursing
//! on author-specified depth. A stack contributes rows to its parent.
//! A nested group inside a row or grid occupies one of that row's cells.
use crate::{
    Rect,
    composed::{Areas, Instance, Template},
    style::dim,
};
use serde_json::Value;

#[derive(Clone, Copy)]
pub(super) enum Body {
    Module(usize),
    Group(usize),
}

pub(super) struct Cell {
    pub body: Body,
    pub x: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Align {
    Start,
    Center,
    End,
    Stretch,
}

pub(super) struct Row {
    pub gap: f64,
    pub align: Align,
    pub cells: Vec<Cell>,
    pub height: f64,
    pub bottom: f64,
}

#[derive(Default)]
pub(super) struct Rows {
    pub lists: Vec<Vec<usize>>,
    pub rows: Vec<Row>,
}

// A consecutive run in a named child group, or one instance.
#[derive(Clone, Copy)]
struct Part<'a> {
    child: Option<usize>,
    ids: &'a [usize],
}
fn parts<'a>(instances: &[Instance], mut ids: &'a [usize], level: usize) -> Vec<Part<'a>> {
    let mut out = vec![];
    while let Some(&first) = ids.first() {
        let child = instances[first].path.get(level).copied();
        let count = match child {
            Some(g) => ids.iter().take_while(|&&id| instances[id].path.get(level) == Some(&g)).count(),
            None => 1,
        };
        out.push(Part { child, ids: &ids[..count] });
        ids = &ids[count..];
    }
    out
}

#[derive(Clone, Copy)]
struct Space {
    x: f64,
    width: f64,
}

#[derive(Clone, Copy)]
struct Work<'a> {
    target: usize,
    level: usize,
    part: Part<'a>,
    space: Space,
    before: f64,
}

struct Plan<'a> {
    areas: Areas,
    instances: &'a [Instance],
    definitions: &'a [Value],
}
impl Plan<'_> {
    fn px(&self, v: &Value, d: f64) -> f64 {
        dim(v, self.areas.dpi, self.areas.em, d)
    }

    fn width(&self, part: &Part<'_>, total: f64) -> Option<f64> {
        if part.child.is_some() {
            return None;
        }
        let w = &self.definitions[part.ids[0]]["width"];
        if !w.is_object() {
            return None;
        }
        Some(w["percent"].as_f64().map_or_else(|| self.px(w, 0.), |p| total * p / 100.))
    }

    fn across(&self, items: &[Part<'_>], space: Space, gap: f64) -> Vec<Space> {
        let widths = items.iter().map(|p| self.width(p, space.width)).collect::<Vec<_>>();
        let spare = space.width - (widths.iter().flatten().sum::<f64>() + gap * items.len().saturating_sub(1) as f64);
        let weights = items
            .iter()
            .zip(&widths)
            .map(|(item, width)| {
                let m = &self.definitions[item.ids[0]];
                if spare < 0. {
                    m["shrink"].as_f64().unwrap_or_default() * width.unwrap_or_default()
                } else if item.child.is_some() {
                    1.
                } else {
                    m["grow"].as_f64().unwrap_or_default().max(if width.is_none() { 1. } else { 0. })
                }
            })
            .collect::<Vec<_>>();
        let sum = weights.iter().sum::<f64>();
        let mut x = space.x;
        widths
            .into_iter()
            .zip(weights)
            .map(|(w, weight)| {
                let extra = if sum > 0. { spare * weight / sum } else { 0. };
                let width = (w.unwrap_or_default() + extra).max(0.);
                let cell = Space { x, width };
                x += width + gap;
                cell
            })
            .collect()
    }
}
impl Rows {
    pub(super) fn first(&self, mut row: usize) -> usize {
        loop {
            match self.rows[row].cells[0].body {
                Body::Module(id) => return id,
                Body::Group(k) => row = self.lists[k][0],
            }
        }
    }

    fn push(&mut self, target: usize, gap: f64, align: Align, cells: Vec<Cell>) {
        self.lists[target].push(self.rows.len());
        self.rows.push(Row { cells, gap, align, height: 0., bottom: 0. });
    }
    pub fn new(areas: Areas, template: &Template, root: usize, ids: &[usize], bounds: Rect) -> Self {
        let plan = Plan {
            areas,
            instances: template.instances(),
            definitions: template.settings()["modules"].as_array().map(Vec::as_slice).unwrap_or_default(),
        };
        let mut result = Self::default();
        result.lists.push(vec![]);
        let mut jobs = vec![Work {
            target: 0,
            level: 0,
            before: 0.,
            part: Part { child: Some(root), ids },
            space: Space { x: bounds.x, width: bounds.width },
        }];
        while let Some(work) = jobs.pop() {
            let Work { target, part, level, space, before } = work;
            let Some(k) = part.child else {
                let cell = Cell {
                    body: Body::Module(part.ids[0]),
                    x: space.x,
                    width: plan.width(&part, space.width).unwrap_or(space.width),
                    height: 0.,
                };
                result.push(target, before, Align::Start, vec![cell]);
                continue;
            };
            let group = &template.groups()[k];
            let gap = plan.px(&group["gap"], 0.);
            let items = parts(plan.instances, part.ids, level);
            let grid = group["kind"] == "grid";
            if !grid && group["kind"] != "row" {
                for (i, &item) in items.iter().enumerate().rev() {
                    jobs.push(Work { part: item, level: level + 1, before: if i == 0 { before } else { gap }, ..work });
                }
                continue;
            }
            let align = match group["rowAlign"].as_str() {
                Some("start") => Align::Start,
                Some("center") => Align::Center,
                Some("end") => Align::End,
                _ => Align::Stretch,
            };
            let cols =
                if grid { (group["columns"].as_f64().unwrap_or(1.) as usize).max(1) } else { items.len().max(1) };
            let dx = plan.px(&group["columnGap"], gap);
            let dy = plan.px(&group["rowGap"], gap);
            let col = ((space.width - dx * (cols - 1) as f64) / cols as f64).max(1.);
            let widths = (!grid).then(|| plan.across(&items, space, gap));
            for (r, chunk) in items.chunks(cols).enumerate() {
                let mut cells = Vec::with_capacity(chunk.len());
                for (i, &part) in chunk.iter().enumerate() {
                    let cell = widths
                        .as_ref()
                        .map_or_else(|| Space { x: space.x + i as f64 * (col + dx), width: col }, |w| w[i]);
                    let body = if part.child.is_some() {
                        let target = result.lists.len();
                        result.lists.push(vec![]);
                        jobs.push(Work { target, part, level: level + 1, space: cell, before: 0. });
                        Body::Group(target)
                    } else {
                        Body::Module(part.ids[0])
                    };
                    cells.push(Cell { body, x: cell.x, width: cell.width, height: 0. });
                }
                result.push(target, if r == 0 { before } else { dy }, align, cells);
            }
        }
        result
    }
}
