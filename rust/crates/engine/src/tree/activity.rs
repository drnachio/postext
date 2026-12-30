//! The drawn parts of a printed exercise: dots to join, squares and rows to
//! write on. They are boxes without words of the manuscript.
use super::{Record, Sheet, ink, rect, slot};
use crate::tree::value::{Value, json};
use crate::{
    BlockId, BlockKind, Shape, Snapshot, SourceRange, Winding,
    exercises::{AnswerPolicy, Exercise, Kind, Pen, pair, print::Sheet as Printed, visible_text},
    paint::{self, Ink},
    vdt::{Fragment, LineRole, Object, Table},
};

/// The sheet of an exercise that a fragment is.
pub(super) fn of(f: &Fragment) -> Option<&Table> {
    match f.object.as_deref()? {
        Object::Table(t) if t.answer.is_some() => Some(t),
        _ => None,
    }
}

/// Where the text has the words of a cell: one side of a pair, or the item
/// that holds them. `second` is whether the cell is in the right column.
fn item(book: &Snapshot, block: BlockId, words: &str, second: bool) -> Option<SourceRange> {
    let e = book.exercises().at(block)?;
    let chapter = book.chapter(e.start.chapter)?;
    if e.kind == Kind::Match {
        let side = (e.start.index..e.end).find_map(|index| {
            let block = chapter.block(index)?;
            let text = &block.text;
            // The words of a chip are not in the text itself.
            let read = visible_text(block);
            let (left, right) = pair(&read)?;
            let side = Printed::sides(text)?.into_iter().nth(usize::from(second));
            let side = side.filter(|_| words == if second { right } else { left })?;
            book.source_units(BlockId { index, ..e.start }, text.original_range(side)?)
        });
        if side.is_some() {
            return side;
        }
    }
    let index = (e.start.index..e.end).find(|&i| chapter.block(i).is_some_and(|b| b.text.value.contains(words)))?;
    chapter.range(index)
}

/// The start of the exercise that makes a box of its own: the words to
/// choose from, the room for an answer, a solution. No fence of the text
/// opens such a box.
pub(super) fn made_at(book: &Snapshot, block: BlockId) -> Option<usize> {
    if book.block(block).is_some_and(|b| matches!(&b.kind, BlockKind::Directive(n) if n.as_ref() == "solutions")) {
        return book.source(block).map(|s| s.start.utf16);
    }
    let e = book.exercises().at(block).filter(|e| e.start != block)?;
    let written = |b: &crate::markup::Block| match &b.kind {
        BlockKind::Begin(name) => !matches!(name.as_ref(), "solution" | "hint"),
        _ => false,
    };
    (!book.block(block).is_some_and(written)).then(|| book.source(e.start).map(|s| s.start.utf16)).flatten()
}

/// Where the numbers of the boxes of a chapter start.
pub(super) fn first(block: BlockId) -> u64 {
    (block.chapter as u64) << 24
}

/// The exercises of the book with their answers. Each one names its box and
/// those drawn in it by their numbers in the tree.
pub(super) fn records(book: &Snapshot) -> Vec<Value> {
    let dpi = book.styles().page.dpi;
    let record = |e: &Exercise, over: Option<&crate::quality::PlacedOverlay<'_>>| {
        let mut record = book.exercise_record(e, AnswerPolicy::Include, book.source(e.start).map(|s| s.start.utf16));
        if let Some(over) = over {
            crate::exercises::wire::located(&mut record, over, dpi);
        }
        let mut out = Value::from(record);
        let own = |v: &mut Value| {
            if let Some(n) = v.as_u64() {
                *v = (first(e.start) + n).into();
            }
        };
        own(&mut out["id"]);
        for key in ["slots", "grids"] {
            for item in out.get_mut(key).and_then(Value::as_array_mut).into_iter().flatten() {
                if let Some(n) = item.get_mut("box") {
                    own(n);
                }
            }
        }
        out
    };
    let printed = book.exercises().all().iter().filter(|e| e.overlay.is_none());
    // One laid over no composed page is nowhere.
    let over = book.exercises().all().iter().any(|e| e.overlay.is_some()).then(|| book.overlays().0);
    let mut out: Vec<_> = printed.map(|e| record(e, None)).collect();
    out.extend(over.iter().flatten().map(|o| record(o.exercise, Some(o))));
    out
}

// A cell is drawn in a separate frame, but edited on the original
// manuscript axes, including a space typed at the end of the answer.
fn pair_source(out: &mut Record, book: &Snapshot, id: BlockId, column: usize) -> Option<()> {
    let text = &book.block(id)?.text;
    let side = Printed::sides(text)?.into_iter().nth(column)?;
    let base = book.source(id)?.start.utf16;
    let range = book.source_units(id, text.original_range(side.clone())?)?;
    let map = side.clone().map(|n| Some(base + text.original(n)?)).collect::<Option<_>>()?;
    out.set("sourceStart", range.start.utf16)
        .set("sourceEnd", range.end.utf16)
        .set("sourceText", text.part(side).value.as_ref())
        .set("sourceMap", Value::places(map));
    Some(())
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
    // Operations side by side are read one after the other.
    let exercise = sheet.book.exercises().at(answer.exercise);
    let cells = exercise.map(|e| e.read(answer.id, &t.cells).into_iter().map(|c| c.1).collect());
    let cells: Vec<_> = cells.unwrap_or_else(|| t.cells.iter().collect());
    let last = cells.iter().map(|c| c.column).max().unwrap_or(0);
    let pairs =
        exercise.filter(|_| sheet.book.document().editing()).and_then(|e| e.grids.iter().find(|g| g.area == answer.id));
    for (n, cell) in cells.into_iter().enumerate() {
        let lines = f.lines[cell.lines.clone()].iter().filter(|l| l.role == LineRole::Cell(cell.row, cell.column));
        let lines: Vec<_> = lines.collect();
        if lines.is_empty() {
            continue;
        }
        let mut out = Record::default();
        slot::text(&mut out, sheet, cell.bounds, &lines, false, axes);
        out.set("elementId", format!("cell-{n}"));
        // Where the author finds a word that did not fit.
        let edited = pairs
            .and_then(|grid| grid.pairs.get(cell.row)?.get(cell.column).copied().flatten())
            .and_then(|id| pair_source(&mut out, sheet.book, id, cell.column));
        if edited.is_none()
            && lines.iter().any(|l| l.line.word_divided.is_some())
            && let Some(source) = item(sheet.book, f.block, cell.content.trim(), cell.column * 2 > last)
        {
            out.set("sourceStart", source.start.utf16).set("sourceEnd", source.end.utf16);
        }
        blocks.push(out.into());
    }
    let around = f.parent.and_then(|i| sheet.page.fragments[i].callout.as_ref()).map_or("", |c| c.style.as_ref());
    // The part has the name of its exercise, also in a box of the book.
    let own = sheet.book.exercises().at(f.block).filter(|_| !around.starts_with("__postext-ex"));
    let own = own.map(|e| format!("__postext-ex-{}-frame", if e.style.is_empty() { "exercise" } else { &e.style }));
    let around = own.as_deref().unwrap_or(around);
    let kind = match answer.kind {
        Kind::Match => "match",
        Kind::Open | Kind::Sort | Kind::Scramble => "area",
        _ => "grid",
    };
    out.set("designOverlay", json!({"bbox":rect(axes.bounds(f.transform.bounds(f.bounds))),"blocks":blocks}));
    // The number of the exercise, and the answer that an area takes.
    let mut id = format!("{around}-{kind}");
    if let Some(e) = exercise {
        id += &format!("-{}", e.ordinal);
        let slot = e.slots.iter().find(|s| kind == "area" && s.area == Some(answer.id));
        id.extend(slot.map(|s| format!("-{}", s.key)));
    }
    out.set("callout", json!({"styleId":id}));
}
