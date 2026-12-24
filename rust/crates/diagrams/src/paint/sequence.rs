//! Sequence diagrams: participants in columns wide enough for the words
//! between them, one row for each message or note, fragments boxed round the
//! columns they touch, and activations as bars on the lifelines.
mod draw;

use crate::{
    Context, Face, Painted,
    drawing::{Anchor, Drawing},
    model::{Event, Fragment, Sequence, Side},
    paint::graph::{draw_lines, ground},
    style::Style,
    text::{SetText, set},
};
use std::collections::BTreeMap;

struct Column {
    label: SetText,
    actor: bool,
    w: f64,
    h: f64,
    /// Its lifeline.
    x: f64,
}

/// A fragment, from its tag to its foot.
struct Boxed<'a> {
    kind: Fragment,
    text: Option<&'a SetText>,
    color: Option<&'a str>,
    top: f64,
    foot: f64,
    dividers: Vec<(f64, Option<&'a SetText>)>,
    /// First and last lifeline it touches, infinite when it touches none.
    left: f64,
    right: f64,
    depth: usize,
}

/// A participant at work.
struct Bar {
    column: usize,
    top: f64,
    foot: f64,
    depth: usize,
}

struct Plan<'a> {
    ctx: &'a Context<'a>,
    st: &'a Style,
    model: &'a Sequence,
    /// Names of participants, and every other word.
    face: Face,
    small: Face,
    row_gap: f64,
    columns: Vec<Column>,
    index: BTreeMap<&'a str, usize>,
}

/// Where the rows of a sequence stand.
struct Rows<'a> {
    frames: Vec<Boxed<'a>>,
    bars: Vec<Bar>,
    /// Number of the event and its height on the page.
    at: Vec<(usize, f64)>,
    foot: f64,
}

fn least(all: impl Iterator<Item = f64>) -> f64 {
    all.fold(f64::INFINITY, f64::min)
}
fn most(all: impl Iterator<Item = f64>) -> f64 {
    all.fold(f64::NEG_INFINITY, f64::max)
}

pub(crate) fn paint(model: &Sequence, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let st = &ctx.style;
    let fs = st.font.size;
    let mut plan = Plan::new(model, ctx);
    let texts = plan.words();
    let gaps = plan.gaps(&texts);

    let mut x = plan.columns.first().map_or(0., |c| c.w / 2. + fs) + plan.beside(&texts, Side::Left);
    for (column, gap) in plan.columns.iter_mut().zip(gaps) {
        column.x = x;
        x += gap;
    }
    let rightmost = plan.columns.last().map_or(0., |c| c.x + c.w / 2.);
    let beyond = plan.beside(&texts, Side::Right).max(plan.last_loop(&texts)).max(fs);

    let title_face = Face { size: st.font.title_size, ..plan.face.clone() };
    let title = title.map(|t| set(t, &title_face, x.max(st.node.max_width * 2.), ctx.measure));
    let margin = fs * 0.4 + if st.background.is_some() { fs * 0.6 } else { 0. };
    let names = if model.boxes.is_empty() { 0. } else { plan.small.size * 1.6 };
    let top = margin + title.as_ref().map_or(0., |t| t.height + fs * 0.6) + names;
    let head = plan.columns.iter().map(|c| c.h).fold(0., f64::max);

    let rows = plan.rows(&texts, top + head + plan.row_gap);
    let life_end = rows.foot + plan.row_gap * 0.5;
    let height = life_end + head + margin;
    let width = (rightmost + beyond + margin)
        .max(title.as_ref().map_or(0., |t| t.width + 2. * margin))
        .max(most(rows.frames.iter().map(|f| f.right + fs * 1.5 + margin)));

    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, width, height);
    if let Some(t) = &title {
        draw_lines(&mut dr, t, width / 2., margin, Anchor::Middle, &st.text, &title_face);
    }
    plan.draw_boxes(&mut dr, top - names, height - margin);
    plan.draw_frames(&mut dr, &rows.frames);
    plan.draw_lifelines(&mut dr, &rows.bars, top + head, life_end);
    let steps = plan.draw_rows(&mut dr, &rows, &texts);
    dr.end_steps();
    for column in &plan.columns {
        plan.draw_participant(&mut dr, column, top + head - column.h);
        plan.draw_participant(&mut dr, column, life_end);
    }
    Painted { drawing: dr, width, height, nodes: vec![], steps }
}

impl<'a> Plan<'a> {
    fn new(model: &'a Sequence, ctx: &'a Context<'a>) -> Self {
        let st = &ctx.style;
        let (font, node) = (&st.font, &st.node);
        let face = Face { family: font.family.clone(), size: font.size, weight: font.title_weight, italic: false };
        let small = Face { size: font.label_size, weight: font.weight, ..face.clone() };
        let column = |p: &crate::model::Participant| {
            let label = set(&p.label, &face, node.max_width, ctx.measure);
            let h = if p.actor { font.size * 2.4 + label.height + node.pad_y } else { label.height + 2. * node.pad_y };
            let w = (label.width + 2. * node.pad_x).max(font.size * 4.);
            Column { label, actor: p.actor, w, h, x: 0. }
        };
        Self {
            columns: model.participants.iter().map(column).collect(),
            index: model.participants.iter().enumerate().map(|(i, p)| (p.id.as_str(), i)).collect(),
            row_gap: font.size * 0.9,
            ctx,
            st,
            model,
            face,
            small,
        }
    }

    fn column(&self, id: &str) -> Option<usize> {
        self.index.get(id).copied()
    }

    /// First and last column of a note.
    fn span(&self, over: &[String]) -> Option<(usize, usize)> {
        let all = || over.iter().filter_map(|id| self.column(id));
        Some((all().min()?, all().max()?))
    }

    /// The words of every event, broken into lines.
    fn words(&self) -> Vec<Option<SetText>> {
        let widest = self.st.node.max_width;
        let words = |event: &Event| {
            let (text, widest) = match event {
                Event::Message { text, .. } => (text, widest * 1.6),
                Event::Note { text, .. } => (text, widest),
                Event::Open { text, .. } | Event::Else { text, .. } if !text.is_empty() => (text, widest * 1.6),
                _ => return None,
            };
            Some(set(text, &self.small, widest, self.ctx.measure))
        };
        self.model.events.iter().map(words).collect()
    }

    /// From each lifeline to the next, 0 after the last one.
    fn gaps(&self, texts: &[Option<SetText>]) -> Vec<f64> {
        let (fs, pad) = (self.st.font.size, self.st.node.pad_x);
        let columns = &self.columns;
        let mut gaps: Vec<f64> =
            columns.windows(2).map(|c| (c[0].w + c[1].w) / 2. + self.st.node_gap).chain([0.]).collect();
        let mut want = |a: usize, b: usize, width: f64| {
            if a == b {
                if a + 1 < columns.len() {
                    gaps[a] = gaps[a].max(width);
                }
                return;
            }
            let (first, last) = (a.min(b), a.max(b));
            let have: f64 = gaps[first..last].iter().fold(0., |sum, g| sum + g);
            if have < width {
                gaps[last - 1] += width - have;
            }
        };
        for (event, text) in self.model.events.iter().zip(texts) {
            let Some(t) = text else { continue };
            match event {
                Event::Message { from, to, number, .. } => {
                    let (Some(a), Some(b)) = (self.column(from), self.column(to)) else { continue };
                    let room = fs * if a == b { 3. } else { 1.6 };
                    want(a, b, t.width + room + if number.is_some() { fs * 1.4 } else { 0. });
                }
                Event::Note { over, side, .. } => {
                    let Some((first, last)) = self.span(over) else { continue };
                    let w = t.width + 2. * pad * 0.8;
                    match side {
                        Side::Right => want(first, first, w + fs),
                        Side::Left if first > 0 => want(first - 1, first - 1, w + fs),
                        _ if last > first => want(first, last, w - (columns[first].w + columns[last].w) / 4.),
                        _ => {}
                    }
                }
                _ => {}
            }
        }
        gaps
    }

    /// Room for the notes outside the first or the last lifeline.
    fn beside(&self, texts: &[Option<SetText>], outside: Side) -> f64 {
        let edge = if outside == Side::Left { Some(0) } else { self.columns.len().checked_sub(1) };
        let room = |(event, text): (&Event, &Option<SetText>)| match (event, text) {
            (Event::Note { over, side, .. }, Some(t)) if *side == outside => {
                let first = self.column(over.first()?);
                (first.is_some() && first == edge).then_some(t.width + 2. * self.st.node.pad_x + self.st.font.size)
            }
            _ => None,
        };
        self.model.events.iter().zip(texts).filter_map(room).fold(0., f64::max)
    }

    /// Room for what the last participant says to itself.
    fn last_loop(&self, texts: &[Option<SetText>]) -> f64 {
        let room = |(event, text): (&Event, &Option<SetText>)| match (event, text) {
            (Event::Message { from, to, .. }, Some(t)) if from == to => {
                (self.column(from)? + 1 == self.columns.len()).then_some(t.width + self.st.font.size * 3.)
            }
            _ => None,
        };
        self.model.events.iter().zip(texts).filter_map(room).fold(0., f64::max)
    }

    /// Set the events one under another from `y` on.
    fn rows(&self, texts: &'a [Option<SetText>], mut y: f64) -> Rows<'a> {
        let (fs, gap) = (self.st.font.size, self.row_gap);
        let node = &self.st.node;
        let mut frames: Vec<Boxed<'a>> = vec![];
        let mut open: Vec<usize> = vec![];
        let mut at = vec![];
        let mut work = Work::default();
        for (k, event) in self.model.events.iter().enumerate() {
            let text = texts[k].as_ref();
            let mut touch = |left: f64, right: f64| {
                for &f in &open {
                    frames[f].left = frames[f].left.min(left);
                    frames[f].right = frames[f].right.max(right);
                }
            };
            match event {
                Event::Message { from, to, activate, deactivate, .. } => {
                    let (Some(a), Some(b), Some(t)) = (self.column(from), self.column(to), text) else { continue };
                    y += t.height;
                    at.push((k, y));
                    let (xa, xb) = (self.columns[a].x, self.columns[b].x);
                    touch(xa.min(xb), xa.max(xb) + if a == b { t.width + fs * 2. } else { 0. });
                    if a == b {
                        y += fs * 1.4;
                    }
                    if *activate {
                        work.begin(b, y);
                    }
                    if *deactivate {
                        work.end(a, y);
                    }
                    y += gap;
                }
                Event::Note { over, side, .. } => {
                    let (Some((a, b)), Some(t)) = (self.span(over), text) else { continue };
                    at.push((k, y));
                    let beside = |s: Side| if *side == s { t.width + 2. * node.pad_x } else { 0. };
                    touch(self.columns[a].x - beside(Side::Left), self.columns[b].x + beside(Side::Right));
                    y += t.height + 2. * node.pad_y * 0.8 + gap;
                }
                Event::Activate { id } => {
                    if let Some(c) = self.column(id) {
                        work.begin(c, y - gap / 2.);
                    }
                }
                Event::Deactivate { id } => {
                    if let Some(c) = self.column(id) {
                        work.end(c, y - gap / 2.);
                    }
                }
                Event::Open { kind, color, .. } => {
                    open.push(frames.len());
                    frames.push(Boxed {
                        kind: *kind,
                        text,
                        color: color.as_deref(),
                        top: y,
                        foot: y,
                        dividers: vec![],
                        left: f64::INFINITY,
                        right: f64::NEG_INFINITY,
                        depth: open.len() - 1,
                    });
                    let words = text.map_or(0., |t| t.height) + self.small.size * 0.4;
                    y += match kind {
                        Fragment::Rect => gap / 2.,
                        _ => (self.small.size * 1.6).max(words) + gap / 2.,
                    };
                }
                Event::Else { .. } => {
                    if let Some(&f) = open.last() {
                        frames[f].dividers.push((y, text));
                    }
                    y += text.map_or(self.small.size, |t| t.height) + gap * 0.6;
                }
                Event::Close => {
                    if let Some(f) = open.pop() {
                        frames[f].foot = y;
                    }
                    y += gap * 0.6;
                }
            }
        }
        for f in open {
            frames[f].foot = y;
        }
        Rows { frames, bars: work.finish(y), at, foot: y }
    }
}

/// Participants at work, in the order they first were.
#[derive(Default)]
struct Work {
    since: Vec<(usize, Vec<f64>)>,
    bars: Vec<Bar>,
}

impl Work {
    fn begin(&mut self, column: usize, y: f64) {
        match self.since.iter_mut().find(|(c, _)| *c == column) {
            Some((_, stack)) => stack.push(y),
            None => self.since.push((column, vec![y])),
        }
    }
    fn end(&mut self, column: usize, foot: f64) {
        let Some((_, stack)) = self.since.iter_mut().find(|(c, _)| *c == column) else { return };
        if let Some(top) = stack.pop() {
            self.bars.push(Bar { column, top, foot, depth: stack.len() });
        }
    }
    fn finish(self, foot: f64) -> Vec<Bar> {
        let mut bars = self.bars;
        for (column, stack) in self.since {
            let left = stack.into_iter().enumerate().rev();
            bars.extend(left.map(|(depth, top)| Bar { column, top, foot, depth }));
        }
        bars
    }
}
