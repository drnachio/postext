//! The drawn parts of a printed exercise: dots to join, squares and rows to
//! write on. They are boxes without words of the manuscript.
use super::{Record, Sheet, ink, rect, slot};
use crate::{
    Shape, Winding,
    exercises::{Kind, Pen},
    paint::{self, Ink},
    vdt::{Fragment, LineRole, Object, Table},
};
use serde_json::{Value, json};

/// The sheet of an exercise that a fragment is.
pub(super) fn of(f: &Fragment) -> Option<&Table> {
    match f.object.as_deref()? {
        Object::Table(t) if t.answer.is_some() => Some(t),
        _ => None,
    }
}

pub(super) fn write(out: &mut Record, sheet: Sheet<'_>, f: &Fragment, t: &Table) {
    let Some(answer) = t.answer.as_deref() else { return };
    let axes = sheet.axes;
    let at = crate::Transform::translation(t.bounds.origin());
    let layer = |l: &crate::exercises::Layer| {
        let line = |width: f64, dash: &[f64]| paint::Pen {
            color: l.color,
            width,
            dash: dash.into(),
            cap: Default::default(),
            join: Default::default(),
        };
        let (fill, pen) = match l.pen {
            Pen::Fill => (Some(Ink::Solid(l.color)), None),
            Pen::Stroke(w) => (None, Some(line(w, &[]))),
            Pen::Dashed(w, dash) => (None, Some(line(w, &dash))),
        };
        let shape = Shape {
            path: l.path.clone(),
            fill,
            winding: Winding::NonZero,
            pen,
            opacity: 1.,
            blend: Default::default(),
        };
        let mut out = ink::path(&shape.transformed(at), axes);
        out.set("elementId", "area");
        Value::from(out)
    };
    let mut blocks: Vec<_> = answer.layers.iter().map(layer).collect();
    for (n, cell) in t.cells.iter().enumerate() {
        let lines = f.lines[cell.lines.clone()].iter().filter(|l| l.role == LineRole::Cell(cell.row, cell.column));
        let lines: Vec<_> = lines.collect();
        if lines.is_empty() {
            continue;
        }
        let mut out = Record::default();
        slot::text(&mut out, sheet, cell.bounds, &lines, false, axes);
        out.set("elementId", format!("cell-{n}"));
        blocks.push(out.into());
    }
    let around = f.parent.and_then(|i| sheet.page.fragments[i].callout.as_ref()).map_or("", |c| c.style.as_ref());
    let kind = match answer.kind {
        Kind::Match => "match",
        Kind::Open => "area",
        _ => "grid",
    };
    out.set("designOverlay", json!({"bbox":rect(axes.bounds(f.transform.bounds(f.bounds))),"blocks":blocks}));
    out.set("callout", json!({"styleId":format!("{around}-{kind}-{}", answer.id)}));
}
