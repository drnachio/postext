//! A linked story has a single text scale. Retry its own slots only
//! after the final receiver overflows. As in the ordinary fit ladder,
//! try the smallest scale first and bisect toward the largest fit.
use super::{super::Format, Content, Cursor, EPS, Item, columns};
use crate::Result;
use serde_json::Value;

#[derive(Default)]
pub(super) struct Search {
    steps: Vec<f64>,
    current: usize,
    lo: usize,
    hi: usize,
}
impl Search {
    pub fn scale(&self) -> Option<f64> {
        self.steps.get(self.current).copied()
    }
    pub fn retry(&mut self, story: &[Item], fit: &Value, overflow: f64) -> bool {
        let short = overflow > 0.5;
        if self.steps.is_empty() {
            if !short
                || fit["shrinkText"] == false
                || !story.iter().all(|i| matches!(i.content, Content::Text { .. } | Content::Control(_)))
            {
                return false;
            }
            self.steps = super::super::trials::scales(fit["minScale"].as_f64().unwrap_or(0.9).clamp(0.1, 1.));
            if self.steps.is_empty() {
                return false;
            }
            self.current = self.steps.len() - 1;
            self.hi = self.current;
            return true;
        }
        if self.lo == self.hi || (short && self.current == self.hi) {
            return false;
        }
        if short {
            self.lo = self.current + 1;
        } else {
            self.hi = self.current;
        }
        let next = (self.lo + self.hi) / 2;
        if next == self.current {
            return false;
        }
        self.current = next;
        true
    }
}

// A cursor can be well inside a story with thousands of future turns.
// The issued prefix is immutable. Between the cursor and `ready`, all
// paragraphs use `width`. Nothing beyond that point may be placed until
// ensure() extends the window or changes the measure again.
pub(super) struct Window {
    width: f64,
    ready: usize,
    floor: Option<f64>,
    multi: bool,
}

impl Window {
    pub fn new(story: &[Item], width: f64, multi: bool, bounded: bool) -> Self {
        Self { width, ready: story.len(), floor: columns::Story::new(story, multi || bounded).floor, multi }
    }
    pub fn rewind(&mut self) {
        self.width = 0.;
    }
    pub fn story<'a>(&self, story: &'a [Item]) -> columns::Story<'a> {
        columns::Story::with_floor(story, if self.multi { self.floor } else { None })
    }

    pub fn ensure(
        &mut self,
        story: &mut [Item],
        at: Cursor,
        width: f64,
        slot: Option<(&Format, f64)>,
        mut shape: impl FnMut(&mut [Item], Cursor) -> Result<()>,
    ) -> Result<()> {
        if (width - self.width).abs() > 1e-8 {
            self.ready = at.item;
            self.width = width;
        }
        if self.ready >= story.len() {
            return Ok(());
        }
        debug_assert!(at.item <= self.ready);
        let cursor = |i| if i == at.item { at } else { Cursor { item: i, line: 0 } };
        if let Some((format, room)) = slot
            && let Some(mut floor) = self.floor
        {
            // The old number of lines can be wrong in either direction.
            // Count only results of the new measurement. Ignore gaps and
            // use the entire depth before reserving any notices.
            let mut rows = 0usize;
            for i in at.item..story.len() {
                let from = cursor(i);
                if i == self.ready {
                    shape(&mut story[..=i], from)?;
                    self.ready += 1;
                    if story[i].lines() != 0 {
                        let Some(least) = columns::Story::minimum(&story[i..=i]) else {
                            self.floor = None;
                            break;
                        };
                        floor = floor.min(least);
                        self.floor = Some(floor);
                    }
                }
                rows = rows.saturating_add(story[i].lines().saturating_sub(from.line));
                let needed = if format.count > 1 {
                    columns::Story::row_limit(format, room, floor)
                } else {
                    // Both fit and the orphan guard can read beyond the
                    // last placed row, including inside the next child.
                    let fit = ((room.max(0.) + EPS) / floor).ceil() as usize;
                    fit.saturating_add(format.min_lines)
                };
                if rows >= needed {
                    return Ok(());
                }
            }
        }
        if self.ready < story.len() {
            shape(story, cursor(self.ready))?;
            self.ready = story.len();
            self.floor = columns::Story::new(story, self.multi).floor;
        }
        Ok(())
    }
}
