//! Rows of a contents or of an index that keep together, as the kernel
//! takes them.
use super::{FlowGroup, FlowGroupRule, Item};
use crate::style::{ContentsRow, Rows};

/// Whether two items are rows of one group.
pub(super) fn same(a: &Item, b: &Item) -> bool {
    a.style.rows.is_some_and(|r| r != Rows::Free)
        && a.id == b.id
        && a.style.rows.map(|r| r.group()) == b.style.rows.map(|r| r.group())
}

/// The group a run reaches at block `at`, if the group begins there or
/// the run does. `column` is the depth of a full column.
pub(super) fn starting(items: &[Item], at: usize, column: f64) -> Option<FlowGroup> {
    let item = &items[at];
    let rows = item.style.rows.filter(|r| *r != Rows::Free)?;
    if at > 0 && same(&items[at - 1], item) {
        return None;
    }
    let end = at + items[at..].iter().take_while(|next| same(item, next)).count();
    let rule = match rows {
        Rows::Index { least, .. } => FlowGroupRule::Edges(least),
        // The rest of a block cut before this run has begun already.
        Rows::Free | Rows::Contents { part: ContentsRow::Entry | ContentsRow::Division | ContentsRow::Repeat, .. } => {
            return None;
        }
        Rows::Contents { least, .. } => FlowGroupRule::Room(room(&items[at..end], least, column)),
    };
    Some(FlowGroup { first: at, end, rule })
}

/// The whole block, or its head with so many entries where not even a
/// full column holds it.
fn room(items: &[Item], least: u32, column: f64) -> f64 {
    let mut whole = 0.;
    let mut opening = 0.;
    let mut after: Option<f64> = None;
    let mut entries = None;
    for item in items {
        let Some(Rows::Contents { part, .. }) = item.style.rows else { continue };
        if part == ContentsRow::Repeat {
            continue;
        }
        whole += after.map_or(0., |v| v.max(item.style.before)) + item.lines() as f64 * item.height();
        after = Some(item.style.after);
        match part {
            ContentsRow::Head => entries = Some(0),
            ContentsRow::Entry => entries = entries.map(|n| n + 1),
            _ => (),
        }
        if entries.is_some_and(|n| n <= least) {
            opening = whole;
        }
    }
    if whole <= column + super::FIT_EPS { whole } else { opening }
}
