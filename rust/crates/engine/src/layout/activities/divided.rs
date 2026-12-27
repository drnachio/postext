//! Words of a drawn part that have no room on one line.
use crate::{
    Composer, ParagraphStyle, Rect, Result,
    layout::{design::Label, objects::paragraph_lines},
    vdt::{LineRole, PlacedLine},
};
use std::sync::Arc;

/// Set `text` in `room`, and give its depth. Only a word wider than the room
/// is divided: at a syllable that leaves its hyphen inside, or between letters.
pub(super) fn set(
    worker: &mut Composer,
    text: &str,
    style: &ParagraphStyle,
    room: f64,
    (left, top, role): (f64, f64, LineRole),
    out: &mut Vec<PlacedLine>,
) -> Result<f64> {
    let p = worker.plain(text, style, room)?;
    let whole = p.lines.len() < 2 && p.lines.iter().all(|l| l.natural <= room);
    // Ideographs part anywhere.
    if whole || crate::paragraph::cjk::design_cells(text, style.writing.vertical()) {
        paragraph_lines(&p, left, top, role, out);
        return Ok(p.depth);
    }
    let mut label = Label::default();
    label.literal(text);
    let cutting = ParagraphStyle { hyphenate: true, ..style.clone() };
    let mut y = top;
    for (at, row, divided) in label.cut(worker, &cutting, text, 0, |_| room, false)? {
        let mut line = label.row(worker, style, row.trim_end(), at, room)?;
        let l = Arc::make_mut(&mut line);
        l.word_divided = divided;
        (l.alignment, l.measure) = (style.align.offset(l.rtl, (room - l.natural).max(0.)), room);
        let bounds = Rect::new(left, y, l.natural, style.text.leading);
        out.push(PlacedLine::new(bounds, line, role));
        y += style.text.leading;
    }
    Ok(y - top)
}
