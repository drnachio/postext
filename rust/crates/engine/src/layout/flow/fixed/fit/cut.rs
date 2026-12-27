//! Apply frame cuts after reserving the continuation furniture. Look
//! only as far as the minimum on each side, even for book-length stories.
use super::{Content, Contents, Cursor, Item, Piece, count};
use crate::layout::{Control, cuts::Rules};
use crate::{style::PageBreak, vdt::Role};
use serde_json::Value;
use std::ops::Range;

/// What a block counts on one side of a cut: the blocks in it that are never
/// divided, and its lines of text.
#[derive(Clone, Copy, Default)]
struct Weight {
    objects: usize,
    lines: usize,
}

fn holds(mut pieces: impl Iterator<Item = Weight>, min: usize, between: bool) -> bool {
    let mut total = 0;
    pieces.any(|w| {
        total += w.objects + w.lines;
        (between && w.objects > 0) || total >= min
    })
}
fn object(item: &Item) -> bool {
    matches!(item.content, Content::Inset(_) | Content::Display(_)) || matches!(item.role, Role::Formula)
}
/// The weight of some rows of a block. A title with a design moves whole, and
/// counts with the lines of its text. A group of columns has no weight of its
/// own, and counts with what it holds.
fn weight(item: &Item, rows: Range<usize>) -> Weight {
    match &item.content {
        Content::Designed(title) => Weight { objects: 0, lines: title.paragraph.lines.len().max(1) },
        Content::Inset(frame) if frame.is_group() => {
            frame.pieces(super::rows(frame, rows).into()).fold(Weight::default(), |sum, piece| {
                let part = weight(piece.item, piece.rows.lines());
                Weight { objects: sum.objects + part.objects, lines: sum.lines + part.lines }
            })
        }
        _ if object(item) => Weight { objects: 1, lines: 0 },
        _ => Weight { objects: 0, lines: rows.len() },
    }
}
fn rest(item: &Item, from: usize) -> Weight {
    weight(item, from.min(count(item))..count(item))
}
impl Contents {
    /// Room asked for at the end of a story is not lost text. When only that
    /// room passes the foot, the last lines go on with it, as in 1.x. Without
    /// a cut that allows it the text stays, and the room ends with the frame.
    pub(super) fn blank(
        &mut self,
        story: &[Item],
        start: Cursor,
        at: &mut Cursor,
        room: f64,
        format: &super::super::Format,
        settings: &Value,
    ) {
        if self.idle <= 0. || at.item < story.len() || self.used <= room + super::EPS {
            return;
        }
        let Some(last) = self.pieces.last() else { return };
        let (text, end) = (self.used - self.idle, last.item + 1);
        if story[end..].iter().any(|item| !matches!(item.content, Content::Control(Control::Skip(_)))) {
            return;
        }
        let whole = std::mem::take(&mut self.pieces);
        let mut shorter = Self { pieces: whole.iter().map(Piece::copy).collect(), used: text, ..Self::default() };
        let mut cut = Cursor { item: end, line: 0 };
        shorter.guard(story, start, &mut cut, format, settings);
        if shorter.pieces.is_empty() {
            (self.pieces, self.used) = (whole, text);
        } else {
            *self = shorter;
            *at = cut;
        }
        self.idle = 0.;
    }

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
            let left = self.pieces.iter().rev().map(|p| weight(&story[p.item], p.lines.clone()));
            let right = story[at.item..].iter().enumerate().map(|(i, it)| rest(it, if i == 0 { at.line } else { 0 }));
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
                    .map(|it| rest(it, 0))
                    .map(|w| w.objects + w.lines)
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
                && (format.even || format.onward)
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
