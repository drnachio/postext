//! Pie, xy and quadrant charts, drawn at the width of their column.
use super::{
    common::{color_at, face, head, on_color, title_room},
    graph::{draw_lines, ground},
};
use crate::{
    Context, Face, Notice, Painted, Problem,
    drawing::{Anchor, Drawing, Ink, Type, d, ellipse, polyline, pt, rect},
    locale::{number, percent},
    model::{Pie, Quadrant, SeriesForm, XyChart},
    style::{Style, tint},
    text::{Measure, round, set},
};
use std::f64::consts::PI;

/// Ticks on an axis of numbers at most.
const MOST_TICKS: usize = 100;

/// A share of the colour of the words, for grids and shades.
pub(super) fn shade(style: &Style, share: f64) -> String {
    tint(if style.text.starts_with('#') { &style.text } else { "#000000" }, share)
}

/// The face of the labels.
pub(super) fn label_face(style: &Style) -> Face {
    face(style, style.font.label_size, style.font.weight)
}

/// The widest of some words, `least` when they are narrower.
pub(super) fn widest<S: AsRef<str>>(
    least: f64,
    words: impl IntoIterator<Item = S>,
    face: &Face,
    measure: &Measure<'_>,
) -> f64 {
    words.into_iter().map(|t| measure(t.as_ref(), face)).fold(least, f64::max)
}

pub(super) fn painted(drawing: Drawing, width: f64, height: f64) -> Painted {
    Painted { drawing, width, height, nodes: vec![], steps: 0 }
}

/// Words that are there.
pub(super) fn said(words: &Option<String>) -> Option<&str> {
    words.as_deref().filter(|t| !t.is_empty())
}

pub(super) fn filled(color: &str) -> Ink<'_> {
    Ink { fill: Some(color), ..Ink::default() }
}

pub(crate) fn pie(model: &Pie, ctx: &Context<'_>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let label = label_face(st);
    let slices: Vec<_> = model.slices.iter().filter(|s| s.value > 0.).collect();
    if slices.is_empty() {
        ctx.warn_once(Notice::new(Problem::ChartDataMissing));
    }
    let total = slices.iter().fold(0., |a, s| a + s.value);
    let total = if total == 0. { 1. } else { total };
    let legend: Vec<_> = slices
        .iter()
        .map(|s| {
            let text = if model.show_data {
                format!("{} [{}]", s.label, number(s.value, ctx.language, 2))
            } else {
                s.label.clone()
            };
            let words = set(&text, &label, st.node.max_width, ctx.measure);
            let room = words.height.max(fs * 1.1);
            (words, room)
        })
        .collect();
    let legend_w = legend.iter().map(|(t, _)| t.width).fold(0., f64::max) + fs * 1.6;
    let across = (ctx.width - legend_w - fs * 3.).min(fs * 14.).max(fs * 6.);
    let w = ctx.width.min(across + legend_w + fs * 3.);
    let title = model.title.as_deref();
    let legend_h = legend.iter().fold(0., |a, (_, room)| a + room + fs * 0.25);
    let h = title_room(ctx, title, w, st.font.weight) + across.max(legend_h) + fs;
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let top = head(ctx, &mut dr, title, w, fs * 0.3);
    let r = across / 2.;
    let (cx, cy) = (fs + r, top + r);
    let paper = st.edge.label_background.as_deref().or(st.background.as_deref()).unwrap_or("#ffffff");
    let mut from = -PI / 2.;
    for (i, slice) in slices.iter().enumerate() {
        let share = slice.value / total;
        let to = from + share * PI * 2.;
        let color = color_at(ctx, i);
        let ink = Ink { stroke: Some(paper), ..filled(color) };
        if share >= 0.9999 {
            dr.path(ellipse(cx, cy, r, r), Ink { width: Some(st.node.paint.stroke_width), ..ink });
        } else {
            let large = if to - from > PI { 1. } else { 0. };
            let d = d!(
                "M{} {}L{} {}A{} {} 0 {} 1 {} {}Z",
                cx,
                cy,
                cx + r * from.cos(),
                cy + r * from.sin(),
                r,
                r,
                large,
                cx + r * to.cos(),
                cy + r * to.sin()
            );
            dr.path(d, Ink { width: Some(st.node.paint.stroke_width.max(0.5)), join: Some("round"), ..ink });
        }
        if share >= 0.06 {
            let mid = (from + to) / 2.;
            dr.text(
                cx + r * 0.64 * mid.cos(),
                cy + r * 0.64 * mid.sin() + label.size * 0.35,
                &percent(share, ctx.language, usize::from(share < 0.1)),
                Type {
                    size: label.size,
                    color: on_color(color),
                    anchor: Anchor::Middle,
                    weight: Some(st.font.title_weight),
                    ..Type::default()
                },
            );
        }
        from = to;
    }
    let mut y = top + ((across - legend_h) / 2.).max(0.);
    let x = fs * 2. + across;
    let square = fs * 0.8;
    for (i, (words, room)) in legend.iter().enumerate() {
        dr.path(rect(x, y + (room - square) / 2., square, square, square * 0.15), filled(color_at(ctx, i)));
        let left = x + square + fs * 0.45;
        draw_lines(&mut dr, words, left, y + (room - words.height) / 2., Anchor::Start, &st.text, &label);
        y += room + fs * 0.25;
    }
    painted(dr, w, h)
}

/// Round ticks (1, 2, 2.5 or 5 by a power of ten), about five of them.
fn nice_ticks(lo: f64, hi: f64) -> Vec<f64> {
    let raw = (hi - lo) / 5.;
    if !(raw > 0. && raw.is_finite()) {
        return vec![lo];
    }
    // The power of ten under `raw`, read from the way it is written.
    let written = format!("{raw:e}");
    let power = written.split_once('e').and_then(|(_, e)| format!("1e{e}").parse().ok()).unwrap_or(1.);
    let step = [1., 2., 2.5, 5., 10.].map(|m| m * power).into_iter().find(|s| *s >= raw).unwrap_or(raw);
    let mut out = Vec::new();
    let mut at = (lo / step - 1e-9).ceil() * step;
    while at <= hi + step * 1e-6 && out.len() < MOST_TICKS {
        // Adding 0 leaves no zero with a minus.
        out.push(round(at / step) * step + 0.);
        at += step;
    }
    out
}

pub(crate) fn xy(model: &XyChart, ctx: &Context<'_>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let label = label_face(st);
    let size = label.size;
    let values = || model.series.iter().flat_map(|s| s.values.iter().copied());
    if values().next().is_none() {
        ctx.warn_once(Notice::new(Problem::ChartDataMissing));
    }
    let named = model.categories.as_ref().map_or(0, Vec::len);
    let n = model.series.iter().map(|s| s.values.len()).fold(named.max(1), usize::max);
    let numbered = |i: usize| match model.x_range {
        Some([a, b]) => number(a + ((b - a) * i as f64) / (n - 1).max(1) as f64, ctx.language, 2),
        None => (i + 1).to_string(),
    };
    let categories = model.categories.clone().unwrap_or_else(|| (0..n).map(numbered).collect());
    let n = n as f64;
    let [mut lo, mut hi] = model.y_range.unwrap_or_else(|| [values().fold(0., f64::min), values().fold(0., f64::max)]);
    if hi <= lo {
        hi = lo + 1.;
    }
    let ticks = nice_ticks(lo, hi);
    if model.y_range.is_none()
        && let [first, .., last] = ticks[..]
    {
        (lo, hi) = (lo.min(first), hi.max(last));
    }
    let tick_labels: Vec<_> = ticks.iter().map(|v| number(*v, ctx.language, 2)).collect();
    let tick_w = widest(0., &tick_labels, &label, ctx.measure);
    let category_w = widest(0., &categories, &label, ctx.measure);

    let w = ctx.width;
    let (x_title, y_title) = (said(&model.x_title), said(&model.y_title));
    let flat = model.horizontal;
    let plot_x = fs * 0.4
        + if y_title.is_some() { size * 1.6 } else { 0. }
        + (if flat { category_w } else { tick_w } + fs * 0.6);
    let plot_w = (w - plot_x - fs).max(fs * 6.);
    let plot_h = (plot_w * 0.6).min(fs * 16.).max(fs * 6.);
    let category_band = if flat {
        tick_w
    } else if category_w > (plot_w / n) * 0.9 {
        category_w * 0.75
    } else {
        size * 1.4
    };
    let several = model.series.iter().filter(|s| said(&s.label).is_some()).count() > 1;
    let legend_h = if several { size * 2. } else { 0. };
    // The title of the value axis stands across the top of the plot.
    let over = if flat { x_title } else { y_title };
    let over_h = if over.is_some() { size * 1.2 } else { 0. };
    let under_h = if !flat && x_title.is_some() { size * 1.8 } else { 0. };
    let side_h = if flat && y_title.is_some() { size * 1.8 } else { 0. };
    let title = model.title.as_deref();
    let h = title_room(ctx, title, w, st.font.weight)
        + over_h
        + plot_h
        + category_band
        + under_h
        + side_h
        + legend_h
        + fs * 1.2;
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let top = head(ctx, &mut dr, title, w, fs * 0.3);
    let plot_y = top + fs * 0.3 + over_h;

    let place = |v: f64| {
        let share = (v - lo) / (hi - lo);
        if flat { plot_x + share * plot_w } else { plot_y + plot_h - share * plot_h }
    };
    let words = |anchor| Type { size, color: &st.text, anchor, ..Type::default() };
    let grid = shade(st, 0.18);
    let line = || Ink { stroke: Some(&grid), width: Some((st.edge.width * 0.6).max(0.4)), ..Ink::default() };
    for (v, text) in ticks.iter().zip(&tick_labels) {
        let p = place(*v);
        if flat {
            dr.path(d!("M{} {}V{}", p, plot_y, plot_y + plot_h), line());
            dr.text(p, plot_y + plot_h + size * 1.2, text, words(Anchor::Middle));
        } else {
            dr.path(d!("M{} {}H{}", plot_x, p, plot_x + plot_w), line());
            dr.text(plot_x - fs * 0.4, p + size * 0.35, text, words(Anchor::End));
        }
    }
    let axis = Ink { stroke: Some(&st.edge.color), width: Some(st.edge.width), ..Ink::default() };
    dr.path(d!("M{} {}V{}H{}", plot_x, plot_y, plot_y + plot_h, plot_x + plot_w), axis);

    let along = if flat { plot_y } else { plot_x };
    let band = if flat { plot_h } else { plot_w } / n;
    let bars = model.series.iter().filter(|s| s.form == SeriesForm::Bar).count();
    let bar_w = (band * 0.72) / bars.max(1) as f64;
    let zero = place(0f64.min(hi).max(lo));
    for (i, category) in categories.iter().enumerate() {
        let mid = along + band * (i as f64 + 0.5);
        if flat {
            dr.text(plot_x - fs * 0.4, mid + size * 0.35, category, words(Anchor::End));
        } else {
            dr.text(mid, plot_y + plot_h + size * 1.2, category, words(Anchor::Middle));
        }
    }
    let mut bar = 0.;
    for (i, series) in model.series.iter().enumerate() {
        let color = color_at(ctx, i);
        if series.form == SeriesForm::Bar {
            for (i, v) in series.values.iter().enumerate() {
                let start = along + band * i as f64 + band * 0.14 + bar * bar_w;
                let p = place(*v);
                let (from, length) = (zero.min(p), (p - zero).abs());
                let shape = if flat {
                    rect(from, start, length, bar_w * 0.94, 0.)
                } else {
                    rect(start, from, bar_w * 0.94, length, 0.)
                };
                dr.path(shape, filled(color));
            }
            bar += 1.;
            continue;
        }
        let point = |(i, v): (usize, &f64)| {
            let mid = along + band * (i as f64 + 0.5);
            if flat { pt(place(*v), mid) } else { pt(mid, place(*v)) }
        };
        let points: Vec<_> = series.values.iter().enumerate().map(point).collect();
        let ink = Ink { stroke: Some(color), width: Some(st.edge.width * 2.), ..Ink::default() };
        dr.path(polyline(&points), Ink { join: Some("round"), cap: Some("round"), ..ink });
        let dot = st.edge.width * 2.2;
        for p in points {
            dr.path(ellipse(p.x, p.y, dot, dot), filled(color));
        }
    }

    let bold = |anchor| Type { weight: Some(st.font.title_weight), ..words(anchor) };
    let under = plot_y + plot_h + category_band + size * 1.3;
    let over = plot_y - size * 0.4;
    let (left, centre) = (fs * 0.4, plot_x + plot_w / 2.);
    if let Some(text) = y_title {
        if flat {
            dr.text(centre, under, text, bold(Anchor::Middle));
        } else {
            dr.text(left, over, text, bold(Anchor::Start));
        }
    }
    if let Some(text) = x_title {
        if flat {
            dr.text(left, over, text, bold(Anchor::Start));
        } else {
            dr.text(centre, under, text, bold(Anchor::Middle));
        }
    }
    if several {
        let mut x = plot_x;
        let y = h - legend_h + size * 0.2;
        let square = size * 0.8;
        for (i, series) in model.series.iter().enumerate() {
            let Some(text) = said(&series.label) else { continue };
            dr.path(rect(x, y, square, square, 0.), filled(color_at(ctx, i)));
            dr.text(x + square + size * 0.4, y + square * 0.9, text, words(Anchor::Start));
            x += square + size * 1.6 + (ctx.measure)(text, &label);
        }
    }
    painted(dr, w, h)
}

pub(crate) fn quadrant(model: &Quadrant, ctx: &Context<'_>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let label = label_face(st);
    let bold = face(st, label.size, st.font.title_weight);
    // The words of the y axis stand level beside the plot.
    let beside = [said(&model.y_low), said(&model.y_high)].into_iter().flatten();
    let x0 = (widest(0., beside, &label, ctx.measure) + fs * 0.6).max(fs * 1.2);
    let side = (ctx.width - x0 - fs * 1.2).min(fs * 22.).max(fs * 10.);
    let w = x0 + side + fs * 1.2;
    let title = model.title.as_deref();
    let h = title_room(ctx, title, w, st.font.weight) + side + fs * 3.2;
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let y0 = head(ctx, &mut dr, title, w, fs * 0.3) + fs * 0.2;
    let half = side / 2.;
    let paper = st.edge.label_background.as_deref().unwrap_or("#ffffff");
    let base = Some(color_at(ctx, 0)).filter(|c| c.starts_with('#')).unwrap_or("#2f4b7c");
    // The first is top right, the others follow against the clock.
    let places = [(half, 0., 0.16), (0., 0., 0.08), (0., half, 0.04), (half, half, 0.1)];
    for ((dx, dy, share), text) in places.into_iter().zip(&model.quadrants) {
        let (x, y) = (x0 + dx, y0 + dy);
        let fill = tint(base, share);
        let ink = Ink { stroke: Some(paper), width: Some(st.edge.width * 1.5), ..filled(&fill) };
        dr.path(rect(x, y, half, half, 0.), ink);
        if let Some(text) = said(text) {
            let t = set(text, &bold, half - fs, ctx.measure);
            draw_lines(&mut dr, &t, x + half / 2., y + fs * 0.5, Anchor::Middle, &st.text, &bold);
        }
    }
    let (x1, y1) = (x0 + side, y0 + side);
    let axes = Ink { stroke: Some(&st.edge.color), width: Some(st.edge.width), ..Ink::default() };
    dr.path(d!("M{} {}H{}M{} {}V{}", x0, y1, x1, x0, y0, y1), axes);
    let size = label.size;
    let words = |anchor| Type { size, color: &st.text, anchor, ..Type::default() };
    let ends = [
        (&model.x_low, x0, y1 + size * 1.3, Anchor::Start),
        (&model.x_high, x1, y1 + size * 1.3, Anchor::End),
        (&model.y_low, x0 - fs * 0.3, y1, Anchor::End),
        (&model.y_high, x0 - fs * 0.3, y0 + size, Anchor::End),
    ];
    for (text, x, y, anchor) in ends {
        if let Some(text) = said(text) {
            dr.text(x, y, text, words(anchor));
        }
    }
    for p in &model.points {
        let x = x0 + p.x.clamp(0., 1.) * side;
        let y = y0 + (1. - p.y.clamp(0., 1.)) * side;
        let look = p.classes.iter().find_map(|c| st.classes.get(c)?.node.as_ref());
        let fill = look.and_then(|n| n.fill.as_ref()?.as_deref()).unwrap_or(&st.edge.color);
        let stroke = look.and_then(|n| n.stroke.as_deref()).unwrap_or(paper);
        let ink = Ink { stroke: Some(stroke), width: Some(st.edge.width), ..filled(fill) };
        dr.path(ellipse(x, y, fs * 0.32, fs * 0.32), ink);
        // The label moves in beside an edge, and goes under a point that is
        // near the top.
        let room = (ctx.measure)(&p.label, &label);
        let left = x.min(w - room / 2.).max(room / 2.);
        let above = y - fs * 0.55;
        let line = if above - size * 0.8 < 0. { y + fs * 0.55 + size * 0.8 } else { above };
        dr.text(left, line, &p.label, words(Anchor::Middle));
    }
    painted(dr, w, h)
}
