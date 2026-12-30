//! A `:::numbering` between two blocks changes the folio of the next page and
//! nothing in the text around it. It is taken out, so that both blocks go
//! through the paginator together.
use super::{Control, Item, Numbering, Pagination, spaces};
use crate::{BlockId, layout::Content};
use std::collections::BTreeMap;

/// The changes of the folios between two blocks of the text, by the second one.
pub(super) type Changes = BTreeMap<BlockId, Numbering>;

/// Take those changes out of the text. The space written before one goes to
/// the block after it. `leaves` tells the objects that go to a place of their
/// own.
pub(super) fn take(items: &mut Vec<Item>, leaves: impl Fn(&Item) -> bool) -> Changes {
    let mut changes = Changes::new();
    let change = |item: &Item| if let Content::Control(Control::Number(n)) = item.content { Some(n) } else { None };
    if !items.iter().any(|i| change(i).is_some()) {
        return changes;
    }
    let text = |item: &Item| !matches!(item.content, Content::Control(_)) && item.lines() > 0;
    let mut out: Vec<Item> = Vec::with_capacity(items.len());
    // Where the last block of the text stands, with nothing but spaces,
    // changes and objects after it.
    let mut last = None;
    for mut item in items.drain(..) {
        if text(&item) && !leaves(&item) {
            if let Some(from) = last.map(|at: usize| at + 1).filter(|&at| out[at..].iter().any(|i| change(i).is_some()))
            {
                let passed = out.split_off(from);
                let objects = passed.iter().any(&leaves);
                for between in passed {
                    match &between.content {
                        Content::Control(Control::Number(n)) => drop(changes.insert(item.id, *n)),
                        Content::Control(Control::Skip(amount)) if !objects => item.skip += amount,
                        _ => out.push(between),
                    }
                }
            }
            last = Some(out.len());
        } else if !leaves(&item) && !spaces(&item) && change(&item).is_none() {
            last = None;
        }
        out.push(item);
    }
    *items = out;
    changes
}

impl Pagination {
    /// The pages where these changes begin: the next one after the block
    /// before, which has been written on.
    pub(super) fn number(&mut self, items: &[Item], changes: &Changes) {
        for (id, change) in changes {
            let own = self.slices.iter().position(|s| !s.floating && items[s.item].id == *id);
            let before = own.and_then(|n| self.slices[..n].iter().rfind(|s| !s.floating));
            if let Some(page) = before.map(|s| s.page) {
                self.numbers.insert(page + 1, super::Numbering { after: Some(id.chapter), ..*change });
            }
        }
    }
}
