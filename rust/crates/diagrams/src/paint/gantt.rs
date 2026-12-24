//! Gantt charts: the names of the tasks as the first column of a table,
//! under their sections, and their bars against an axis of dates. Days off
//! are shaded, done tasks are pale, active ones outlined, critical ones
//! ruled in their own colour. Milestones are diamonds.
use super::{
    charts::{label_face, painted, said, shade, widest},
    common::{color_at, face, head, title_room},
    dates::{DAY, Step, Unit, strftime},
    graph::{draw_lines, ground},
};
use crate::{
    Context, Notice, Painted, Problem,
    drawing::{Anchor, Drawing, Ink, Type, d, polygon, pt, rect},
    locale::civil,
    model::{Excludes, Gantt, Task},
    style::tint,
    text::{SetText, set},
};

/// The name of a task, or of the section before it.
struct Row<'a> {
    text: SetText,
    h: f64,
    /// `None` for the name of a section.
    task: Option<&'a Task>,
    section: Option<usize>,
}

/// Whether the day that starts at `day` is left out of the work.
fn is_off(day: f64, off: &Excludes) -> bool {
    off.weekdays.iter().any(|d| usize::from(*d) == civil(day).weekday) || off.dates.contains(&day)
}

pub(crate) fn paint(model: &Gantt, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let label = label_face(st);
    let bold = face(st, label.size, st.font.title_weight);
    let w = ctx.width;
    if model.tasks.is_empty() {
        ctx.warn_once(Notice::new(Problem::ChartDataMissing));
    }
    let indent = if model.sections.is_empty() { 0. } else { fs * 0.7 };
    let names = model.tasks.iter().map(|t| (ctx.measure)(&t.label, &label) + indent).fold(fs * 3., f64::max);
    let names_w = widest(names, &model.sections, &bold, ctx.measure).min(w * 0.38);
    let pad = fs * 0.45;
    let mut rows = Vec::new();
    let mut section = None;
    for task in &model.tasks {
        if section != Some(task.section) {
            section = Some(task.section);
            if let Some(name) = task.section.and_then(|s| model.sections.get(s)).filter(|n| !n.is_empty()) {
                let text = set(name, &bold, names_w, ctx.measure);
                rows.push(Row { h: text.height + pad * 1.6, text, task: None, section: task.section });
            }
        }
        let inside = names_w - if task.section.is_some() { indent } else { 0. };
        let text = set(&task.label, &label, inside, ctx.measure);
        rows.push(Row { h: (text.height + pad).max(fs * 1.45), text, task: Some(task), section: task.section });
    }

    let first = model.tasks.iter().map(|t| t.start).fold(f64::INFINITY, f64::min);
    let last = model.tasks.iter().map(|t| t.end).fold(f64::NEG_INFINITY, f64::max);
    let lo = if first.is_finite() { first } else { 0. };
    let hi = if last.is_finite() && last > lo { last } else { lo + DAY };
    let written = |at: f64, step: Step, i: usize| match said(&model.axis_format) {
        Some(format) => strftime(at, format, ctx.language),
        None => step.label(at, ctx.language, i == 0),
    };
    let sample = |step: Step| {
        let labels = step.ticks(lo, hi).into_iter().take(24).enumerate().map(|(i, t)| written(t, step, i));
        widest(fs, labels, &label, ctx.measure)
    };
    let x0 = names_w + fs * 0.9;
    // Half of the last label stands past the end of the plot.
    let x1 = (w - (sample(Step(Unit::Month, 1)) / 2.).min(fs * 2.) - fs * 0.3).max(x0 + fs * 6.);
    let plot_w = x1 - x0;
    let step = Step::read(model.tick_interval.as_deref())
        .unwrap_or_else(|| Step::fitting(lo, hi, plot_w, sample, fs * 0.9, model.has_time));
    let place = |t: f64| x0 + ((t - lo) / (hi - lo)) * plot_w;

    let mut dr = Drawing::new(&st.font.family);
    let title = model.title.as_deref().or(title);
    let axis_h = label.size * 1.9;
    let body_h = rows.iter().fold(0., |a, r| a + r.h);
    let h = title_room(ctx, title, w, st.font.weight) + axis_h + body_h + fs * 0.8;
    ground(&mut dr, st, w, h);
    let y0 = head(ctx, &mut dr, title, w, fs * 0.3) + axis_h;
    let y1 = y0 + body_h;

    // A band behind every second section.
    let mut y = y0;
    let mut band = None;
    let mut close = |band: Option<(f64, usize)>, end: f64| {
        if let Some((from, section)) = band.filter(|(_, section)| section % 2 == 1) {
            let fill = tint(color_at(ctx, section), 0.06);
            let ink = Ink { fill: Some(&fill), opacity: Some(0.9), ..Ink::default() };
            dr.path(rect(0., from, w, end - from, 0.), ink);
        }
    };
    for row in &rows {
        if let (None, Some(section)) = (row.task, row.section) {
            close(band.replace((y, section)), y);
        }
        y += row.h;
    }
    close(band, y);

    let day_w = (DAY / (hi - lo)) * plot_w;
    if !(model.excludes.weekdays.is_empty() && model.excludes.dates.is_empty()) && day_w >= 1.5 {
        let mut off = String::new();
        let first = (lo / DAY).floor();
        // No more days than the plot has room for.
        let days = ((hi / DAY).ceil() - first).min(plot_w / 1.5 + 2.) as usize;
        for i in 0..days {
            let day = (first + i as f64) * DAY;
            let (a, b) = (place(day).max(x0), place(day + DAY).min(x1));
            if b > a && is_off(day, &model.excludes) {
                off += &rect(a, y0, b - a, body_h, 0.);
            }
        }
        dr.path(off, Ink { fill: Some(&shade(st, 0.06)), ..Ink::default() });
    }

    let grid = shade(st, 0.16);
    for (i, t) in step.ticks(lo, hi).into_iter().enumerate() {
        let x = place(t);
        let line = Ink { stroke: Some(&grid), width: Some((st.edge.width * 0.6).max(0.35)), ..Ink::default() };
        dr.path(d!("M{} {}V{}", x, y0 - label.size * 0.3, y1), line);
        let text = written(t, step, i);
        let room = (ctx.measure)(&text, &label);
        let centre = x.max(x0 + room / 2. - fs * 0.2).min(w - room / 2.);
        let kind = Type { size: label.size, color: &st.text, anchor: Anchor::Middle, ..Type::default() };
        dr.text(centre, y0 - label.size * 0.65, &text, kind);
    }
    let axis = Ink { stroke: Some(&st.edge.color), width: Some(st.edge.width), ..Ink::default() };
    dr.path(d!("M{} {}H{}", x0, y0, x1), axis);

    let critical = st.classes.get("critical").and_then(|c| c.node.as_ref()?.stroke.as_deref()).unwrap_or("#b3261e");
    let mut y = y0;
    for row in &rows {
        let Some(task) = row.task else {
            draw_lines(&mut dr, &row.text, 0., y + pad * 0.9, Anchor::Start, &st.text, &bold);
            y += row.h;
            continue;
        };
        let x = if task.section.is_some() { indent } else { 0. };
        draw_lines(&mut dr, &row.text, x, y + (row.h - row.text.height) / 2., Anchor::Start, &st.text, &label);
        let color = color_at(ctx, task.section.unwrap_or(0));
        let middle = y + row.h / 2.;
        let bar = (row.h * 0.6).min(fs * 1.05);
        let x = place(task.start);
        if task.milestone {
            let s = bar * 0.62;
            let fill = if task.done { tint(color, 0.4) } else { color.into() };
            let diamond = [pt(x, middle - s), pt(x + s, middle), pt(x, middle + s), pt(x - s, middle)];
            let ink = Ink {
                fill: Some(&fill),
                stroke: task.crit.then_some(critical),
                width: Some(st.edge.width * 1.6),
                join: Some("round"),
                ..Ink::default()
            };
            dr.path(polygon(&diamond), ink);
        } else {
            let share = if task.done {
                0.28
            } else if task.active {
                0.45
            } else {
                0.78
            };
            let fill = tint(color, share);
            let pale = tint(color, 0.55);
            let stroke = if task.crit {
                Some(critical)
            } else if task.active {
                Some(color)
            } else {
                task.done.then_some(pale.as_str())
            };
            let width = st.edge.width * if task.crit { 2. } else { 1.2 };
            let ink = Ink { fill: Some(&fill), stroke, width: Some(width), ..Ink::default() };
            let length = (place(task.end) - x).max(1.5);
            dr.path(rect(x, middle - bar / 2., length, bar, (bar * 0.2).min(st.node.radius + 1.)), ink);
        }
        y += row.h;
    }
    painted(dr, w, h)
}
