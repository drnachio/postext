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

fn distribute(sizes: &mut [f64], weights: &[f64], limits: &[f64], amount: f64) {
    let sign = amount.signum();
    let mut left = amount.abs();
    for _ in 0..sizes.len() {
        if left <= 1e-8 {
            break;
        }
        let weight =
            (0..sizes.len()).filter(|&i| (limits[i] - sizes[i]) * sign > 1e-8).map(|i| weights[i]).sum::<f64>();
        if weight <= 0. {
            break;
        }
        let share = left / weight;
        let mut used = 0.;
        for (i, size) in sizes.iter_mut().enumerate() {
            let room = ((limits[i] - *size) * sign).max(0.);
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

fn stack(areas: Areas, design: &Template, g: &Value, members: &[usize], box_: Rect, placed: &mut [Option<Rect>]) {
    let flow = members.iter().copied().filter(|&i| design.frames()[i]["pin"] != true).collect::<Vec<_>>();
    if flow.is_empty() {
        return;
    }
    let pins = members
        .iter()
        .copied()
        .filter(|&i| design.frames()[i]["pin"] == true)
        .filter_map(|i| placed[i])
        .collect::<Vec<_>>();
    let row = g["kind"] == "row";
    let main = if row { "Width" } else { "Height" };
    let px = |v: &Value, d| dim(v, areas.dpi, areas.em, d);
    let mut gap = px(&g["gap"], 0.);
    let mut sizes = vec![];
    let mut max = vec![];
    let mut min = vec![];
    let mut grow = vec![];
    let mut tiers = vec![];
    let mut shrink = vec![];
    let mut row_height = 0.0f64;
    let low = format!("min{main}");
    let high = format!("max{main}");
    for &i in &flow {
        let frame = &design.frames()[i];
        let own = placed[i].unwrap();
        let lower = px(&frame[&low], 0.);
        let fill = frame["height"] == "fill";
        let size = if row {
            own.width
        } else if fill {
            lower
        } else {
            own.height
        };
        sizes.push(size);
        row_height = row_height.max(if fill { 0. } else { own.height });
        min.push(lower);
        max.push(px(&frame[&high], f64::INFINITY).max(lower));
        grow.push(frame["grow"].as_f64().unwrap_or_default().max(if fill { 1. } else { 0. }));
        let priority = frame["priority"].as_f64().unwrap_or_default();
        let weight = frame["shrink"].as_f64().unwrap_or_default();
        if weight > 0. {
            tiers.push(priority)
        }
        shrink.push((priority, weight));
    }
    let limit = if row { box_.width } else { box_.height };
    let room = limit - gap * (flow.len() - 1) as f64;
    let elastic = !declared(g);
    let mut spare = room - sizes.iter().sum::<f64>();
    if spare < 0. && !row {
        tiers.sort_by(f64::total_cmp);
        tiers.dedup();
        for tier in tiers {
            let weights = shrink.iter().map(|&(p, w)| if p == tier { w } else { 0. }).collect::<Vec<_>>();
            distribute(&mut sizes, &weights, &min, spare);
            spare = room - sizes.iter().sum::<f64>();
            if spare >= 0. {
                break;
            }
        }
        for k in (0..flow.len()).rev() {
            if spare >= 0. {
                break;
            }
            let frame = &design.frames()[flow[k]];
            if !frame["height"].is_string() && min[k] <= 0. {
                continue;
            }
            let part = (-spare).min((sizes[k] - min[k]).max(0.));
            sizes[k] -= part;
            spare += part;
        }
    }
    if spare > 0. && !elastic {
        distribute(&mut sizes, &grow, &max, spare);
        spare = room - sizes.iter().sum::<f64>();
    }
    let mut cursor = if row { box_.x } else { box_.y };
    if pins.is_empty() && spare > 0. && !elastic {
        match g["align"].as_str() {
            Some("end") => cursor += spare,
            Some("center") => cursor += spare / 2.,
            Some("space-between") if flow.len() > 1 => gap += spare / (flow.len() - 1) as f64,
            _ => (),
        }
    }
    for (k, &i) in flow.iter().enumerate() {
        let f = &design.frames()[i];
        let mut r = placed[i].unwrap();
        let advance = sizes[k];
        if row {
            r.width = advance;
            r.y = box_.y;
            let h = if elastic { row_height } else { box_.height };
            r.height = if f["height"].is_string() {
                h.min(px(&f["maxHeight"], f64::INFINITY)).max(px(&f["minHeight"], 0.))
            } else {
                r.height.min(h)
            };
        } else {
            r.height = advance
        }
        for _ in 0..=pins.len() {
            let before = cursor;
            for pin in &pins {
                let overlaps =
                    if row { r.y < pin.bottom() && r.bottom() > pin.y } else { r.x < pin.right() && r.right() > pin.x };
                let (lo, hi) = if row { (pin.x, pin.right()) } else { (pin.y, pin.bottom()) };
                if overlaps && cursor - gap < hi && cursor + advance + gap > lo {
                    cursor = cursor.max(hi + gap)
                }
            }
            if before == cursor {
                break;
            }
        }
        if row {
            r.x = cursor
        } else {
            r.y = cursor.min(box_.bottom());
            r.height = r.height.min((box_.bottom() - r.y).max(0.));
        }
        placed[i] = Some(r);
        cursor += advance + gap;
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

pub(super) fn solve(areas: Areas, design: &Template, heights: &[f64], fit: impl Fn(&Value, &mut Rect)) -> Vec<Rect> {
    let mut placed = vec![None; design.frames().len()];
    let mut groups = BTreeMap::new();
    for step in design.order() {
        let group = step.group.and_then(|k| design.groups().get(k));
        let own = group.filter(|g| declared(g)).map(|g| {
            let target = design.reference(areas, &placed, g);
            areas.place(g, &design.settings()["grid"], target, None, |_| 0.)
        });
        let simple = group.is_some_and(|g| g["kind"] != "grid" && g["modules"] != true);
        for &i in &step.frames {
            let frame = &design.frames()[i];
            let to = frame["placement"]["anchor"]["to"].as_str().and_then(|s| s.strip_prefix('#'));
            let reference = to.and_then(|n| groups.get(n)).copied().or_else(|| design.reference(areas, &placed, frame));
            // An unpositioned child inherits its group's containing area.
            // Explicit anchors and grid references retain the sheet axes.
            let ctx =
                if simple && !declared(frame) { Areas { area: own.unwrap_or(areas.area), ..areas } } else { areas };
            let mut original = ctx.place(frame, &design.settings()["grid"], reference, None, |_| {
                heights.get(i).copied().unwrap_or_default()
            });
            if group.is_none() || simple {
                fit(frame, &mut original);
            }
            placed[i] = Some(original);
        }
        let Some(g) = group else { continue };
        let first = step.frames.iter().find(|&&i| design.frames()[i]["pin"] != true).or_else(|| step.frames.first());
        let Some(first) = first.and_then(|&i| placed[i]) else { continue };
        let r = own.unwrap_or_else(|| {
            Rect::new(first.x, first.y, (areas.area.right() - first.x).max(0.), (areas.area.bottom() - first.y).max(0.))
        });
        if g["kind"] == "grid" {
            grid(areas, design, g, &step.frames, r, &mut placed);
        } else if g["modules"] != true {
            stack(areas, design, g, &step.frames, r, &mut placed);
        }
        if !simple {
            for &i in &step.frames {
                if let Some(rect) = &mut placed[i] {
                    fit(&design.frames()[i], rect);
                }
            }
        }
        if let Some(name) = g["name"].as_str() {
            let bounds = own.or_else(|| step.frames.iter().filter_map(|&i| placed[i]).reduce(Rect::union));
            groups.insert(name, bounds.unwrap_or(r));
        }
    }
    placed.into_iter().map(Option::unwrap_or_default).collect()
}
