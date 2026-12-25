//! Lay out the contents of an instance with the ordinary group solver.
//! Keep all frame indices page-relative. A trial only touches the slots
//! in the instance, even when the publication has many sibling modules.
mod rows;
use super::Solver;
use crate::{Rect, composed::Areas};
use rows::{Align, Body, Rows};
use serde_json::Value;

// A foot-dependent box follows a module's height, so using it to
// determine that height can make the first cell consume the sheet.
fn held(f: &Value) -> bool {
    let anchor = &f["placement"]["anchor"];
    f["height"] == "fill"
        || f["height"]["percent"].is_number()
        || (anchor["to"] == "container"
            && matches!(
                anchor["edge"].as_str(),
                Some(
                    "left"
                        | "center"
                        | "right"
                        | "start"
                        | "end"
                        | "bottom-left"
                        | "bottom"
                        | "bottom-right"
                        | "bottom-start"
                        | "bottom-end"
                )
            ))
}

#[derive(Clone, Copy)]
struct Placement {
    rect: Rect,
    cut: Option<f64>,
    stretch: Option<f64>,
}
impl Solver<'_> {
    /// Where the cells of a module lie while its template is drawn.
    fn follow(&mut self, id: usize, at: Rect) {
        let settled = self.sizing.settled.as_ref().and_then(|s| s.modules[id]);
        self.drift = settled.map_or_else(Default::default, |r| crate::Point { x: at.x - r.x, y: at.y - r.y });
    }

    fn measure(&mut self, areas: Areas, id: usize) -> f64 {
        let design = self.design;
        self.follow(id, areas.area);
        let instance = &design.instances()[id];
        let pins = self.pins.len();
        for step in &instance.steps {
            self.step(areas, step);
        }
        let mut reach = areas.area.y;
        let mut independent: Option<f64> = None;
        for step in &instance.steps {
            if let Some(group) = step.group
                && let Some(n) = design.groups()[group]["name"].as_str()
            {
                self.groups.remove(n);
            }
            for &k in &step.frames {
                self.short.remove(&k);
                self.clipped.remove(&k);
                if let Some(rect) = self.placed[k].take() {
                    reach = reach.max(rect.bottom());
                    if !held(&design.frames()[k]) {
                        independent = Some(independent.unwrap_or(areas.area.y).max(rect.bottom()));
                    }
                }
            }
        }
        self.drift = Default::default();
        self.pins.truncate(pins);
        independent.unwrap_or(reach) - areas.area.y
    }

    fn lay(&mut self, areas: Areas, id: usize, placement: Placement) -> f64 {
        let design = self.design;
        let instance = &design.instances()[id];
        let mut area = placement.rect;
        self.follow(id, area);
        let mut bottom = if placement.stretch.is_some() { area.bottom() } else { area.y };
        for step in &instance.steps {
            self.step(Areas { area, ..areas }, step);
            for &k in &step.frames {
                let Some(r) = &mut self.placed[k] else { continue };
                let f = &design.frames()[k];
                if let Some(old) = placement.stretch
                    && (r.bottom() - old).abs() <= 0.5
                    && area.bottom() - r.bottom() > 0.01
                    && f["height"] == "auto"
                    && f["width"] != "auto"
                    && f["pin"] != true
                    && !held(f)
                {
                    r.height = area.bottom() - r.y;
                }
                if let Some(foot) = placement.cut.filter(|_| self.sizing.settled.is_none())
                    && r.bottom() > foot + 0.5
                {
                    self.clipped.insert(k, instance.root);
                    self.uncut.insert(k, *r);
                    r.y = r.y.min(foot);
                    r.height = (foot - r.y).max(0.);
                }
                bottom = bottom.max(r.bottom());
            }
        }
        self.drift = Default::default();
        area.height = bottom - area.y;
        self.modules[id] = Some(area);
        self.gather(id, area);
        bottom
    }

    // When the first part of a track clips but still holds all of
    // its text, there is nothing to send. Once a later cell overflows,
    // start the next sheet at the first whole row that did not fit.
    fn transfer(&mut self, ids: &[usize], first: usize) {
        let instances = self.design.instances();
        let short = ids.iter().copied().skip_while(|&id| id < first).any(|id| {
            instances[id].frames().any(|k| self.sizing.height(k) > self.placed[k].map_or(0., |r| r.height) + 0.5)
        });
        if !short {
            return;
        }
        self.next = Some(first);
        for &id in ids.iter().rev().take_while(|&&id| id >= first) {
            self.modules[id] = None;
            for k in instances[id].frames() {
                self.placed[k] = None;
                self.clipped.remove(&k);
                self.short.remove(&k);
            }
        }
        // References to groups nested inside this track see the union
        // of only the rows that were placed on this sheet.
        for &id in ids {
            for &idx in &instances[id].path {
                if let Some(name) = self.design.groups()[idx]["name"].as_str() {
                    self.groups.remove(name);
                }
            }
        }
        for &id in ids {
            if let Some(area) = self.modules[id] {
                self.gather(id, area);
            }
        }
    }

    fn gather(&mut self, id: usize, area: Rect) {
        let design = self.design;
        for &idx in &design.instances()[id].path {
            if let Some(n) = design.groups()[idx]["name"].as_str() {
                self.groups.entry(n).and_modify(|r| *r = r.union(area)).or_insert(area);
            }
        }
    }

    pub(super) fn modules(&mut self, areas: Areas, root: usize, own: Option<Rect>) {
        let design = self.design;
        let bounds = own.unwrap_or(areas.area);
        let ids = design
            .instances()
            .iter()
            .enumerate()
            .skip(self.sizing.first_module)
            .filter(|(_, instance)| instance.root == root && !instance.steps.is_empty())
            .map(|(i, _)| i)
            .collect::<Vec<_>>();
        let mut plan = Rows::new(areas, design, root, &ids, bounds);
        let can_move = !self.sizing.final_module_turn
            && self.sizing.settled.is_none()
            && !design.spread()
            && self.sizing.turn.is_none()
            && !self.sizing.heights.is_empty()
            && design.groups()[root]["overflow"]["continueIn"] == "next-page";
        let mut candidate = None;
        let mut y = bounds.y;
        let mut work = vec![];
        for i in 0..plan.lists[0].len() {
            let index = plan.lists[0][i];
            y += plan.rows[index].gap;
            let position = Position { areas, foot: bounds.bottom(), row: index, y };
            plan.visit(self, &mut work, position, Pass::Measure);
            let fits = y + plan.rows[index].height <= bounds.bottom() + 0.5;
            if !fits && can_move && i > 0 && candidate.is_none() {
                candidate = Some(plan.first(index));
            }
            plan.visit(self, &mut work, position, Pass::Place { fits });
            y = plan.rows[index].bottom;
        }
        if let Some(first) = candidate {
            self.transfer(&ids, first);
        }
        if let Some(n) = design.groups()[root]["name"].as_str() {
            let occupied = own.or_else(|| ids.iter().filter_map(|&id| self.modules[id]).reduce(Rect::union));
            self.groups.insert(n, occupied.unwrap_or(Rect { height: 0., ..bounds }));
        }
    }
}

#[derive(Clone, Copy)]
enum Pass {
    Measure,
    Place { fits: bool },
}

#[derive(Clone, Copy)]
struct Position {
    areas: Areas,
    foot: f64,
    row: usize,
    y: f64,
}

// Each child run advances its own cursor. Only its last row commits
// the measured cell height or the final foot to the containing row.
enum Event {
    Enter { row: usize, top: f64 },
    Cell { row: usize, index: usize, top: f64 },
    Resume { row: usize, index: usize, top: f64, group: usize, child: usize },
}
impl Rows {
    fn record(&mut self, pass: Pass, row: usize, index: usize, top: f64, bottom: f64) {
        let line = &mut self.rows[row];
        line.bottom = line.bottom.max(bottom);
        if matches!(pass, Pass::Measure) {
            let h = (bottom - top).max(0.);
            line.cells[index].height = h;
            line.height = line.height.max(h);
        }
    }

    fn visit(&mut self, solver: &mut Solver<'_>, work: &mut Vec<Event>, pos: Position, pass: Pass) {
        work.push(Event::Enter { row: pos.row, top: pos.y });
        while let Some(event) = work.pop() {
            match event {
                Event::Enter { row, top } => {
                    let line = &mut self.rows[row];
                    line.bottom = top;
                    for index in (0..line.cells.len()).rev() {
                        work.push(Event::Cell { row, index, top });
                    }
                }
                Event::Cell { row, index, top } => {
                    let line = &self.rows[row];
                    let cell = &line.cells[index];
                    let spare = line.height - cell.height;
                    let align = matches!(pass, Pass::Place { fits: true }) && line.cells.len() > 1;
                    let shift = if align && spare > 0.01 {
                        match line.align {
                            Align::Center => spare / 2.,
                            Align::End => spare,
                            _ => 0.,
                        }
                    } else {
                        0.
                    };
                    let y = top + shift;
                    let id = match cell.body {
                        Body::Module(id) => id,
                        Body::Group(group) => {
                            if let Some(&next) = self.lists[group].first() {
                                work.push(Event::Resume { row, index, top: y, group, child: 0 });
                                work.push(Event::Enter { row: next, top: y });
                            }
                            continue;
                        }
                    };
                    let mut rect = Rect::new(cell.x, y, cell.width, (pos.foot - y).max(0.));
                    let bottom = match pass {
                        Pass::Measure => y + solver.measure(Areas { area: rect, ..pos.areas }, id),
                        Pass::Place { fits } => {
                            let stretch = align && line.align == Align::Stretch;
                            if fits {
                                rect.height = if stretch { line.height } else { cell.height };
                            }
                            let placement = Placement {
                                rect,
                                cut: (!fits).then_some(pos.foot),
                                stretch: stretch.then_some(y + cell.height),
                            };
                            solver.lay(pos.areas, id, placement)
                        }
                    };
                    self.record(pass, row, index, y, bottom);
                }
                Event::Resume { row, index, top, group, child } => {
                    let children = &self.lists[group];
                    let bottom = self.rows[children[child]].bottom;
                    if let Some(&next) = children.get(child + 1) {
                        work.push(Event::Resume { row, index, top, group, child: child + 1 });
                        work.push(Event::Enter { row: next, top: bottom + self.rows[next].gap });
                    } else {
                        self.record(pass, row, index, top, bottom);
                    }
                }
            }
        }
    }
}
