//! User journeys: the tasks under their sections, a face on a scale of 1 to
//! 5 for each, joined into the profile of the journey, and a dot for each
//! actor who takes part. The actors are named in a key above.
use super::{
    charts::{filled, label_face, painted, shade, widest},
    common::{color_at, face, head, title_room},
    graph::{draw_lines, ground},
};
use crate::{
    Context, Notice, Painted, Problem,
    drawing::{Anchor, Drawing, Ink, Type, d, ellipse, polyline, pt, rect},
    locale::number,
    model::{Journey, Step},
    style::{rgb, tint},
    text::{SetText, round, set},
};

struct Row<'a> {
    text: SetText,
    h: f64,
    /// `None` for the name of a section.
    task: Option<&'a Step>,
    section: Option<usize>,
}

/// A colour between two, `t` of the way.
fn mix(a: &str, b: &str, t: f64) -> String {
    let whole = |s: &str| rgb(s).filter(|_| s.starts_with('#'));
    let (Some(x), Some(y)) = (whole(a), whole(b)) else { return a.into() };
    let of = |i: usize| round(f64::from(x[i]) + (f64::from(y[i]) - f64::from(x[i])) * t) as u8;
    format!("#{:02x}{:02x}{:02x}", of(0), of(1), of(2))
}

pub(crate) fn paint(model: &Journey, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let w = ctx.width;
    let label = label_face(st);
    let size = label.size;
    let bold = face(st, size, st.font.title_weight);
    if model.tasks.is_empty() {
        ctx.warn_once(Notice::new(Problem::ChartDataMissing));
    }
    let dot = fs * 0.32;
    let actors = model.actors.len();
    let actors_w = if actors > 0 { actors as f64 * dot * 2.6 + fs * 0.6 } else { 0. };
    let indent = if model.sections.is_empty() { 0. } else { fs * 0.7 };
    let names = model.tasks.iter().map(|t| (ctx.measure)(&t.label, &label) + indent).fold(fs * 3., f64::max);
    let names_w = widest(names, &model.sections, &bold, ctx.measure).min(w * 0.42);
    let x0 = names_w + fs * 1.2;
    let track_w = (fs * 14.).min(w - x0 - actors_w - fs * 0.8).max(fs * 6.);
    let place = |score: f64| x0 + ((score - 1.) / 4.) * track_w;
    let mut rows = Vec::new();
    // The longest name sets the measure. It stays on one line there, although
    // its words are added up in another order.
    let room = names_w + 1e-6;
    let mut section = None;
    for task in &model.tasks {
        if section != Some(task.section) {
            section = Some(task.section);
            if let Some(name) = task.section.and_then(|s| model.sections.get(s)).filter(|n| !n.is_empty()) {
                let text = set(name, &bold, room, ctx.measure);
                rows.push(Row { h: text.height + fs * 0.6, text, task: None, section: task.section });
            }
        }
        let inside = room - if task.section.is_some() { indent } else { 0. };
        let text = set(&task.label, &label, inside, ctx.measure);
        rows.push(Row { h: (text.height + fs * 0.5).max(fs * 1.7), text, task: Some(task), section: task.section });
    }

    // The key: as many actors to a line as fit.
    let mut key: Vec<Vec<(&str, f64)>> = Vec::new();
    let mut line_w = 0.;
    for actor in &model.actors {
        let own = dot * 2. + fs * 0.35 + (ctx.measure)(actor, &label) + fs * 0.9;
        if key.is_empty() || line_w + own > w {
            key.push(vec![]);
            line_w = 0.;
        }
        key.last_mut().expect("a line of the key").push((actor, own));
        line_w += own;
    }
    let key_gap = if key.is_empty() { 0. } else { fs * 0.3 };
    let key_h = key.len() as f64 * size * 1.5 + key_gap;
    let title = model.title.as_deref().or(title);
    let scale_h = size * 1.6;
    let body_h = rows.iter().fold(0., |a, r| a + r.h);
    let h = title_room(ctx, title, w, st.font.weight) + key_h + scale_h + body_h + fs * 0.6;
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let mut y = head(ctx, &mut dr, title, w, fs * 0.3);
    let actor_color = |name: &str| color_at(ctx, model.actors.iter().position(|a| a == name).map_or(0, |i| i + 1));
    let words = |anchor| Type { size, color: &st.text, anchor, ..Type::default() };
    for line in &key {
        let mut x = 0.;
        for (actor, own) in line {
            dr.path(ellipse(x + dot, y + size * 0.6, dot, dot), filled(actor_color(actor)));
            dr.text(x + dot * 2. + fs * 0.35, y + size * 0.95, actor, words(Anchor::Start));
            x += own;
        }
        y += size * 1.5;
    }
    y += key_gap;

    let grid = shade(st, 0.15);
    let y0 = y + scale_h;
    for score in 1..=5 {
        let x = place(f64::from(score));
        dr.text(x, y + size, &number(f64::from(score), ctx.language, 0), words(Anchor::Middle));
        let ink = Ink { stroke: Some(&grid), width: Some((st.edge.width * 0.6).max(0.35)), ..Ink::default() };
        dr.path(d!("M{} {}V{}", x, y0 - size * 0.2, y0 + body_h), ink);
    }

    let mut y = y0;
    let mut stops = Vec::new();
    for row in &rows {
        if let Some(task) = row.task {
            let x = if task.section.is_some() { indent } else { 0. };
            draw_lines(&mut dr, &row.text, x, y + (row.h - row.text.height) / 2., Anchor::Start, &st.text, &label);
            stops.push((pt(place(task.score), y + row.h / 2.), task));
        } else {
            let fill = tint(color_at(ctx, row.section.unwrap_or(0)), 0.12);
            dr.path(rect(0., y + fs * 0.1, w, row.h - fs * 0.2, st.node.radius), filled(&fill));
            draw_lines(&mut dr, &row.text, fs * 0.2, y + fs * 0.3, Anchor::Start, &st.text, &bold);
        }
        y += row.h;
    }
    let round = Some("round");
    if stops.len() > 1 {
        let points: Vec<_> = stops.iter().map(|(p, _)| *p).collect();
        let color = tint(color_at(ctx, 0), 0.55);
        let ink = Ink { stroke: Some(&color), width: Some(st.edge.width * 1.6), ..Ink::default() };
        dr.path(polyline(&points), Ink { join: round, cap: round, ..ink });
    }

    // From the colour of what is critical through grey to one of the palette.
    let low = st.classes.get("critical").and_then(|c| c.node.as_ref()?.stroke.as_deref()).unwrap_or("#b3261e");
    let (middle, high) = (shade(st, 0.45), color_at(ctx, 2));
    let r = (fs * 0.55).min(rows.iter().find(|r| r.task.is_some()).map_or(fs * 1.7, |r| r.h) * 0.34);
    for (p, task) in stops {
        let score = task.score;
        let color =
            if score <= 3. { mix(low, &middle, (score - 1.) / 2.) } else { mix(&middle, high, (score - 3.) / 2.) };
        let pale = tint(&color, 0.3);
        let ink = Ink { stroke: Some(&color), width: Some(st.edge.width * 1.2), ..filled(&pale) };
        dr.path(ellipse(p.x, p.y, r, r), ink);
        let eye = r * 0.32;
        for x in [p.x - eye, p.x + eye] {
            dr.path(ellipse(x, p.y - r * 0.22, r * 0.09, r * 0.11), filled(&color));
        }
        // The mouth bends down at 1, lies flat at 3 and bends up at 5.
        let bend = ((score - 3.) / 2.) * r * 0.32;
        let mouth = p.y + r * 0.32 - bend / 2.;
        let d = d!("M{} {}Q{} {} {} {}", p.x - r * 0.42, mouth, p.x, mouth + bend * 1.6, p.x + r * 0.42, mouth);
        dr.path(d, Ink { stroke: Some(&color), width: Some(st.edge.width * 1.1), cap: round, ..Ink::default() });
        for (i, actor) in task.actors.iter().enumerate() {
            let x = x0 + track_w + fs * 1.1 + dot + i as f64 * dot * 2.6;
            dr.path(ellipse(x, p.y, dot, dot), filled(actor_color(actor)));
        }
    }
    painted(dr, w, h)
}
