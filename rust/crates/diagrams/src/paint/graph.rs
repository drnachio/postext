//! Graph diagrams, sized in the fonts of the book and laid out in layers.
//! Groups are drawn first, then edges, then nodes and their words.
mod lines;
mod look;
mod table;

use crate::{
    Context, Face, NodeBox, Notice, Painted, Problem,
    drawing::{Anchor, Drawing, Ink, Type, pt, rect, sketch},
    layout::{Area, ClusterIn, EdgeIn, LayoutOptions, NodeIn, layered_compound},
    mermaid::common::safe_link,
    model::{Edge, Graph, Group, Line, Node, Shape, Side},
    paint::shapes::{self, outline},
    pattern::re,
    style::Style,
    text::{SetText, fixed, round, set, trim},
};
use lines::Edges;
use look::NodeLook;
use std::collections::BTreeMap;
use table::Table;

/// Class of the lines that tie notes to nodes, and start of the names of
/// notes.
const NOTE: &str = "__note";

struct Faces {
    node: Face,
    title: Face,
    label: Face,
    group: Face,
}

impl Faces {
    fn new(st: &Style) -> Self {
        let font = &st.font;
        let face = |size, weight| Face { family: font.family.clone(), size, weight, italic: false };
        Self {
            node: face(font.size, font.weight),
            title: face(font.size, font.title_weight),
            label: face(font.label_size, font.weight),
            group: face(font.label_size, font.title_weight),
        }
    }
}

/// A node with its words and its size.
struct Sized {
    w: f64,
    h: f64,
    text: SetText,
    table: Option<Table>,
    look: NodeLook,
}

/// Notes as nodes of their own, tied by a dotted line.
fn notes(model: &Graph) -> Vec<(Node, Edge)> {
    let one = |(i, note): (usize, &crate::model::Note)| {
        let node = Node {
            id: format!("{NOTE}{i}"),
            label: note.text.clone(),
            shape: Shape::Note,
            group: model.node(&note.target).and_then(|n| n.group.clone()),
            ..Node::default()
        };
        let (mut from, mut to) = (note.target.clone(), node.id.clone());
        if matches!(note.side, Side::Left | Side::Top) {
            std::mem::swap(&mut from, &mut to);
        }
        let classes = vec![NOTE.into()];
        (node, Edge { from, to, line: Line::Dotted, min_len: 1, classes, ..Edge::default() })
    };
    model.notes.iter().enumerate().map(one).collect()
}

fn size(n: &Node, ctx: &Context<'_>, faces: &Faces, sideways: bool) -> Sized {
    let st = &ctx.style;
    let base = if n.shape == Shape::Note { &st.note } else { &st.node.paint };
    let look = NodeLook::new(base, st.font.weight, &n.classes, n.style.as_ref(), ctx);
    if n.shape == Shape::Compartments {
        let (table, w, h) = Table::new(n, ctx, faces);
        return Sized { w, h, text: SetText::default(), table: Some(table), look };
    }
    let face = Face { weight: look.weight, ..faces.node.clone() };
    let text = set(&n.label, &face, st.node.max_width, ctx.measure);
    let (tw, th) = (text.width + 2. * st.node.pad_x, text.height + 2. * st.node.pad_y);
    let (mut w, mut h) = shapes::size(n.shape, tw, th, st.font.size);
    match n.shape {
        Shape::Bar if sideways => std::mem::swap(&mut w, &mut h),
        Shape::Rect | Shape::Round => w = w.max(st.font.size * 3.2),
        _ => {}
    }
    Sized { w, h, text, table: None, look }
}

/// Room beside a node for the loops of its edges to itself.
fn loop_room(n: &Node, s: &Sized, edges: &[(&Edge, Option<SetText>)], st: &Style, sideways: bool) -> f64 {
    let r = (if sideways { s.w } else { s.h } * 0.45).max(st.font.size);
    let room = |t: &SetText| if sideways { t.height } else { t.width } + st.font.label_size * 0.5;
    let own = edges.iter().filter(|(e, _)| e.from == n.id && e.to == n.id);
    own.map(|(_, label)| r * 1.4 + label.as_ref().map_or(0., room)).fold(0., f64::max)
}

/// How many groups hold this one.
fn depth(model: &Graph, group: &Group) -> usize {
    let above = |g: &&Group| model.groups.iter().find(|x| Some(&x.id) == g.parent.as_ref());
    std::iter::successors(Some(group), above).take(model.groups.len()).count()
}

pub(crate) fn paint(model: &Graph, ctx: &Context<'_>, title: Option<&str>) -> Painted {
    let st = &ctx.style;
    let faces = Faces::new(st);
    let sideways = model.direction.sideways();
    let widest = st.node.max_width;

    let notes = notes(model);
    let nodes: Vec<&Node> = model.nodes.iter().chain(notes.iter().map(|(n, _)| n)).collect();
    let edges = model.edges.iter().chain(notes.iter().map(|(_, e)| e));
    let label = |e: &Edge| {
        let text = e.label.as_ref().filter(|l| !l.is_empty())?;
        Some(set(text, &faces.label, widest, ctx.measure))
    };
    let edges: Vec<(&Edge, Option<SetText>)> = edges.map(|e| (e, label(e))).collect();
    let sized: Vec<Sized> = nodes.iter().map(|n| size(n, ctx, &faces, sideways)).collect();
    let titles: Vec<SetText> =
        model.groups.iter().map(|g| set(&g.label, &faces.group, widest * 1.6, ctx.measure)).collect();

    let nodes_in: Vec<NodeIn> = nodes
        .iter()
        .zip(&sized)
        .map(|(n, s)| NodeIn {
            id: n.id.clone(),
            w: s.w,
            h: s.h,
            cluster: n.group.clone().filter(|g| !g.is_empty()),
            extent: shapes::extent(n.shape),
            margin: loop_room(n, s, &edges, st, sideways),
            side_ports: matches!(n.shape, Shape::Diamond | Shape::Hexagon),
        })
        .collect();
    let size = st.font.label_size;
    let edges_in: Vec<EdgeIn> = edges
        .iter()
        .map(|(e, label)| {
            let invisible = e.line == Line::Invisible;
            let label = label.as_ref().filter(|_| !invisible);
            EdgeIn {
                from: e.from.clone(),
                to: e.to.clone(),
                min_len: e.min_len,
                label: label.map(|t| (t.width + size * 0.6, t.height + size * 0.3)),
                invisible,
            }
        })
        .collect();
    let clusters: Vec<ClusterIn> = model
        .groups
        .iter()
        .zip(&titles)
        .map(|(g, t)| {
            let named = !g.label.is_empty();
            ClusterIn {
                id: g.id.clone(),
                parent: g.parent.clone().filter(|p| !p.is_empty()),
                direction: g.direction,
                title_w: if named { t.width } else { 0. },
                title_h: if named { t.height + st.group.padding * 0.3 } else { 0. },
            }
        })
        .collect();
    let options = LayoutOptions {
        direction: model.direction,
        node_sep: st.node_gap,
        rank_sep: st.rank_gap,
        cluster_pad: st.group.padding,
        nudge: nudges(model, ctx),
    };
    let lay = layered_compound(&nodes_in, &edges_in, &clusters, &options);

    let title_face = Face { size: st.font.title_size, ..faces.title.clone() };
    let title = title.map(|t| set(t, &title_face, lay.width.max(widest * 2.), ctx.measure));
    let margin =
        st.edge.width.max(st.node.paint.stroke_width) * 2. + st.background.as_ref().map_or(0., |_| st.font.size);
    let top = margin + title.as_ref().map_or(0., |t| t.height + st.font.size * 0.6);
    let width = lay.width.max(title.as_ref().map_or(0., |t| t.width)) + 2. * margin;
    let height = lay.height + top + margin;
    let origin = pt(margin + (width - 2. * margin - lay.width) / 2., top);
    let mut dr = Drawing::new(&st.font.family);
    ground(&mut dr, st, width, height);
    if let Some(t) = &title {
        draw_lines(&mut dr, t, width / 2., margin, Anchor::Middle, &st.text, &title_face);
    }

    let areas: BTreeMap<&str, &Area> = lay.clusters.iter().map(|(id, a)| (id.as_str(), a)).collect();
    let mut groups: Vec<_> = model.groups.iter().zip(&titles).collect();
    groups.sort_by_cached_key(|(g, _)| depth(model, g));
    for (g, t) in groups {
        if let Some(b) = areas.get(g.id.as_str()) {
            let area = Area { x: origin.x + b.x, y: origin.y + b.y, ..**b };
            draw_group(&mut dr, g, t, &area, ctx, &faces);
        }
    }

    let areas: BTreeMap<&str, &Area> = lay.nodes.iter().map(|(id, a)| (id.as_str(), a)).collect();
    let lines = Edges { ctx, faces: &faces, direction: model.direction, origin };
    for (i, (e, label)) in edges.iter().enumerate().filter(|(_, (e, _))| e.line != Line::Invisible) {
        if e.from == e.to {
            if let Some(b) = areas.get(e.from.as_str()) {
                lines.draw_loop(&mut dr, e, b, label.as_ref());
            }
        } else if let Some(route) = lay.edges.get(&i) {
            lines.draw(&mut dr, e, route, label.as_ref());
        }
    }

    let mut boxes = vec![];
    for (n, s) in nodes.iter().zip(&sized) {
        let Some(b) = areas.get(n.id.as_str()) else { continue };
        let (x, y) = (origin.x + b.x - b.w / 2., origin.y + b.y - b.h / 2.);
        let area = Area { x, y, ..**b };
        draw_node(&mut dr, n, s, &area, st, &faces);
        if !n.id.starts_with(NOTE) {
            boxes.push(node_box(n, &area));
        }
    }
    Painted { drawing: dr, width, height, nodes: boxes, steps: 0 }
}

/// A drawn node as hosts read it.
fn node_box(n: &Node, area: &Area) -> NodeBox {
    let r = |v: f64| round(v * 100.) / 100.;
    let label = re!(r"<br\s*\/?>|\n", "i").replace(&n.label, |_| " ".into());
    let label = re!(r"\s+").replace(&label, |_| " ".into());
    let label = trim(&label);
    let link = n.link.as_deref().filter(|l| safe_link(l)).map(|l| trim(l).to_owned());
    NodeBox {
        id: n.id.clone(),
        x: r(area.x),
        y: r(area.y),
        width: r(area.w),
        height: r(area.h),
        label: if label.is_empty() { &n.id } else { label }.into(),
        tooltip: n.tooltip.clone().filter(|t| !t.is_empty()),
        target: n.link_target.clone().filter(|t| link.is_some() && !t.is_empty()),
        link,
    }
}

/// The nodes moved by hand, in pixels. A hint for a node that is gone is
/// reported.
fn nudges(model: &Graph, ctx: &Context<'_>) -> BTreeMap<String, crate::drawing::Pt> {
    let em = ctx.style.font.size;
    let mut out = BTreeMap::new();
    for (id, &(x, y)) in ctx.nudge {
        if model.node(id).is_none() {
            ctx.warn_once(Notice::named(Problem::StaleHint, id));
        } else if x.is_finite() && y.is_finite() && (x, y) != (0., 0.) {
            out.insert(id.clone(), pt(x * em, y * em));
        }
    }
    out
}

fn dashes(on: bool, width: f64) -> Option<Vec<f64>> {
    on.then(|| vec![(width * 4.).max(2.), (width * 3.).max(2.)])
}

fn draw_group(dr: &mut Drawing, g: &Group, t: &SetText, b: &Area, ctx: &Context<'_>, faces: &Faces) {
    let st = &ctx.style.group;
    let look = NodeLook::new(&st.paint, ctx.style.font.title_weight, &g.classes, g.style.as_ref(), ctx);
    let paint = &look.paint;
    let ink = Ink {
        fill: paint.fill.as_deref(),
        stroke: Some(&paint.stroke),
        width: Some(paint.stroke_width),
        dash: dashes(paint.dash || st.paint.dash, paint.stroke_width),
        ..Ink::default()
    };
    dr.path(rect(b.x, b.y, b.w, b.h, st.radius), ink);
    if !g.label.is_empty() {
        let (x, anchor) =
            if st.centered { (b.x + b.w / 2., Anchor::Middle) } else { (b.x + st.padding, Anchor::Start) };
        draw_lines(dr, t, x, b.y + st.padding * 0.55, anchor, &paint.text, &faces.group);
    }
}

fn draw_node(dr: &mut Drawing, n: &Node, s: &Sized, b: &Area, st: &Style, faces: &Faces) {
    let Area { x, y, w, h } = *b;
    let solid = Ink { fill: Some(&st.edge.color), ..Ink::default() };
    match n.shape {
        Shape::Start | Shape::Bar => return dr.path(outline(n.shape, x, y, w, h, 0.).path, solid),
        Shape::End => {
            let ring = Ink {
                fill: Some(st.edge.label_background.as_deref().unwrap_or("#ffffff")),
                stroke: Some(&st.edge.color),
                width: Some(st.edge.width * 1.2),
                ..Ink::default()
            };
            dr.path(outline(n.shape, x, y, w, h, 0.).path, ring);
            let r = w * 0.28;
            let dot = outline(n.shape, x + w / 2. - r, y + h / 2. - r, 2. * r, 2. * r, 0.);
            return dr.path(dot.path, solid);
        }
        _ => {}
    }
    let paint = &s.look.paint;
    let radius = st.node.radius;
    if st.node.shadow {
        let shadow = outline(n.shape, x + 2., y + 2., w, h, radius).path;
        dr.path(shadow, Ink { fill: Some("#000000"), opacity: Some(0.12), ..Ink::default() });
    }
    let shape = outline(n.shape, x, y, w, h, radius);
    let fill = Ink { fill: paint.fill.as_deref(), ..Ink::default() };
    let stroke = Ink { stroke: Some(&paint.stroke), width: Some(paint.stroke_width), ..Ink::default() };
    match shape.corners.filter(|_| st.sketch) {
        Some(corners) => {
            dr.path(shape.path, fill);
            let bowed = sketch(&corners, true, seed(&n.id), paint.stroke_width * 1.4 + 0.8);
            dr.path(bowed, Ink { cap: Some("round"), ..stroke.clone() });
        }
        None => {
            let dash = dashes(paint.dash, paint.stroke_width);
            dr.path(shape.path, Ink { fill: fill.fill, dash, join: Some("round"), ..stroke.clone() });
        }
    }
    if let Some(lines) = shape.lines {
        dr.path(lines, stroke);
    }
    if let Some(table) = &s.table {
        return table.draw(dr, (x, y, w), st, &s.look, faces);
    }
    let middle = match n.shape {
        Shape::Cylinder => y + h / 2. + shapes::rim(w, h) / 2.,
        Shape::Document => y + h / 2. - h * 0.05,
        _ => y + h / 2.,
    };
    let face = Face { weight: s.look.weight, ..faces.node.clone() };
    let top = middle - s.text.height / 2.;
    draw_lines(dr, &s.text, x + w / 2., top, Anchor::Middle, &paint.text, &face);
}

/// What the strokes of a node drawn by hand start from.
fn seed(id: &str) -> u32 {
    id.encode_utf16().fold(2_166_136_261, |h, u| (h ^ u32::from(u)).wrapping_mul(16_777_619))
}

/// The background and the grid behind a drawing.
pub(super) fn ground(dr: &mut Drawing, style: &Style, w: f64, h: f64) {
    if let Some(fill) = &style.background {
        dr.path(rect(0., 0., w, h, 0.), Ink { fill: Some(fill), ..Ink::default() });
    }
    if let Some((color, step)) = style.grid.as_ref().filter(|(_, step)| *step > 1.) {
        let mut d = String::new();
        let mut x = *step;
        while x < w {
            d += &format!("M{} 0V{}", fixed(x, 2), fixed(h, 2));
            x += step;
        }
        let mut y = *step;
        while y < h {
            d += &format!("M0 {}H{}", fixed(y, 2), fixed(w, 2));
            y += step;
        }
        dr.path(d, Ink { stroke: Some(color), width: Some((style.edge.width * 0.5).max(0.3)), ..Ink::default() });
    }
}

/// Lines of words from `top` down.
pub(super) fn draw_lines(dr: &mut Drawing, t: &SetText, x: f64, top: f64, anchor: Anchor, color: &str, face: &Face) {
    for (i, line) in t.lines.iter().enumerate() {
        let y = top + t.ascent + i as f64 * t.line_height;
        dr.text(
            x,
            y,
            line,
            Type {
                size: face.size,
                color,
                weight: Some(face.weight),
                italic: face.italic,
                anchor,
                family: Some(&face.family),
            },
        );
    }
}
