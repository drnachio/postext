//! Mind maps: the root in the middle and its branches shared out to the right
//! and the left, each side a tidy tree that grows outwards. A branch keeps
//! one colour to its leaves and its lines thin on the way.
use super::{
    common::{color_at, face, head, on_color, title_room},
    graph::{draw_lines, ground},
};
use crate::{
    Context, Face, Notice, Painted, Problem,
    drawing::{Anchor, Drawing, Ink, Pt, d, ellipse, polygon, pt, rect},
    model::{Mindmap, Topic, TopicShape},
    style::tint,
    text::{SetText, set},
};
use std::f64::consts::PI;

/// A topic at its size and place. The topics of a map stand in one list,
/// each before its children, and know them by index.
struct Placed<'a> {
    topic: &'a Topic,
    shape: TopicShape,
    depth: usize,
    text: SetText,
    face: Face,
    w: f64,
    h: f64,
    /// Height of the topic with all that hangs from it.
    span: f64,
    x: f64,
    y: f64,
    left: bool,
    color: &'a str,
    children: Vec<usize>,
}

impl Placed<'_> {
    /// Words on a rule, without an outline.
    fn plain(&self) -> bool {
        self.topic.shape == TopicShape::Default && self.depth >= 2
    }
}

/// Height of some topics one over another.
fn stacked(all: &[Placed<'_>], list: &[usize], gap: f64) -> f64 {
    list.iter().fold(0., |sum, c| sum + all[*c].span) + gap * list.len().saturating_sub(1) as f64
}

/// A topic and all under it, each sized for its words.
fn size<'a>(root: &'a Topic, ctx: &'a Context<'_>, gap: f64) -> Vec<Placed<'a>> {
    let st = &ctx.style;
    let (fs, font) = (st.font.size, &st.font);
    let mut all: Vec<Placed<'a>> = Vec::new();
    let mut waiting = vec![(root, 0, 0, None)];
    while let Some((topic, depth, branch, parent)) = waiting.pop() {
        let face = face(
            st,
            [font.title_size, font.size, font.label_size][depth.min(2)],
            if depth <= 1 { font.title_weight } else { font.weight },
        );
        let widest = if depth == 0 { fs * 8. } else { st.node.max_width * 0.8 };
        let text = set(&topic.label, &face, widest, ctx.measure);
        let round = depth == 0 && topic.shape == TopicShape::Default;
        let shape = if round { TopicShape::Round } else { topic.shape };
        let (pad_x, pad_y) = if topic.shape == TopicShape::Default && depth >= 2 {
            (fs * 0.15, fs * 0.2)
        } else {
            (st.node.pad_x * if shape == TopicShape::Circle { 0.6 } else { 0.8 }, st.node.pad_y)
        };
        let mut w = text.width + 2. * pad_x;
        let mut h = text.height + 2. * pad_y;
        match shape {
            TopicShape::Circle => {
                w = w.max(h).max(fs * 2.4);
                h = w;
            }
            TopicShape::Cloud | TopicShape::Bang => {
                w *= 1.25;
                h *= 1.45;
            }
            TopicShape::Hexagon => w += h * 0.5,
            _ => {}
        }
        if let Some(icon) = topic.icon.as_deref().filter(|i| !i.is_empty()) {
            ctx.warn_once(Notice::named(Problem::StyleIgnored, format!("::icon({icon})")));
        }
        let own = all.len();
        if let Some(parent) = parent {
            let parent: &mut Placed<'_> = &mut all[parent];
            parent.children.push(own);
        }
        let (span, x, y, left, color, children) = (h, 0., 0., false, color_at(ctx, branch), vec![]);
        all.push(Placed { topic, shape, depth, text, face, w, h, span, x, y, left, color, children });
        let children = topic.children.iter().enumerate().rev();
        waiting.extend(children.map(|(i, c)| (c, depth + 1, if depth == 0 { i + 1 } else { branch }, Some(own))));
    }
    for i in (0..all.len()).rev() {
        all[i].span = all[i].h.max(stacked(&all, &all[i].children, gap));
    }
    all
}

pub(crate) fn paint(model: &Mindmap, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let mut dr = Drawing::new(&st.font.family);
    let Some(root) = &model.root else {
        ctx.warn_once(Notice::new(Problem::ChartDataMissing));
        ground(&mut dr, st, fs * 4., fs * 2.);
        return Painted { drawing: dr, width: fs * 4., height: fs * 2., nodes: vec![], steps: 0 };
    };
    let gap = fs * 0.45;
    let mut all = size(root, ctx, gap);
    let inside = place(&mut all, gap, fs * 2.2);

    let min_x = all.iter().fold(0., |x: f64, p| x.min(p.x));
    let max_x = all.iter().fold(all[0].w, |x, p| x.max(p.x + p.w));
    let margin = fs * 0.4;
    let w = max_x - min_x + 2. * margin;
    let h = title_room(ctx, title, w, st.font.title_weight) + inside + 2. * margin;
    ground(&mut dr, st, w, h);
    let oy = head(ctx, &mut dr, title, w, fs * 0.3) + margin * 0.5;
    let ox = margin - min_x;
    // The middle of a side, or the end of the rule.
    let port = |p: &Placed<'_>, right: bool| {
        let y = oy + p.y + if p.plain() { p.h } else { p.h / 2. };
        pt(ox + if right { p.x + p.w } else { p.x }, y)
    };
    // The root leads to the branches of the right first, so it is drawn in
    // that order and not in that of the source.
    let mut order = vec![0];
    for &branch in &all[0].children {
        order.push(branch);
        order.extend((branch + 1..all.len()).take_while(|i| all[*i].depth > 1));
    }
    // Lines first, then the topics over them.
    for p in order.iter().map(|i| &all[*i]) {
        for c in p.children.iter().map(|i| &all[*i]) {
            let (a, b) = (port(p, !c.left), port(c, c.left));
            let mx = (a.x + b.x) / 2.;
            let curve = d!("M{} {}C{} {} {} {} {} {}", a.x, a.y, mx, a.y, mx, b.y, b.x, b.y);
            let width = Some(line_width(ctx, c.depth));
            dr.path(curve, Ink { stroke: Some(c.color), width, cap: Some("round"), ..Ink::default() });
        }
    }
    for p in order.iter().map(|i| &all[*i]) {
        topic(&mut dr, p, ox + p.x, oy + p.y, ctx);
    }
    Painted { drawing: dr, width: w, height: h, nodes: vec![], steps: 0 }
}

fn line_width(ctx: &Context<'_>, depth: usize) -> f64 {
    let width = ctx.style.edge.width;
    width.max(width * (3.2 - depth as f64))
}

/// Give every topic its place beside the root, whose left edge is at zero,
/// and return the height of them all.
fn place(all: &mut [Placed<'_>], gap: f64, reach: f64) -> f64 {
    // Each branch goes to the side that holds less so far.
    let branches = std::mem::take(&mut all[0].children);
    let mut sides = [vec![], vec![]];
    let mut held = [0., 0.];
    for (i, &branch) in branches.iter().enumerate() {
        let left = held[0] > held[1];
        sides[usize::from(left)].push(branch);
        held[usize::from(left)] += all[branch].span + gap * 2.;
        let end = branches.get(i + 1).copied().unwrap_or(all.len());
        all[branch..end].iter_mut().for_each(|p| p.left = left);
    }
    let heights = [0, 1].map(|s| stacked(all, &sides[s], gap * 2.));
    let height = all[0].h.max(heights[0]).max(heights[1]);
    all[0].y = (height - all[0].h) / 2.;
    // The inner edge and the top of what hangs from a topic are left in the
    // topic until its turn comes.
    for (side, edge) in [all[0].w + reach, -reach].into_iter().enumerate() {
        let mut y = (height - heights[side]) / 2.;
        for &c in &sides[side] {
            (all[c].x, all[c].y) = (edge, y);
            y += all[c].span + gap * 2.;
        }
    }
    for i in 1..all.len() {
        let children = std::mem::take(&mut all[i].children);
        let p = &all[i];
        let (top, x) = (p.y, if p.left { p.x - p.w } else { p.x });
        let next = if p.left { x - reach } else { x + p.w + reach };
        let mut y = top + (p.span - stacked(all, &children, gap)) / 2.;
        (all[i].x, all[i].y) = (x, top + (p.span - p.h) / 2.);
        for &c in &children {
            (all[c].x, all[c].y) = (next, y);
            y += all[c].span + gap;
        }
        all[i].children = children;
    }
    all[0].children = sides.concat();
    height
}

fn topic(dr: &mut Drawing, p: &Placed<'_>, x: f64, y: f64, ctx: &Context<'_>) {
    let st = &ctx.style;
    let (w, h, color) = (p.w, p.h, p.color);
    let mut fill = Some(match p.depth {
        0 => color.to_owned(),
        1 => tint(color, 0.22),
        _ => tint(color, 0.1),
    });
    let mut stroke = (p.depth > 0).then_some(color);
    let mut text = if p.depth == 0 { on_color(color) } else { &st.text };
    for name in &p.topic.classes {
        let Some(class) = st.classes.get(name).and_then(|c| c.node.as_ref()) else {
            ctx.warn_once(Notice::named(Problem::UnknownClass, name));
            continue;
        };
        if let Some(own) = &class.fill {
            fill.clone_from(own);
        }
        stroke = class.stroke.as_deref().or(stroke);
        text = class.text.as_deref().unwrap_or(text);
    }
    let (cx, cy) = (x + w / 2., y + h / 2.);
    let ink = Ink { fill: fill.as_deref(), stroke, width: Some(st.node.paint.stroke_width), ..Ink::default() };
    let round = Some("round");
    match p.shape {
        TopicShape::Default => {
            let width = Some(line_width(ctx, p.depth));
            let ink = Ink { stroke: Some(color), width, cap: round, ..Ink::default() };
            dr.path(d!("M{} {}H{}", x, y + h, x + w), ink);
        }
        TopicShape::Circle => dr.path(ellipse(cx, cy, w / 2., h / 2.), ink),
        TopicShape::Hexagon => {
            let s = h * 0.3;
            let corners =
                [pt(x + s, y), pt(x + w - s, y), pt(x + w, cy), pt(x + w - s, y + h), pt(x + s, y + h), pt(x, cy)];
            dr.path(polygon(&corners), Ink { join: round, ..ink });
        }
        TopicShape::Cloud => dr.path(cloud(cx, cy, w / 2., h / 2.), Ink { join: round, ..ink }),
        TopicShape::Bang => dr.path(bang(cx, cy, w / 2., h / 2.), Ink { join: round, ..ink }),
        TopicShape::Rect => dr.path(rect(x, y, w, h, st.node.radius.min(1.)), ink),
        TopicShape::Round => dr.path(rect(x, y, w, h, st.node.radius.max(h * 0.3)), ink),
    }
    let top = if p.shape == TopicShape::Default {
        y + h - p.text.height - p.face.size * 0.25
    } else {
        cy - p.text.height / 2.
    };
    draw_lines(dr, &p.text, cx, top, Anchor::Middle, text, &p.face);
}

/// Bumps around an ellipse.
fn cloud(cx: f64, cy: f64, rx: f64, ry: f64) -> String {
    let count = 9;
    let at = |i: f64, x: f64, y: f64| {
        let a = i / f64::from(count) * PI * 2.;
        pt(cx + rx * x * a.cos(), cy + ry * y * a.sin())
    };
    let start = at(0., 0.86, 0.8);
    let mut out = d!("M{} {}", start.x, start.y);
    for i in 0..count {
        let end = at(f64::from((i + 1) % count), 0.86, 0.8);
        let bump = at(f64::from(i) + 0.5, 1.12, 1.12);
        out += &d!("Q{} {} {} {}", bump.x, bump.y, end.x, end.y);
    }
    out + "Z"
}

/// A burst of points around an ellipse.
fn bang(cx: f64, cy: f64, rx: f64, ry: f64) -> String {
    let points: Vec<Pt> = (0..28)
        .map(|i| {
            let a = f64::from(i) / 28. * PI * 2.;
            let r = if i % 2 == 0 { 1. } else { 0.82 };
            pt(cx + rx * r * a.cos(), cy + ry * r * a.sin())
        })
        .collect();
    polygon(&points)
}
