//! Apply frame cuts after reserving the continuation furniture. Look
//! only as far as the minimum on each side, even for book-length stories.
use super::{Content, Contents, Cursor, Item, count};
use crate::layout::{Control, cuts::Rules};
use crate::{style::PageBreak, vdt::Role};
use serde_json::Value;

fn holds(mut pieces: impl Iterator<Item = (bool, usize)>, min: usize, between: bool) -> bool {
    let mut total = 0;
    pieces.any(|(object, lines)| {
        total += if object { 1 } else { lines };
        (between && object) || total >= min
    })
}
fn object(item: &Item) -> bool {
    matches!(item.content, Content::Inset(_) | Content::Display(_)) || matches!(item.role, Role::Formula)
}
/// The lines that a cut counts from one on. A title with a design moves
/// whole, and counts with the lines of its text.
fn lines(item: &Item, from: usize) -> usize {
    match &item.content {
        Content::Designed(title) => title.paragraph.lines.len().max(1),
        _ => count(item).saturating_sub(from),
    }
}
impl Contents {
    pub(super) fn guard(
        &mut self,
        story: &[Item],
        start: Cursor,
        at: &mut Cursor,
        format: &super::super::Format,
        settings: &Value,
    ) {
        let min = format.min_lines;
        let rules = Rules::read(settings);
        // The author ends the frame here, however little stands in it.
        let ends = |item: &Item| {
            matches!(item.content, Content::Control(Control::Break { target: PageBreak::Column, manual: true, .. }))
        };
        let broken = at.line == 0 && at.item > start.item && ends(&story[at.item - 1]);
        if at.item >= story.len() || broken {
            return;
        }
        while let Some(last) = self.pieces.last() {
            let between = at.line == 0;
            // A group of columns offers only the cuts that its lines allow.
            if !between && object(&story[at.item]) {
                return;
            }
            let left = self.pieces.iter().rev().map(|p| {
                let item = &story[p.item];
                let n = if matches!(item.content, Content::Designed(_)) { lines(item, 0) } else { p.lines.len() };
                (object(item), n)
            });
            let right = story[at.item..].iter().enumerate().map(|(i, it)| {
                let skip = if i == 0 { at.line } else { 0 };
                (object(it), lines(it, skip))
            });
            if (!between || rules.allow(story[start.item..=last.item].iter(), story[last.item + 1..].iter()))
                && holds(left, min, between)
                && holds(right, min, between)
            {
                return;
            }
            // A legal cut can fall inside the last complete child even
            // when the boundary immediately after it would orphan an item.
            // Re-test the two whole-frame minima with that shorter piece.
            if between && story[last.item].splittable() {
                let later = story[last.item + 1..]
                    .iter()
                    .take(min)
                    .map(|it| if object(it) { 1 } else { lines(it, 0) })
                    .fold(0usize, usize::saturating_add);
                let leave = format.child_min.max(min.saturating_sub(later));
                if last.lines.len() >= leave + format.child_min {
                    let piece = self.pieces.last_mut().unwrap();
                    piece.lines.end -= leave;
                    piece.height = super::depth(&story[piece.item], piece.lines.clone());
                    self.used = piece.y + piece.height;
                    *at = Cursor { item: piece.item, line: piece.lines.end };
                    continue;
                }
            }
            // A box offers the cuts inside it before the one above it.
            if between
                && let Content::Inset(frame) = &story[last.item].content
                && (format.even || format.onward && !frame.grouped())
                && let Some(row) = frame.divide(last.lines.start, last.height - 0.5, format.full)
                && row > last.lines.start
                && row < last.lines.end
                && (self.pieces.len() == 1 || !frame.poor(row))
            {
                let piece = self.pieces.last_mut().unwrap();
                piece.lines.end = row;
                piece.height = super::depth(&story[piece.item], piece.lines.clone());
                self.used = piece.y + piece.height;
                *at = Cursor { item: piece.item, line: row };
                return;
            }
            *at = Cursor { item: last.item, line: last.lines.start };
            self.pieces.pop();
            self.used = self.pieces.last().map_or(0., |p| p.y + p.height);
        }
        // A forced break is itself progress. Keep it when it is the
        // only thing consumed, even if no text belongs in this box.
        if at.item == start.item {
            *at = start;
        }
    }
}
