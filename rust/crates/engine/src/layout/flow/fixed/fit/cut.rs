//! Apply frame cuts after reserving the continuation furniture. Look
//! only as far as the minimum on each side, even for book-length stories.
use super::{Content, Contents, Cursor, Item, count};
use crate::vdt::Role;
use serde_json::Value;

fn holds(mut pieces: impl Iterator<Item = (bool, usize)>, min: usize, between: bool) -> bool {
    let mut total = 0;
    pieces.any(|(object, lines)| {
        total += if object { 1 } else { lines };
        (between && object) || total >= min
    })
}
fn object(item: &Item) -> bool {
    matches!(item.content, Content::Inset(_) | Content::Display(_))
}
fn allowed(story: &[Item], start: usize, last: usize, settings: &Value) -> bool {
    if matches!(story[last].role, Role::Heading(_)) && settings["headings"]["keepWithNext"] != false {
        return false;
    }
    let list = |it: &Item| matches!(it.role, Role::ListItem(_));
    if !list(&story[last]) || !story.get(last + 1).is_some_and(list) {
        return true;
    }
    let body = &settings["bodyText"];
    let left = if body["avoidOrphansInLists"] == false { 1 } else { 2 };
    let right = if body["avoidWidowsInLists"] == false { 1 } else { 2 };
    let whole = if body["shortListSplit"] == "avoid" {
        body["shortListMaxItems"].as_u64().unwrap_or(3).min(1_000_000) as usize
    } else {
        0
    };
    let before = story[start..=last].iter().rev().take(whole.max(left) + 1).take_while(|it| list(it)).count();
    let after = story[last + 1..].iter().take(whole.max(right) + 1).take_while(|it| list(it)).count();
    before >= left && after >= right && before + after > whole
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
        if at.item >= story.len() {
            return;
        }
        while let Some(last) = self.pieces.last() {
            let between = at.line == 0;
            let left = self.pieces.iter().rev().map(|p| (object(&story[p.item]), p.lines.len()));
            let right = story[at.item..].iter().enumerate().map(|(i, it)| {
                let skip = if i == 0 { at.line } else { 0 };
                (object(it), count(it).saturating_sub(skip))
            });
            if (!between || allowed(story, start.item, last.item, settings))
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
                    .map(|it| if object(it) { 1 } else { count(it) })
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
