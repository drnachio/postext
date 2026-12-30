//! Item indices exposed by the standalone measurement API.
//!
//! The plain exchange format places two adjacent boxes at an unbreakable
//! joint. The native solver keeps a forbidden penalty between them. The
//! chosen breaks and a replay supplied by a caller must use inverse maps.
use super::{ItemKind, ItemMeta, Items, KP_INFINITY, tokenize::Token};

#[derive(Default)]
pub(super) struct Exchange {
    pub plain: bool,
    pub small: u8,
    pub fixed: Vec<u32>,
    hidden: Vec<u32>,
}

impl Exchange {
    pub fn map(&mut self, items: &Items, meta: &[ItemMeta], tokens: &[Token], spaces: &[u32], keep: &mut Vec<u32>) {
        self.hidden.clear();
        if self.plain {
            self.hidden.extend(items.kind.iter().zip(&items.penalty).enumerate().filter_map(|(i, (kind, cost))| {
                (matches!(kind, ItemKind::Penalty) && *cost >= KP_INFINITY).then_some(i as u32)
            }));
        }
        // In the plain API a non-collapsing character space ends
        // the preceding box. The two advances share one item address.
        if self.plain && !spaces.is_empty() {
            for i in 1..items.kind.len() {
                if matches!(items.kind[i - 1], ItemKind::Box)
                    && matches!(items.kind[i], ItemKind::Box)
                    && spaces.binary_search(&tokens[meta[i].token_idx as usize].start).is_ok()
                {
                    self.hidden.push(i as u32);
                }
            }
            self.hidden.sort_unstable();
        }
        // Simulated small capitals split a word's original box into
        // differently sized runs. Those extra boxes are not part of the
        // public word-break address space.
        if self.small != 0 && !self.plain {
            for i in 1..items.kind.len() {
                if matches!(items.kind[i - 1], ItemKind::Box) && matches!(items.kind[i], ItemKind::Box) {
                    let a = &tokens[meta[i - 1].token_idx as usize];
                    let b = &tokens[meta[i].token_idx as usize];
                    if a.start + a.len == b.start && a.font_slot ^ b.font_slot == self.small {
                        self.hidden.push(i as u32);
                    }
                }
            }
        }
        let mut skip = 0;
        for &at in &self.fixed {
            while self.hidden.get(skip).is_some_and(|&index| index <= at.saturating_add(skip as u32)) {
                skip += 1;
            }
            keep.push(at.saturating_add(skip as u32));
        }
    }

    pub fn write(&self, breaks: &mut [u32]) {
        if self.hidden.is_empty() {
            return;
        }
        for at in breaks {
            *at -= self.hidden.partition_point(|index| *index < *at) as u32;
        }
    }
}
