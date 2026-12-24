//! Edges of a graph with their ends and their words.
use super::{Faces, NOTE, draw_lines, look::EdgeLook};
use crate::{
    Context,
    drawing::{Anchor, Drawing, Ink, Pt, pt, rect},
    layout::{Area, Routed},
    model::{Direction, Edge, Line},
    paint::{
        edges::{Ends, draw_end, pull, reach, rounded, shorten, spline, toward},
        shapes::raw,
    },
    style::Routing,
    text::{SetText, set},
};

pub(super) struct Edges<'a> {
    pub ctx: &'a Context<'a>,
    pub faces: &'a Faces,
    /// Direction of the ranks.
    pub direction: Direction,
    /// Where the layout stands in the drawing.
    pub origin: Pt,
}

fn along(direction: Direction) -> Pt {
    match direction {
        Direction::Tb => pt(0., 1.),
        Direction::Bt => pt(0., -1.),
        Direction::Lr => pt(1., 0.),
        Direction::Rl => pt(-1., 0.),
    }
}

/// How the ends of an edge are drawn.
fn ends<'a>(ctx: &'a Context<'_>, e: &Edge, look: &'a EdgeLook) -> Ends<'a> {
    let edge = &ctx.style.edge;
    let thick = e.line == Line::Thick;
    Ends {
        color: &look.color,
        width: if thick { look.width * 2.2 } else { look.width },
        paper: edge.label_background.as_deref().or(ctx.style.background.as_deref()).unwrap_or("#ffffff"),
        size: edge.cap_size * if thick { 1.25 } else { 1. },
        head: edge.arrow_head,
    }
}

impl Edges<'_> {
    pub fn draw(&self, dr: &mut Drawing, e: &Edge, route: &Routed, label: Option<&SetText>) {
        let st = &self.ctx.style;
        let look = EdgeLook::new(e, self.ctx);
        let p = ends(self.ctx, e, &look);
        let shift = |p: &Pt| pt(self.origin.x + p.x, self.origin.y + p.y);
        let routing = if e.classes.iter().any(|c| c == NOTE) { Routing::Straight } else { st.edge.routing };
        let mut line: Vec<Pt> = if routing == Routing::Orthogonal {
            route.ortho.iter().map(shift).collect()
        } else {
            [&route.start].into_iter().chain(&route.via).chain([&route.end]).map(shift).collect()
        };
        let Some(last) = line.len().checked_sub(1).filter(|n| *n > 0) else { return };
        let (start, end) = (line[0], line[last]);
        let pulls = (pull(e.start, p.size, p.head), pull(e.end, p.size, p.head));
        let (out, into);
        if routing == Routing::Spline {
            // The ends move along the ranks, so the curve meets them square.
            out = pt(-route.start_dir.x, -route.start_dir.y);
            into = route.end_dir;
            line[0] = pt(start.x - out.x * pulls.0, start.y - out.y * pulls.0);
            line[last] = pt(end.x - into.x * pulls.1, end.y - into.y * pulls.1);
        } else {
            out = toward(line[1], start);
            into = toward(line[last - 1], end);
            shorten(&mut line, last, last - 1, pulls.1);
            shorten(&mut line, 0, 1, pulls.0);
        }
        let path = match routing {
            Routing::Orthogonal => rounded(&line, st.edge.corner_radius),
            Routing::Straight => rounded(&line, 0.),
            Routing::Spline => {
                let dir = along(route.direction.unwrap_or(self.direction));
                spline(&line, dir, route.start_dir, route.end_dir)
            }
        };
        let gap = (p.width * 3.).max(2.);
        let ink = Ink {
            stroke: Some(&look.color),
            width: Some(p.width),
            dash: (e.line == Line::Dotted || look.dash).then(|| vec![gap, gap]),
            cap: Some("butt"),
            join: Some("round"),
            ..Ink::default()
        };
        dr.path(path, ink);
        draw_end(dr, e.end, end, into, &p);
        draw_end(dr, e.start, start, out, &p);
        if let (Some(t), Some(at)) = (label, &route.label) {
            self.draw_label(dr, t, shift(at), &look.text);
        }
        for (text, tip, dir, form) in [(&e.start_label, start, out, e.start), (&e.end_label, end, into, e.end)] {
            let Some(text) = text.as_ref().filter(|t| !t.is_empty()) else { continue };
            let size = st.font.label_size;
            let back = reach(form, p.size) + size * 0.4;
            let n = pt(-dir.y, dir.x);
            let t = set(text, &self.faces.label, st.node.max_width, self.ctx.measure);
            // Half the words across the line and a gap keep them clear of it.
            let gap = size * 0.35;
            let off = n.x.abs() * (t.width / 2. + gap) + n.y.abs() * (t.height / 2. + gap);
            let (x, y) = (tip.x - dir.x * back + n.x * off, tip.y - dir.y * back + n.y * off);
            draw_lines(dr, &t, x, y - t.height / 2., Anchor::Middle, &look.text, &self.faces.label);
        }
    }

    /// Words over the middle of an edge.
    fn draw_label(&self, dr: &mut Drawing, t: &SetText, at: Pt, color: &str) {
        let face = &self.faces.label;
        let (pad_x, pad_y) = (face.size * 0.3, face.size * 0.12);
        let top = at.y - t.height / 2.;
        if let Some(fill) = &self.ctx.style.edge.label_background {
            let (w, h) = (t.width + 2. * pad_x, t.height + 2. * pad_y);
            let area = rect(at.x - t.width / 2. - pad_x, top - pad_y, w, h, face.size * 0.2);
            dr.path(area, Ink { fill: Some(fill), ..Ink::default() });
        }
        draw_lines(dr, t, at.x, top, Anchor::Middle, color, face);
    }

    /// An edge back to its own node: a loop at the side of it, or above it
    /// when the ranks run sideways.
    pub fn draw_loop(&self, dr: &mut Drawing, e: &Edge, b: &Area, label: Option<&SetText>) {
        let st = &self.ctx.style;
        let look = EdgeLook::new(e, self.ctx);
        let p = ends(self.ctx, e, &look);
        let ink = Ink {
            stroke: Some(p.color),
            width: Some(p.width),
            dash: (e.line == Line::Dotted).then(|| vec![p.width * 3., p.width * 3.]),
            ..Ink::default()
        };
        let face = &self.faces.label;
        let words = |dr: &mut Drawing, t: &SetText, x: f64, top: f64, anchor: Anchor| {
            draw_lines(dr, t, x, top, anchor, &st.edge.text, face);
        };
        let Pt { x: ox, y: oy } = self.origin;
        let back = st.edge.cap_size * 0.8;
        if self.direction.sideways() {
            let y = oy + b.y - b.h / 2.;
            let (x0, x1) = (ox + b.x - b.w * 0.2, ox + b.x + b.w * 0.2);
            let r = (b.w * 0.2).max(st.font.size);
            let peak = y - r * 1.6;
            dr.path(raw!("M{} {}C{} {} {} {} {} {}", x0, y, x0 - r, peak, x1 + r, peak, x1, y - back), ink);
            draw_end(dr, e.end, pt(x1, y), pt(0., 1.), &p);
            if let Some(t) = label {
                words(dr, t, ox + b.x, y - r * 1.3 - face.size * 0.3 - t.height, Anchor::Middle);
            }
            return;
        }
        let x = ox + b.x + b.w / 2.;
        let (y0, y1) = (oy + b.y - b.h * 0.25, oy + b.y + b.h * 0.25);
        let r = (b.h * 0.45).max(st.font.size);
        let peak = x + r * 1.6;
        dr.path(raw!("M{} {}C{} {} {} {} {} {}", x, y0, peak, y0 - r, peak, y1 + r, x + back, y1), ink);
        draw_end(dr, e.end, pt(x, y1), pt(-1., 0.), &p);
        if let Some(t) = label {
            words(dr, t, x + r * 1.3 + face.size * 0.3, oy + b.y - t.height / 2., Anchor::Start);
        }
    }
}
