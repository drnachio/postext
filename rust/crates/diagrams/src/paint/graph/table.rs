//! Boxes of classes and entities: a title over compartments of rows.
use super::{Faces, look::NodeLook};
use crate::{
    Context, Face,
    drawing::{Anchor, Drawing, Ink, Type},
    model::{Node, Row},
    paint::{graph::draw_lines, shapes::raw},
    style::Style,
    text::{SetText, set},
};

/// The words of a box, broken into lines.
pub(super) struct Table {
    title: SetText,
    /// The stereotype above the title.
    annotation: Option<SetText>,
    compartments: Vec<Vec<SetRow>>,
    /// Widths of the columns that the rows of entities share.
    columns: Vec<f64>,
}

struct SetRow {
    text: SetText,
    italic: bool,
    cells: Option<Vec<String>>,
}

/// Room round the rows: at the sides, and over and under each compartment.
fn padding(st: &Style) -> (f64, f64) {
    (st.node.pad_x * 0.8, st.node.pad_y * 0.6)
}

fn gap(faces: &Faces) -> f64 {
    faces.label.size * 1.1
}

fn slanted(face: &Face, italic: bool) -> Face {
    Face { italic, ..face.clone() }
}

impl Table {
    /// The words of a node and the size of its box.
    pub fn new(n: &Node, ctx: &Context<'_>, faces: &Faces) -> (Self, f64, f64) {
        let st = &ctx.style;
        let (pad_x, pad_y) = padding(st);
        let widest = st.node.max_width;
        let title = set(&n.label, &faces.title, widest * 1.5, ctx.measure);
        let annotation = n.annotation.as_ref().filter(|a| !a.is_empty());
        let annotation =
            annotation.map(|a| set(&format!("«{a}»"), &slanted(&faces.label, true), widest * 1.5, ctx.measure));
        let mut columns: Vec<f64> = vec![];
        let mut set_row = |row: &Row| {
            let face = slanted(&faces.label, row.italic);
            for (i, cell) in row.cells.iter().flatten().enumerate() {
                let w = if cell.is_empty() { 0. } else { (ctx.measure)(cell, &face) };
                if i == columns.len() {
                    columns.push(0.);
                }
                columns[i] = columns[i].max(w);
            }
            let widest = if row.cells.is_some() { 1e6 } else { widest * 2. };
            let text = set(&row.text, &face, widest, ctx.measure);
            SetRow { text, italic: row.italic, cells: row.cells.clone() }
        };
        let rows = n.compartments.iter().flatten();
        let compartments: Vec<Vec<SetRow>> = rows.map(|all| all.iter().map(&mut set_row).collect()).collect();

        let used = columns.iter().filter(|w| **w > 0.).count();
        let table = columns.iter().fold(0., |sum, w| sum + w) + gap(faces) * used.saturating_sub(1) as f64;
        let mut w = title.width.max(annotation.as_ref().map_or(0., |a| a.width)).max(table);
        let mut h = title.height + annotation.as_ref().map_or(0., |a| a.height) + 2. * pad_y;
        for rows in &compartments {
            if rows.is_empty() && compartments.len() > 1 {
                h += pad_y;
                continue;
            }
            h += pad_y * 2.;
            for row in rows {
                w = w.max(if row.cells.is_some() { table } else { row.text.width });
                h += row.text.height;
            }
        }
        w += 2. * pad_x;
        (Self { title, annotation, compartments, columns }, w.max(st.font.size * 5.), h)
    }

    /// Draw the words and the rules in a box `w` wide.
    pub fn draw(&self, dr: &mut Drawing, (x, y, w): (f64, f64, f64), st: &Style, look: &NodeLook, faces: &Faces) {
        let (pad_x, pad_y) = padding(st);
        let paint = &look.paint;
        let mut y = y + pad_y;
        if let Some(a) = &self.annotation {
            let face = slanted(&faces.label, true);
            draw_lines(dr, a, x + w / 2., y, Anchor::Middle, &paint.text, &face);
            y += a.height;
        }
        draw_lines(dr, &self.title, x + w / 2., y, Anchor::Middle, &paint.text, &faces.title);
        y += self.title.height + pad_y;
        for rows in &self.compartments {
            let rule = Ink { stroke: Some(&paint.stroke), width: Some(paint.stroke_width), ..Ink::default() };
            dr.path(raw!("M{} {}H{}", x, y, x + w), rule);
            y += pad_y;
            if rows.is_empty() && self.compartments.len() > 1 {
                continue;
            }
            for row in rows {
                match &row.cells {
                    Some(cells) => self.draw_cells(dr, cells, x + pad_x, y + row.text.ascent, &paint.text, faces),
                    None => {
                        let face = slanted(&faces.label, row.italic);
                        draw_lines(dr, &row.text, x + pad_x, y, Anchor::Start, &paint.text, &face);
                    }
                }
                y += row.text.height;
            }
            y += pad_y;
        }
    }

    /// Type, name, keys and comment of an attribute in their columns.
    fn draw_cells(&self, dr: &mut Drawing, cells: &[String], mut x: f64, y: f64, color: &str, faces: &Faces) {
        let face = &faces.label;
        for (i, (cell, w)) in cells.iter().zip(&self.columns).enumerate() {
            let words = Type {
                size: face.size,
                color,
                weight: Some(if i == 2 { 600 } else { face.weight }),
                italic: i == 3,
                anchor: Anchor::Start,
                family: Some(&face.family),
            };
            dr.text(x, y, cell, words);
            if *w > 0. {
                x += w + gap(faces);
            }
        }
    }
}
