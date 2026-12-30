//! Rows of a list, contents or index that keep together, as the kernel
//! takes them.
use super::{FlowGroup, FlowGroupRule, FlowLead, Geometry, Item};
use crate::style::{ContentsRow, Rows};
use crate::{BlockKind, vdt::Role};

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

/// Reserve a short list once, at its first item. The measured items
/// already carry the gap for a change of list depth. Leave the first
/// gap to the kernel, which also charges the notes the group cites.
pub(super) fn short_list(
    plan: &Geometry<'_>,
    items: &[Item],
    at: usize,
    limit: usize,
    column: f64,
    lead: Option<&mut FlowLead>,
) -> Option<FlowGroup> {
    let list = |item: &Item| matches!(item.role, Role::ListItem(_));
    let first = &items[at];
    if !list(first) || first.style.rows.is_some() {
        return None;
    }
    let chapter = plan.chapters.get(first.id.chapter)?;
    let edge = |i| chapter.block(i).map(|b| &b.kind);
    let marker = |b: &&BlockKind| !matches!(b, BlockKind::Begin(_) | BlockKind::End(_));
    if (0..first.id.index).rev().filter_map(edge).find(marker).is_some_and(|b| matches!(b, BlockKind::ListItem(..))) {
        return None;
    }
    let mut room = 0.;
    let mut end = at;
    for item in &items[at..] {
        if !list(item) || item.id.chapter != first.id.chapter {
            break;
        }
        if end - at == limit || item.skip > 0. {
            return None;
        }
        if end > at {
            room += item.style.before.max(items[end - 1].style.after);
        }
        room += item.height() * item.lines() as f64;
        if room > column + super::FIT_EPS {
            return None;
        }
        end += 1;
    }
    // A run ending in the middle of a list cannot promise room for it.
    if (items[end - 1].id.index + 1..)
        .map_while(edge)
        .find(marker)
        .is_some_and(|b| matches!(b, BlockKind::ListItem(..)))
    {
        return None;
    }
    if let Some(lead) = lead.filter(|l| l.whole && l.block + 1 == at) {
        if items[lead.block].height() + lead.gap + room <= column + super::FIT_EPS {
            lead.need = lead.need.max(room);
        }
        return None;
    }
    Some(FlowGroup { first: at, end, rule: FlowGroupRule::Room(room) })
}
