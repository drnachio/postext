//! Timelines: periods along a line with their events under them, coloured by
//! section. Where the periods do not fit across at a width that reads, the
//! line stands down the page, periods on its left and events on its right.
use super::{
    common::{color_at, face, head, on_color, title_room},
    graph::{draw_lines, ground},
};
use crate::{
    Context, Face, Painted,
    drawing::{Anchor, Drawing, Ink, d, ellipse, rect},
    model::Timeline,
    style::tint,
    text::{SetText, set},
};

/// The words of a timeline, set in the widths of its layout.
struct Words {
    label: Face,
    section: Face,
    period: Face,
    sections: Vec<SetText>,
    periods: Vec<SetText>,
    events: Vec<Vec<SetText>>,
}

impl Words {
    fn new(m: &Timeline, ctx: &Context<'_>, section: f64, period: f64, event: f64) -> Self {
        let (style, font) = (&ctx.style, &ctx.style.font);
        let label = face(style, font.label_size, font.weight);
        let bold = face(style, font.label_size, font.title_weight);
        let main = face(style, font.size, font.title_weight);
        let events = |p: &[String]| p.iter().map(|e| set(e, &label, event, ctx.measure)).collect();
        Self {
            sections: m.sections.iter().map(|s| set(s, &bold, section, ctx.measure)).collect(),
            periods: m.periods.iter().map(|p| set(&p.label, &main, period, ctx.measure)).collect(),
            events: m.periods.iter().map(|p| events(&p.events)).collect(),
            label,
            section: bold,
            period: main,
        }
    }
}

pub(crate) fn paint(model: &Timeline, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let fs = ctx.style.font.size;
    let title = model.title.as_deref().or(title);
    let column = (ctx.width - fs * 0.4) / model.periods.len().max(1) as f64;
    let (drawing, height) =
        if column >= fs * 6.5 { across(model, ctx, column, title) } else { down(model, ctx, title) };
    Painted { drawing, width: ctx.width, height, nodes: vec![], steps: 0 }
}

/// The colour of a period: that of its section, else of its own place.
fn tone<'a>(ctx: &'a Context<'_>, model: &Timeline, i: usize) -> &'a str {
    color_at(ctx, if model.sections.is_empty() { i } else { model.periods[i].section.unwrap_or(0) })
}

fn highest<'a>(all: impl Iterator<Item = &'a SetText>) -> f64 {
    all.map(|t| t.height).fold(0., f64::max)
}

fn across(model: &Timeline, ctx: &Context<'_>, column: f64, title: Option<&str>) -> (Drawing, f64) {
    let st = &ctx.style;
    let (fs, w, edge) = (st.font.size, ctx.width, st.edge.width);
    let inner = column - fs * 0.6;
    let words = Words::new(model, ctx, w, inner - 2. * (fs * 0.35), inner - 2. * (fs * 0.35));
    let period_h = highest(words.periods.iter()) + fs * 0.7;
    let (gap, pad) = (fs * 0.45, fs * 0.3);
    let stack = |list: &Vec<SetText>| list.iter().fold(0., |sum, t| sum + t.height + 2. * pad + gap);
    let events_h = words.events.iter().map(stack).fold(0., f64::max);
    let title_h = title_room(ctx, title, w, st.font.weight);
    let section_h = if model.sections.is_empty() { 0. } else { highest(words.sections.iter()) + fs * 0.6 };
    let line_gap = fs * 1.2;
    let h = title_h + section_h + period_h + line_gap * 2. + events_h + fs * 0.6;
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let mut y = head(ctx, &mut dr, title, w, fs * 0.3);
    let x_at = |i: usize| fs * 0.2 + i as f64 * column;
    // A section spans the periods it holds.
    for (s, text) in words.sections.iter().enumerate() {
        let own = |p: &crate::model::Period| p.section == Some(s);
        let Some(first) = model.periods.iter().position(own) else { continue };
        let last = model.periods.iter().rposition(own).unwrap_or(first);
        let a = x_at(first) + fs * 0.15;
        let b = x_at(last + 1) - fs * 0.15;
        let fill = tint(color_at(ctx, s), 0.16);
        let band = rect(a, y, b - a, section_h - fs * 0.25, st.node.radius);
        dr.path(band, Ink { fill: Some(&fill), ..Ink::default() });
        draw_lines(&mut dr, text, (a + b) / 2., y + fs * 0.15, Anchor::Middle, &st.text, &words.section);
    }
    y += section_h;
    // The periods, the line through their feet, then the events.
    let line_y = y + period_h + line_gap;
    dr.path(
        d!("M{} {}H{}", x_at(0), line_y, x_at(model.periods.len())),
        Ink { stroke: Some(&st.edge.color), width: Some(edge * 1.6), cap: Some("round"), ..Ink::default() },
    );
    let paper = st.edge.label_background.as_deref().unwrap_or("#ffffff");
    for (i, (t, events)) in words.periods.iter().zip(&words.events).enumerate() {
        let color = tone(ctx, model, i);
        let x = x_at(i) + fs * 0.3;
        let tab = rect(x, y + period_h - t.height - fs * 0.7, inner, t.height + fs * 0.7, st.node.radius + 1.);
        dr.path(tab, Ink { fill: Some(color), ..Ink::default() });
        let cx = x + inner / 2.;
        let top = y + period_h - t.height - fs * 0.35;
        draw_lines(&mut dr, t, cx, top, Anchor::Middle, on_color(color), &words.period);
        let stem = Ink { stroke: Some(color), width: Some(edge), ..Ink::default() };
        dr.path(d!("M{} {}V{}", cx, y + period_h, line_y), stem);
        let dot = Ink { fill: Some(color), stroke: Some(paper), width: Some(edge), ..Ink::default() };
        dr.path(ellipse(cx, line_y, fs * 0.28, fs * 0.28), dot);
        let mut top = line_y + line_gap;
        if !events.is_empty() {
            let (stroke, dash) = (tint(color, 0.6), vec![edge * 2., edge * 2.]);
            let ink = Ink { stroke: Some(&stroke), width: Some(edge), dash: Some(dash), ..Ink::default() };
            dr.path(d!("M{} {}V{}", cx, line_y + fs * 0.28, top), ink);
        }
        for e in events {
            let h = e.height + 2. * pad;
            card(&mut dr, ctx, color, rect(x, top, inner, h, st.node.radius));
            draw_lines(&mut dr, e, cx, top + pad, Anchor::Middle, &st.text, &words.label);
            top += h + gap;
        }
    }
    (dr, h)
}

/// The box of an event in the colour of its period.
fn card(dr: &mut Drawing, ctx: &Context<'_>, color: &str, path: String) {
    let (fill, stroke) = (tint(color, 0.12), tint(color, 0.5));
    let width = Some(ctx.style.node.paint.stroke_width);
    dr.path(path, Ink { fill: Some(&fill), stroke: Some(&stroke), width, ..Ink::default() });
}

fn down(model: &Timeline, ctx: &Context<'_>, title: Option<&str>) -> (Drawing, f64) {
    let st = &ctx.style;
    let (fs, w, edge) = (st.font.size, ctx.width, st.edge.width);
    let period = face(st, fs, st.font.title_weight);
    let widest = model.periods.iter().map(|p| (ctx.measure)(&p.label, &period)).fold(fs * 4., f64::max);
    let left = (w * 0.32).min(widest);
    let spine = left + fs * 1.1;
    let right = spine + fs * 1.1;
    let right_w = (fs * 6.).max(w - right - fs * 0.3);
    let words = Words::new(model, ctx, w - fs, left, right_w - fs * 0.6);
    let gap = fs * 0.35;
    let row_h = |i: usize| {
        let events = words.events[i].iter().fold(0., |sum, t| sum + t.height + fs * 0.4 + gap);
        (words.periods[i].height + fs * 0.3).max(events)
    };
    // The section that opens over each period.
    let mut last = None;
    let opened: Vec<_> = model
        .periods
        .iter()
        .map(|p| {
            let new = !words.sections.is_empty() && last != Some(p.section);
            last = Some(p.section);
            p.section.filter(|_| new).and_then(|s| Some((s, words.sections.get(s)?)))
        })
        .collect();
    let mut body = 0.;
    for (i, section) in opened.iter().enumerate() {
        if let Some((_, t)) = section {
            body += t.height + fs * 0.8;
        }
        body += row_h(i) + fs * 0.6;
    }
    let h = title_room(ctx, title, w, st.font.weight) + body + fs * 0.6;
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let mut y = head(ctx, &mut dr, title, w, fs * 0.3);
    dr.path(
        d!("M{} {}V{}", spine, y, h - fs * 0.4),
        Ink { stroke: Some(&st.edge.color), width: Some(edge * 1.6), cap: Some("round"), ..Ink::default() },
    );
    let paper = st.edge.label_background.as_deref().unwrap_or("#ffffff");
    for (i, section) in opened.iter().enumerate() {
        if let Some((s, t)) = section {
            let fill = tint(color_at(ctx, *s), 0.16);
            let band = rect(0., y, w, t.height + fs * 0.5, st.node.radius);
            dr.path(band, Ink { fill: Some(&fill), ..Ink::default() });
            draw_lines(&mut dr, t, fs * 0.4, y + fs * 0.25, Anchor::Start, &st.text, &words.section);
            y += t.height + fs * 0.8;
        }
        let color = tone(ctx, model, i);
        let t = &words.periods[i];
        draw_lines(&mut dr, t, left, y, Anchor::End, color, &words.period);
        let dot = Ink { fill: Some(color), stroke: Some(paper), width: Some(edge), ..Ink::default() };
        dr.path(ellipse(spine, y + t.ascent - fs * 0.3, fs * 0.28, fs * 0.28), dot);
        let mut top = y - fs * 0.15;
        for e in &words.events[i] {
            let h = e.height + fs * 0.4;
            card(&mut dr, ctx, color, rect(right, top, right_w.min(e.width + fs * 0.6), h, st.node.radius));
            draw_lines(&mut dr, e, right + fs * 0.3, top + fs * 0.2, Anchor::Start, &st.text, &words.label);
            top += h + gap;
        }
        y += row_h(i) + fs * 0.6;
    }
    (dr, h)
}
