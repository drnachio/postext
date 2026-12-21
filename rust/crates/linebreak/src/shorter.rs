//! Bound a negative-looseness search after the nonuniform prefix.
//! See ADR 174. Replaying a full search is always an option.
use crate::node::Node;
use crate::{ItemKind, Items, KP_INFINITY, LoosenessMode, Options};

// Keep this many different counts starting at the first one with
// a uniform suffix. This trades the cost per position against how
// often a paragraph needs a full search. It cannot change a choice.
const COUNTS: u32 = 4;

pub(super) struct Shorter {
    uniform: u32,
    discarded: bool,
}

impl Shorter {
    pub fn new(items: &Items, o: &Options, last_avoided: u32, ladder_run: u32) -> Option<Self> {
        let last = items.len() - 1;
        if o.looseness_mode != LoosenessMode::TwoPass
            || o.rules.stack_demerits.is_some()
            || ladder_run > 1
            || items.kind[last] != ItemKind::Penalty
            || items.is_flagged_penalty(last)
            || items.penalty[last] > -KP_INFINITY
            || !items.penalty[last].is_finite()
        {
            return None;
        }
        // Take the actual final width, even when uniform_from is
        // absent. A fixed or discouraged end may depend on line number.
        let width = *o.widths.last()?;
        let same = o.widths.iter().rposition(|&w| w != width).map_or(0, |i| i + 1);
        let uniform = u32::try_from(same.max(o.fixed_breaks.len())).ok()?.max(last_avoided);
        Some(Self { uniform, discarded: false })
    }

    /// Compact only after every offer at this position. A longer
    /// prefix and the shortest uniform one can reach the same next
    /// breaks. Their gap in line counts can never decrease relative
    /// to the next shortest uniform prefix, regardless of fitness.
    pub fn compact(&mut self, candidates: &mut Vec<Node>, last: bool) -> bool {
        if candidates.is_empty() || last && !self.discarded {
            return true;
        }
        let mut min = u32::MAX;
        for node in candidates.iter() {
            if !node.total_demerits.is_finite() {
                return false;
            }
            if node.line >= self.uniform {
                min = min.min(node.line);
            }
        }
        let limit = min.saturating_add(COUNTS);
        if last {
            // If a longer count can win or tie, repeat without the
            // shortcut. Otherwise even the natural winner is in the
            // exact range, hence so is every shorter target. This
            // preserves the original first-offer order on a tie.
            let (mut exact, mut longer) = (f64::INFINITY, f64::INFINITY);
            for n in candidates.iter() {
                if n.line < limit {
                    exact = exact.min(n.total_demerits);
                } else {
                    longer = longer.min(n.total_demerits);
                }
            }
            return exact < longer;
        }
        // The break fixes the hyphen flag. Given fitness, the cost
        // of any suffix is identical here. Longer ladders and stack
        // history were excluded above.
        let mut best = [usize::MAX; 4];
        let mut drop = false;
        for (i, n) in candidates.iter().enumerate() {
            if n.line < limit {
                continue;
            }
            let key = &mut best[usize::from(n.fitness)];
            if *key == usize::MAX {
                *key = i;
            } else {
                drop = true;
                if n.total_demerits < candidates[*key].total_demerits {
                    *key = i;
                }
            }
        }
        if drop {
            self.discarded = true;
            let mut index = 0;
            candidates.retain(|n| {
                let keep = n.line < limit || best[usize::from(n.fitness)] == index;
                index += 1;
                keep
            });
        }
        true
    }
}
