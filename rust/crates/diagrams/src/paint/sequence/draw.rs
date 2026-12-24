//! Drawing of a sequence once its columns and rows have their places.
use super::{Bar, Boxed, Column, Plan, Rows, least, most};
use crate::{
    drawing::{Anchor, Drawing, Ink, Type, ellipse, polygon, pt, rect},
    model::{Event, Fragment, Head, Line, Side, Tip},
    paint::{
        edges::{Ends, draw_end},
        graph::draw_lines,
        shapes::raw,
    },
    pattern::re,
    style::ArrowHead,
    text::{SetText, plain},
};

/// -1, 0 or 1.
fn sign(n: f64) -> f64 {
    if n == 0. { 0. } else { n.signum() }
}

fn tag(kind: Fragment) -> &'static str {
    match kind {
        Fragment::Loop => "loop",
        Fragment::Alt => "alt",
        Fragment::Opt => "opt",
        Fragment::Par => "par",
        Fragment::Critical => "critical",
        Fragment::Break => "break",
        Fragment::Rect => "rect",
        Fragment::Group => "group",
    }
}

/// The condition of a fragment in its brackets.
fn bracket(t: &SetText) -> SetText {
    let mut t = t.clone();
    if let Some(first) = t.lines.first_mut() {
        first.insert(0, '[');
    }
    if let Some(last) = t.lines.last_mut() {
        last.push(']');
    }
    t
}

/// The colour of a `rect` fragment, written as `rgb(…)`, `rgba(…)` or
/// `#rrggbb`.
fn css_color(s: &str) -> Option<String> {
    let s = crate::text::trim(s);
    if re!(r"^#[0-9a-f]{3,8}$", "i").test(s) {
        return Some(s.into());
    }
    let m = re!(r"^rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)", "i").find(s)?;
    let channel = |i: usize| m.at(i).parse::<u32>().unwrap_or(255);
    Some(format!("#{:02x}{:02x}{:02x}", channel(1), channel(2), channel(3)))
}

impl Plan<'_> {
    fn group_ink(&self) -> Ink<'_> {
        let paint = &self.st.group.paint;
        Ink { stroke: Some(&paint.stroke), width: Some(paint.stroke_width), ..Ink::default() }
    }

    /// Bold words of the size of labels.
    fn strong<'b>(&'b self, color: &'b str, anchor: Anchor) -> Type<'b> {
        Type {
            size: self.small.size,
            color,
            weight: Some(self.st.font.title_weight),
            italic: false,
            anchor,
            family: Some(&self.st.font.family),
        }
    }

    /// The boxes that hold several participants.
    pub(super) fn draw_boxes(&self, dr: &mut Drawing, top: f64, foot: f64) {
        let fs = self.st.font.size;
        let paint = &self.st.group.paint;
        for (i, frame) in self.model.boxes.iter().enumerate() {
            let own = || {
                let all = self.model.participants.iter().zip(&self.columns);
                all.filter(|(p, _)| p.frame == Some(i)).map(|(_, c)| c)
            };
            if own().next().is_none() {
                continue;
            }
            let left = least(own().map(|c| c.x - c.w / 2.)) - fs * 0.5;
            let right = most(own().map(|c| c.x + c.w / 2.)) + fs * 0.5;
            dr.path(
                rect(left, top, right - left, foot - top, self.st.group.radius),
                Ink { fill: paint.fill.as_deref(), ..self.group_ink() },
            );
            let words = self.strong(&paint.text, Anchor::Middle);
            dr.text((left + right) / 2., top + self.small.size * 1.15, &frame.label, words);
        }
    }

    /// Fragments, the outermost first.
    pub(super) fn draw_frames(&self, dr: &mut Drawing, frames: &[Boxed<'_>]) {
        let mut frames: Vec<_> = frames.iter().collect();
        frames.sort_by_key(|f| f.depth);
        for f in frames {
            self.draw_frame(dr, f);
        }
    }

    fn draw_frame(&self, dr: &mut Drawing, f: &Boxed<'_>) {
        let st = self.st;
        let (fs, size) = (st.font.size, self.small.size);
        let paint = &st.group.paint;
        let first = self.columns.first().map_or(0., |c| c.x);
        let known = |x: f64| if x.is_finite() { x } else { first };
        let around = fs * 0.9 - f.depth as f64 * fs * 0.25;
        let x0 = known(f.left) - around - fs * 0.6;
        let x1 = known(f.right) + around + fs * 0.6;
        let area = rect(x0, f.top, x1 - x0, f.foot - f.top, 0.);
        let fill = paint.fill.as_deref().or(st.note.fill.as_deref());
        if f.kind == Fragment::Rect {
            let own = f.color.and_then(css_color);
            dr.path(area, Ink { fill: own.as_deref().or(fill), opacity: Some(0.5), ..Ink::default() });
            return;
        }
        dr.path(area, self.group_ink());
        let words = self.strong(&paint.text, Anchor::Start);
        let strong = crate::Face { weight: st.font.title_weight, ..self.small.clone() };
        let tag = tag(f.kind);
        let w = (self.ctx.measure)(tag, &strong) + fs * 0.9;
        let h = size * 1.45;
        let corners = [
            pt(x0, f.top),
            pt(x0 + w, f.top),
            pt(x0 + w, f.top + h * 0.7),
            pt(x0 + w - fs * 0.35, f.top + h),
            pt(x0, f.top + h),
        ];
        dr.path(polygon(&corners), Ink { fill, ..self.group_ink() });
        dr.text(x0 + fs * 0.4, f.top + h * 0.72, tag, words);
        // Every condition starts beside the tag, clear of the lifelines.
        let condition = |dr: &mut Drawing, t: &SetText, y: f64| {
            let (x, y) = (x0 + w + fs * 0.5, y + size * 0.15);
            draw_lines(dr, &bracket(t), x, y, Anchor::Start, &paint.text, &self.small);
        };
        if let Some(t) = f.text {
            condition(dr, t, f.top);
        }
        for (y, text) in &f.dividers {
            let dash = vec![paint.stroke_width * 4. + 1., paint.stroke_width * 3. + 1.];
            dr.path(raw!("M{} {}H{}", x0, *y, x1), Ink { dash: Some(dash), ..self.group_ink() });
            if let Some(t) = text {
                condition(dr, t, *y);
            }
        }
    }

    pub(super) fn draw_lifelines(&self, dr: &mut Drawing, bars: &[Bar], top: f64, foot: f64) {
        let st = self.st;
        let fs = st.font.size;
        for c in &self.columns {
            let dash = Some(vec![fs * 0.3, fs * 0.25]);
            let ink = Ink { width: Some(st.edge.width * 0.8), dash, ..self.group_ink() };
            dr.path(raw!("M{} {}V{}", c.x, top, foot), ink);
        }
        let w = fs * 0.6;
        for b in bars {
            let x = self.columns[b.column].x - w / 2. + b.depth as f64 * w * 0.4;
            let area = rect(x, b.top, w, (fs * 0.6).max(b.foot - b.top), 0.);
            let fill = st.note.fill.as_deref().or(st.node.paint.fill.as_deref());
            dr.path(area, Ink { fill, ..self.node_ink(1.) });
        }
    }

    fn node_ink(&self, times: f64) -> Ink<'_> {
        let paint = &self.st.node.paint;
        Ink { stroke: Some(&paint.stroke), width: Some(paint.stroke_width * times), ..Ink::default() }
    }

    /// From a lifeline to the side of its bar at `y`, the way `toward` goes.
    fn shift(&self, bars: &[Bar], column: usize, y: f64, toward: f64) -> f64 {
        let w = self.st.font.size * 0.6;
        let here = bars.iter().filter(|b| b.column == column && b.top <= y && y <= b.foot);
        let deepest = here.map(|b| b.depth).max();
        deepest.map_or(0., |d| (w / 2. + d as f64 * w * 0.4) * sign(if toward == 0. { 1. } else { toward }))
    }

    /// Messages and notes, each a step of its own. Tells how many.
    pub(super) fn draw_rows(&self, dr: &mut Drawing, rows: &Rows<'_>, texts: &[Option<SetText>]) -> usize {
        for (step, &(k, y)) in rows.at.iter().enumerate() {
            dr.step(step + 1);
            let Some(t) = &texts[k] else { continue };
            match &self.model.events[k] {
                event @ Event::Message { .. } => self.draw_message(dr, event, t, y, &rows.bars),
                Event::Note { over, side, .. } => self.draw_note(dr, over, *side, t, y),
                _ => {}
            }
        }
        rows.at.len()
    }

    fn draw_message(&self, dr: &mut Drawing, event: &Event, t: &SetText, y: f64, bars: &[Bar]) {
        let Event::Message { from, to, line, head, number, .. } = event else { return };
        let (Some(ai), Some(bi)) = (self.column(from), self.column(to)) else { return };
        let st = self.st;
        let edge = &st.edge;
        let (fs, size) = (st.font.size, self.small.size);
        let (a, b) = (self.columns[ai].x, self.columns[bi].x);
        let ink = Ink {
            stroke: Some(&edge.color),
            width: Some(edge.width),
            dash: (*line == Line::Dotted).then(|| vec![fs * 0.35, fs * 0.25]),
            ..Ink::default()
        };
        let ends = Ends {
            color: &edge.color,
            width: edge.width,
            paper: edge.label_background.as_deref().or(st.background.as_deref()).unwrap_or("#ffffff"),
            size: edge.cap_size,
            head: if *head == Head::Async { ArrowHead::Line } else { edge.arrow_head },
        };
        let end = match head {
            Head::Arrow | Head::Async => Tip::Arrow,
            Head::Cross => Tip::Cross,
            Head::None | Head::Open => Tip::None,
        };
        let dir = sign(b - a);
        if ai == bi {
            let x = a + self.shift(bars, ai, y, 1.);
            let (w, h) = (fs * 1.8, fs * 1.4);
            let back = if end == Tip::None { 0. } else { edge.cap_size * 0.85 };
            dr.path(raw!("M{} {}H{}V{}H{}", x, y, x + w, y + h, x + back), ink);
            draw_end(dr, end, pt(x, y + h), pt(-1., 0.), &ends);
            let words = x + w + fs * 0.3;
            draw_lines(dr, t, words, y - t.height + size * 0.05, Anchor::Start, &edge.text, &self.small);
        } else {
            let x0 = a + self.shift(bars, ai, y, dir);
            let x1 = b - self.shift(bars, bi, y, dir);
            let pulled = end == Tip::Arrow && ends.head != ArrowHead::Line;
            let back = if pulled { edge.cap_size * 0.85 } else { 0. };
            dr.path(raw!("M{} {}H{}", x0, y, x1 - dir * back), ink);
            draw_end(dr, end, pt(x1, y), pt(dir, 0.), &ends);
            let top = y - t.height - size * 0.2;
            draw_lines(dr, t, (a + b) / 2., top, Anchor::Middle, &edge.text, &self.small);
        }
        if let Some(number) = number {
            let r = fs * 0.55;
            let aside = if ai == bi { 0. } else { dir * (self.shift(bars, ai, y, 1.) + r * 0.2) };
            dr.path(ellipse(a + aside, y, r, r), Ink { fill: Some(&edge.color), ..Ink::default() });
            let color = edge.label_background.as_deref().unwrap_or("#ffffff");
            let words = Type { size: fs * 0.7, ..self.strong(color, Anchor::Middle) };
            dr.text(a + aside, y + fs * 0.27, &plain(*number), words);
        }
    }

    fn draw_note(&self, dr: &mut Drawing, over: &[String], side: Side, t: &SetText, y: f64) {
        let (Some(beside), Some((first, last))) = (over.iter().find_map(|id| self.column(id)), self.span(over)) else {
            return;
        };
        let (fs, node, paint) = (self.st.font.size, &self.st.node, &self.st.note);
        let beside = self.columns[beside].x;
        let own = t.width + 2. * node.pad_x * 0.8;
        let h = t.height + 2. * node.pad_y * 0.8;
        let (x, w) = match side {
            Side::Left => (beside - fs * 0.6 - own, own),
            Side::Right => (beside + fs * 0.6, own),
            _ => {
                let (left, right) = (self.columns[first].x, self.columns[last].x);
                let w = own.max(right - left + fs * 2.);
                ((left + right) / 2. - w / 2., w)
            }
        };
        let c = w.min(h) * 0.25;
        let corners = [pt(x, y), pt(x + w - c, y), pt(x + w, y + c), pt(x + w, y + h), pt(x, y + h)];
        let ink = Ink {
            fill: paint.fill.as_deref(),
            stroke: Some(&paint.stroke),
            width: Some(paint.stroke_width),
            ..Ink::default()
        };
        dr.path(polygon(&corners), ink);
        draw_lines(dr, t, x + w / 2., y + node.pad_y * 0.8, Anchor::Middle, &paint.text, &self.small);
    }

    /// A participant from `top` down: a box, or a figure over its name.
    pub(super) fn draw_participant(&self, dr: &mut Drawing, c: &Column, top: f64) {
        let paint = &self.st.node.paint;
        let fill = paint.fill.as_deref();
        if !c.actor {
            let area = rect(c.x - c.w / 2., top, c.w, c.h, self.st.node.radius);
            dr.path(area, Ink { fill, ..self.node_ink(1.) });
            let words = top + (c.h - c.label.height) / 2.;
            draw_lines(dr, &c.label, c.x, words, Anchor::Middle, &paint.text, &self.face);
            return;
        }
        let (fs, x) = (self.st.font.size, c.x);
        let head = fs * 0.42;
        let y = top + head;
        let ink = Ink { cap: Some("round"), ..self.node_ink(1.2) };
        dr.path(ellipse(x, y, head, head), Ink { fill, ..ink.clone() });
        let neck = y + head;
        let (hip, foot) = (neck + fs * 0.9, neck + fs * 1.55);
        let mut body = raw!("M{} {}V{}", x, neck, hip);
        body += &raw!("M{} {}H{}", x - fs * 0.6, neck + fs * 0.35, x + fs * 0.6);
        body += &raw!("M{} {}L{} {}L{} {}", x - fs * 0.55, foot, x, hip, x + fs * 0.55, foot);
        dr.path(body, ink);
        draw_lines(dr, &c.label, x, top + fs * 2.4, Anchor::Middle, &paint.text, &self.face);
    }
}
