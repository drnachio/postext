//! Git graphs: a lane for each branch in its own colour and the commits along
//! it in the order they were made. A branch leaves its commit with a rounded
//! turn and a merge joins from the other lane. Lanes run across or down and
//! words always stand level.
use super::{
    common::{color_at, face, head, on_color, title_room},
    graph::ground,
};
use crate::{
    Context, Face, Notice, Painted, Problem,
    drawing::{Anchor, Drawing, Ink, Pt, Type, d, ellipse, polygon, pt, rect},
    model::{Commit, CommitForm, Direction, GitGraph, Lane},
    style::tint,
};
use std::collections::{HashMap, HashSet};

/// The faces of a graph and the room that the words of a commit take.
struct Words<'a> {
    ctx: &'a Context<'a>,
    label: Face,
    name: Face,
    tag: Face,
    /// Advance of a line of labels.
    line: f64,
}

impl Words<'_> {
    fn width(&self, text: &str, face: &Face) -> f64 {
        (self.ctx.measure)(text, face)
    }
    fn id(&self, c: &Commit) -> f64 {
        if c.named { self.width(&c.id, &self.label) } else { 0. }
    }
    fn tags(&self, c: &Commit) -> f64 {
        c.tags.iter().fold(0., |sum, t| sum + self.width(t, &self.tag) + self.tag.size * 1.4)
    }
    fn widest(&self, c: &Commit) -> f64 {
        self.id(c).max(self.tags(c))
    }
}

/// Where lanes and commits stand.
struct Grid {
    across: bool,
    /// Drawn from the foot up.
    reverse: bool,
    origin: Pt,
    lane_gap: f64,
    length: f64,
}

impl Grid {
    fn at(&self, lane: usize, along: f64) -> Pt {
        let Pt { x, y } = self.origin;
        let lane = lane as f64 * self.lane_gap;
        if self.across {
            pt(x + along, y + lane)
        } else {
            pt(x + lane, if self.reverse { y + self.length - along } else { y + along })
        }
    }

    /// The line between two lanes. One that branches off turns across first
    /// and then runs along, one that merges runs along and then turns.
    fn turn(&self, a: Pt, b: Pt, r: f64, branches: bool) -> String {
        let sign = |n: f64, otherwise: f64| if n == 0. { otherwise } else { n.signum() };
        let sx = sign(b.x - a.x, 1.);
        let sy = sign(b.y - a.y, if !self.across && self.reverse { -1. } else { 1. });
        if self.across == branches {
            d!("M{} {}V{}Q{} {} {} {}H{}", a.x, a.y, b.y - sy * r, a.x, b.y, a.x + sx * r, b.y, b.x)
        } else {
            d!("M{} {}H{}Q{} {} {} {}V{}", a.x, a.y, b.x - sx * r, b.x, a.y, b.x, a.y + sy * r, b.y)
        }
    }
}

/// How far along its lane each commit stands, its words clear of those of
/// the commit before.
fn spread(model: &GitGraph, words: &Words<'_>, across: bool) -> Vec<f64> {
    let fs = words.ctx.style.font.size;
    let mut at = 0.;
    let mut out = Vec::with_capacity(model.commits.len());
    for (i, c) in model.commits.iter().enumerate() {
        if i > 0 {
            let need = if across {
                (words.widest(&model.commits[i - 1]) + words.widest(c)) / 2. + fs * 0.7
            } else {
                words.line * 1.5
            };
            at += need.max(fs * 2.3);
        }
        out.push(at);
    }
    out
}

pub(crate) fn paint(model: &GitGraph, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let st = &ctx.style;
    let (fs, edge) = (st.font.size, st.edge.width);
    let size = st.font.label_size;
    let words = Words {
        ctx,
        label: face(st, size, st.font.weight),
        name: face(st, size, st.font.title_weight),
        tag: face(st, size * 0.92, st.font.weight),
        line: size * 1.25,
    };
    let commits = &model.commits;
    if commits.is_empty() {
        ctx.warn_once(Notice::new(Problem::ChartDataMissing));
    }
    let across = model.direction == Direction::Lr;
    // Lanes by their order, or else as the branches were made.
    let mut lanes: Vec<(f64, &Lane)> =
        model.branches.iter().enumerate().map(|(i, b)| (b.order.unwrap_or(i as f64) + 0., b)).collect();
    lanes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let lane_of: HashMap<&str, usize> = lanes.iter().enumerate().map(|(k, (_, b))| (b.name.as_str(), k)).collect();
    let lane = |c: &Commit| lane_of.get(c.branch.as_str()).copied().unwrap_or(0);

    let line = words.line;
    let named = commits.iter().any(|c| c.named);
    let tagged = commits.iter().any(|c| !c.tags.is_empty());
    let dot = fs * 0.42;
    let names = lanes.iter().map(|(_, b)| words.width(&b.name, &words.name));
    let name_w = names.fold(0., f64::max) + fs * 0.9;
    let along = spread(model, &words, across);
    let length = along.last().copied().unwrap_or(0.);
    let tag_h = if tagged { line * 1.35 } else { 0. };
    let lane_gap = if across {
        fs * 1.5 + if named { line * 1.15 } else { 0. } + tag_h
    } else {
        let beside =
            |c: &Commit| words.id(c) + if c.tags.is_empty() { 0. } else { words.tags(c) + fs * 0.4 } + fs * 1.6;
        commits.iter().map(beside).fold((fs * 2.4).max(name_w + fs * 0.4), f64::max)
    };
    let margin = fs * 0.5;
    let room = if across { commits.iter().map(|c| words.widest(c) / 2.).fold(fs, f64::max) } else { line };
    let w = if across {
        name_w + fs + length + room + margin
    } else {
        margin + name_w / 2. + lanes.len() as f64 * lane_gap
    };
    let title_h = title_room(ctx, title, w, st.font.title_weight);
    let head_h = if across { tag_h + dot + margin } else { line * 1.6 + margin };
    let h = if across {
        let foot = if named { line * 1.2 } else { 0. };
        title_h + head_h + lanes.len().saturating_sub(1) as f64 * lane_gap + dot + foot + margin
    } else {
        title_h + head_h + length + room + margin
    };
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, w, h);
    let top = head(ctx, &mut dr, title, w, fs * 0.3) + head_h;
    let grid = Grid {
        across,
        reverse: model.direction == Direction::Bt,
        origin: pt(if across { name_w + fs } else { margin + name_w / 2. }, top),
        lane_gap,
        length,
    };
    let places: Vec<Pt> = commits.iter().zip(&along).map(|(c, a)| grid.at(lane(c), *a)).collect();

    // Guides and names of the lanes.
    let used: HashSet<&str> = commits.iter().map(|c| c.branch.as_str()).collect();
    for (k, (_, b)) in lanes.iter().enumerate() {
        let color = color_at(ctx, k);
        let (guide, a, z) = (tint(color, 0.35), grid.at(k, 0.), grid.at(k, length));
        let dash = Some(vec![edge * 3., edge * 3.]);
        let ink = Ink { stroke: Some(&guide), width: Some(edge * 0.8), dash, ..Ink::default() };
        dr.path(d!("M{} {}L{} {}", a.x, a.y, z.x, z.y), ink);
        let (w, h) = (words.width(&b.name, &words.name) + fs * 0.6, line * 1.05);
        let (x, y) = if across {
            (fs * 0.1, a.y - h / 2.)
        } else {
            (a.x - w / 2., if grid.reverse { z.y + line * 0.4 } else { top - head_h + margin * 0.5 })
        };
        let fill = if used.contains(b.name.as_str()) { color.to_owned() } else { tint(color, 0.4) };
        dr.path(rect(x, y, w, h, h / 2.), Ink { fill: Some(&fill), ..Ink::default() });
        let weight = Some(words.name.weight);
        let set = Type { size, color: on_color(color), anchor: Anchor::Middle, weight, ..Type::default() };
        dr.text(x + w / 2., y + h * 0.72, &b.name, set);
    }

    // The lines between commits.
    let r = (lane_gap / 2.).min(fs * 0.9);
    let index: HashMap<&str, usize> = commits.iter().enumerate().map(|(i, c)| (c.id.as_str(), i)).collect();
    let mut seen = HashSet::new();
    let first: HashSet<&str> = commits.iter().filter(|c| seen.insert(&c.branch)).map(|c| c.id.as_str()).collect();
    for (c, &b) in commits.iter().zip(&places) {
        for (k, parent) in c.parents.iter().enumerate() {
            let Some(&j) = index.get(parent.as_str()) else { continue };
            let (p, a) = (&commits[j], places[j]);
            let same = p.branch == c.branch;
            let branches = k == 0 && !same && first.contains(c.id.as_str());
            let color = color_at(ctx, lane(if same || branches { c } else { p }));
            let (stroke, width, cap) = (Some(color), Some(edge * 2.), Some("round"));
            if same {
                dr.path(d!("M{} {}L{} {}", a.x, a.y, b.x, b.y), Ink { stroke, width, cap, ..Ink::default() });
            } else {
                let ink = Ink { stroke, width, cap, join: Some("round"), ..Ink::default() };
                dr.path(grid.turn(a, b, r, branches), ink);
            }
        }
    }
    for (c, p) in commits.iter().zip(places) {
        commit(&mut dr, &words, c, p, color_at(ctx, lane(c)), across);
    }
    Painted { drawing: dr, width: w, height: h, nodes: vec![], steps: 0 }
}

/// A commit with its id and its tags.
fn commit(dr: &mut Drawing, words: &Words<'_>, c: &Commit, p: Pt, color: &str, across: bool) {
    let st = &words.ctx.style;
    let (fs, edge) = (st.font.size, st.edge.width);
    let dot = fs * 0.42;
    let paper = st.edge.label_background.as_deref().or(st.background.as_deref()).unwrap_or("#ffffff");
    let ink = Ink { fill: Some(color), stroke: Some(paper), width: Some(edge), ..Ink::default() };
    if c.form == CommitForm::Highlight {
        dr.path(rect(p.x - dot, p.y - dot, dot * 2., dot * 2., dot * 0.2), ink);
    } else {
        dr.path(ellipse(p.x, p.y, dot, dot), ink);
    }
    let hole = |r: f64| ellipse(p.x, p.y, r, r);
    match c.form {
        CommitForm::Merge => dr.path(hole(dot * 0.5), Ink { fill: Some(paper), ..Ink::default() }),
        CommitForm::CherryPick => dr.path(hole(dot * 0.32), Ink { fill: Some(paper), ..Ink::default() }),
        CommitForm::Reverse => {
            let s = dot * 0.5;
            let (l, r, t, b) = (p.x - s, p.x + s, p.y - s, p.y + s);
            let width = Some(edge * 1.4);
            let ink = Ink { stroke: Some(paper), width, cap: Some("round"), ..Ink::default() };
            dr.path(d!("M{} {}L{} {}M{} {}L{} {}", l, t, r, b, r, t, l, b), ink);
        }
        CommitForm::Normal | CommitForm::Highlight => {}
    }
    if c.named {
        let size = words.label.size;
        let set = Type { size, color: &st.text, ..Type::default() };
        if across {
            dr.text(p.x, p.y + dot + words.line * 0.95, &c.id, Type { anchor: Anchor::Middle, ..set });
        } else {
            dr.text(p.x + dot + fs * 0.4, p.y + size * 0.35, &c.id, set);
        }
    }
    let mut x = if across {
        p.x - words.tags(c) / 2.
    } else {
        p.x + dot + fs * 0.4 + words.id(c) + if c.named { fs * 0.4 } else { 0. }
    };
    let (size, fill) = (words.tag.size, tint(color, 0.18));
    for t in &c.tags {
        let (w, h) = (words.width(t, &words.tag) + size * 1.1, size * 1.35);
        let y = if across { p.y - dot - fs * 0.3 - h } else { p.y - h / 2. };
        let nib = h * 0.4;
        let label = [pt(x + nib, y), pt(x + w, y), pt(x + w, y + h), pt(x + nib, y + h), pt(x, y + h / 2.)];
        let width = Some(st.node.paint.stroke_width);
        let ink = Ink { fill: Some(&fill), stroke: Some(color), width, join: Some("round"), ..Ink::default() };
        dr.path(polygon(&label), ink);
        let set = Type { size, color: &st.text, anchor: Anchor::Middle, ..Type::default() };
        dr.text(x + nib + (w - nib) / 2., y + h * 0.72, t, set);
        x += w + size * 0.3;
    }
}
