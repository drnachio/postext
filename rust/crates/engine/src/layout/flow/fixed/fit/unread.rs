//! A remaining extent for stacks that can be debited without rounding.
//! Every participating distance has a binary fraction with at most
//! sixteen bits. Limit the sum to an exactly representable significand.
//! This is an eligibility test. It never rounds an authored dimension.
use super::{BoxContent, Content, Item, count, spacing};

const UNITS: f64 = 65536.;
const MAX: u64 = 1 << 53;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Unread {
    pub depth: f64,
    pub floor: f64,
}
impl Unread {
    pub fn measure(items: &[Item]) -> Option<Self> {
        let mut total = 0u64;
        let mut floor = f64::INFINITY;
        let mut after = 0.;
        let mut add = |value: f64| {
            let units = value * UNITS;
            if units.fract() != 0. || !(0. ..=MAX as f64).contains(&units) {
                return None;
            }
            total += units as u64;
            (total <= MAX).then_some(())
        };
        for (i, item) in items.iter().enumerate() {
            let Content::Text { paragraph, .. } = &item.content else { return None };
            if item.style.before < 0. || item.style.after < 0. || paragraph.lines.is_empty() {
                return None;
            }
            if i > 0 {
                add(spacing(after, item.style.before))?;
            }
            for line in paragraph.lines.iter() {
                if line.height <= 0. {
                    return None;
                }
                add(line.height)?;
                floor = floor.min(line.height);
            }
            after = item.style.after;
        }
        floor.is_finite().then_some(Self { depth: total as f64 / UNITS, floor })
    }
    pub fn advance(mut self, items: &[Item], occupied: &BoxContent) -> Self {
        // Each piece records the unscaled depth of its own lines.
        // Debit a collapsed gap with its left neighbour even at a cut.
        // Marks, padding and page-local shifts never enter this sum.
        for piece in occupied.columns.iter().flat_map(|c| &c.pieces) {
            self.depth -= piece.height;
            let block = &items[piece.item];
            if piece.lines.end == count(block)
                && let Some(next) = items.get(piece.item + 1)
            {
                self.depth -= spacing(block.style.after, next.style.before);
            }
        }
        self
    }
}
