//! Resolve one occurrence at a time. Its main rectangle defines the
//! column, including when a later member points to an earlier one.
use super::Sizing;
use crate::{
    Point, Rect,
    composed::{Areas, GridAnchor, GridMember, GridOrder, Template},
    style::dim,
};
use serde_json::Value;

pub(super) struct Grid<'a> {
    pub design: &'a Template,
    pub areas: Areas,
    pub sizing: &'a Sizing,
}
struct Reach {
    above: f64,
    below: f64,
}
impl Grid<'_> {
    fn px(&self, v: &Value, d: f64) -> f64 {
        dim(v, self.areas.dpi, self.areas.em, d)
    }
    fn height(&self, k: usize) -> f64 {
        let frame = &self.design.frames()[k];
        let h = &frame["height"];
        let natural = if h == "auto" {
            self.sizing.height(k)
        } else if let Some(p) = h["percent"].as_f64() {
            self.areas.area.height * p / 100.
        } else {
            self.px(h, 0.)
        };
        natural.min(self.px(&frame["maxHeight"], f64::INFINITY)).max(self.px(&frame["minHeight"], 0.))
    }

    fn lay(&self, cell: &[GridMember], main: Rect, placed: &mut [Option<Rect>]) -> Reach {
        let design = self.design;
        let grid = &design.settings()["grid"];
        let mut reach = Reach { above: 0., below: main.height };
        placed[cell[0].index] = Some(main);
        if cell.len() == 1 {
            return reach;
        }
        let column = Areas { area: Rect { x: main.x, width: main.width, ..self.areas.area }, ..self.areas };
        let mut translation = None;
        for member in &cell[1..] {
            let idx = member.index;
            let frame = &design.frames()[idx];
            let local = matches!(member.anchor, GridAnchor::Local(_));
            let context = if local { column } else { self.areas };
            let target = match member.anchor {
                GridAnchor::Local(k) => placed[k].or_else(|| design.reference(context, placed, frame)),
                GridAnchor::External => design.reference(context, placed, frame),
                GridAnchor::Relative => None,
            };
            let mut r = context.place(frame, grid, target, Some(&mut |room| self.sizing.width(idx, room)), |_| {
                self.sizing.height(idx)
            });
            if member.anchor == GridAnchor::Relative {
                let delta = translation.get_or_insert_with(|| {
                    let primary = &design.frames()[cell[0].index];
                    let original =
                        self.areas.place(primary, grid, design.reference(self.areas, placed, primary), None, |_| 0.);
                    Point::new(main.x - original.x, main.y - original.y)
                });
                r = r.translate(*delta);
            }
            if member.anchor != GridAnchor::External {
                reach.above = reach.above.max(main.y - r.y);
                reach.below = reach.below.max(r.bottom() - main.y);
            }
            placed[idx] = Some(r);
        }
        reach
    }

    pub fn solve(
        &self,
        g: &Value,
        order: &GridOrder,
        bounds: Rect,
        placed: &mut [Option<Rect>],
        mut clip: impl FnMut(usize),
    ) {
        let columns = (g["columns"].as_f64().unwrap_or(1.) as usize).max(1);
        let gap = self.px(&g["gap"], 0.);
        let dx = self.px(&g["columnGap"], gap);
        let dy = self.px(&g["rowGap"], gap);
        let width = ((bounds.width - (columns - 1) as f64 * dx) / columns as f64).max(1.);
        let mut y = bounds.y;
        let mut measured = Vec::with_capacity(order.cells.len().min(columns));
        for row in order.cells.chunks(columns) {
            measured.clear();
            let (mut above, mut below) = (0f64, 0f64);
            for (i, range) in row.iter().enumerate() {
                let cell = &order.members[range.clone()];
                let x = bounds.x + i as f64 * (width + dx);
                let main = Rect::new(x, 0., width, self.height(cell[0].index));
                let reach = self.lay(cell, main, placed);
                above = above.max(reach.above);
                below = below.max(reach.below);
                measured.push((main, reach.below));
            }
            let fits = y + above + below <= bounds.bottom() + 0.5;
            for (range, &(mut main, reach)) in row.iter().zip(&measured) {
                let cell = &order.members[range.clone()];
                main.y = y + above;
                let spare = below - reach;
                let first = &self.design.frames()[cell[0].index];
                if spare > 0.01 {
                    match g["rowAlign"].as_str() {
                        Some("end") => main.y += spare,
                        Some("center") => main.y += spare / 2.,
                        Some("start") => {}
                        _ if first["height"] == "auto" || first["height"] == "fill" => {
                            main.height = (main.height + spare).min(self.px(&first["maxHeight"], f64::INFINITY));
                        }
                        _ => {}
                    }
                }
                self.lay(cell, main, placed);
                if !fits {
                    let foot = bounds.bottom();
                    for member in cell {
                        let k = member.index;
                        if let Some(r) = &mut placed[k] {
                            if r.bottom() > foot + 0.5 {
                                clip(k);
                            }
                            let end = r.bottom().min(foot);
                            r.y = r.y.min(foot);
                            r.height = (end - r.y).max(0.);
                        }
                    }
                }
            }
            y += above + below + dy;
        }
    }
}
