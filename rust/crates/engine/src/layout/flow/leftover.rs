//! The objects that a section still holds where another one takes other
//! sheets. A title or a part gives them pages with the sheets of the new
//! section. A manual page break before it still belongs to the old one, and
//! they go under it.
use super::{Content, Control, Item, PageBreak, Plan, Role, Settled, Slice, joints, others};
use crate::{
    Composer, Diagnostic, Result, Statistics, Styles,
    layout::{Run, Working, measure},
    runtime::Job,
    vdt::Influence,
};
use std::{collections::BTreeSet, sync::Arc};

pub(super) fn manual(item: &Item) -> bool {
    matches!(&item.content, Content::Control(Control::Break { manual: true, target, .. }) if *target != PageBreak::Column)
}

/// The manual page breaks that lead to the title or the part of this run.
pub(super) fn breaks(run: Option<&Run>) -> usize {
    let Some(run) = run.filter(|run| run.left.is_some()) else { return 0 };
    let leads = |i: &&Item| manual(i) || matches!(i.content, Content::Control(Control::Number(_)));
    let count = run.items.iter().take_while(leads).count();
    if run.items[..count].iter().any(manual) { count } else { 0 }
}

/// Whether a title or a part opens a page for this run.
pub(super) fn opens(run: &Run) -> bool {
    let first = run.items.iter().find(|i| !matches!(i.content, Content::Control(Control::Number(_))));
    first.is_some_and(|i| match &i.content {
        Content::Control(Control::Part(_)) => true,
        _ => matches!(i.role, Role::Heading(_)) && !matches!(i.style.break_before, PageBreak::Auto | PageBreak::Column),
    })
}

/// The first of the pages before `end` that hold nothing but objects. One
/// already begun ends on the sheets it began on.
pub(super) fn from(set: &Settled, end: usize) -> usize {
    let placed = &set.placed;
    let moves = |s: &Slice| s.floating && !matches!(set.items[s.item].role, Role::Note(_));
    let here = |s: &&Slice| s.page < end;
    let text = placed.slices.iter().filter(here).filter(|s| !moves(s)).map(|s| s.page).max();
    let whole = placed.fixed.keys().chain(placed.parts.keys()).copied().filter(|p| *p < end).max();
    let asked = placed.requested_pages.min(end);
    let mut from = text.max(whole).map_or(set.pages.start, |last| last + 1).max(asked);
    loop {
        let begun: BTreeSet<_> = placed.slices.iter().filter(|s| s.page < from).map(|s| s.item).collect();
        let last = placed.slices.iter().filter(here).filter(|s| begun.contains(&s.item)).map(|s| s.page).max();
        match last {
            Some(last) if last >= from => from = last + 1,
            _ => return from,
        }
    }
}

/// The page after the text of `set`, and the objects that stand from there.
fn alone(set: &Settled) -> (usize, Vec<usize>) {
    let end = from(set, usize::MAX);
    let mut seen = BTreeSet::new();
    let left = set.placed.slices.iter().filter(|s| s.page >= end && seen.insert(s.item)).map(|s| s.item);
    (end, left.collect())
}

/// Whether an object waits after the text of `set`, or stands beside the end
/// of it, where a break after the text might not leave it.
pub(super) fn waits(set: &Settled) -> bool {
    let end = from(set, usize::MAX);
    let moves = |s: &&Slice| s.floating && !matches!(set.items[s.item].role, Role::Note(_));
    set.placed.slices.iter().rev().take_while(|s| s.page + 1 >= end).any(|s| moves(&s))
}

/// Take the last pages of `set`, the ones with nothing but objects, and
/// return their objects at the measure of `next`. Where its columns differ,
/// it also receives them at the measure of the main one.
#[allow(clippy::too_many_arguments)]
pub(super) fn take(
    plan: &Plan<'_>,
    worker: &mut Composer,
    set: &mut Settled,
    next: &mut Run,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    job: &mut Job<'_>,
) -> Result<Vec<Item>> {
    let Some(door) = next.left.as_deref().filter(|_| opens(next)) else { return Ok(vec![]) };
    let (end, left) = alone(set);
    let Some(&last) = left.last() else { return Ok(vec![]) };
    let mut items = vec![];
    for &i in &left {
        items.push(again(plan, worker, &set.items[i], (Some(door), &next.styles), stats, job)?);
    }
    if others::main_column(&next.styles).is_some() {
        let plan = Plan { main_measure: true, ..*plan };
        let mut wide = vec![];
        for &i in &left {
            wide.push(again(&plan, worker, &set.items[i], (Some(door), &next.styles), stats, job)?);
        }
        next.wide.splice(0..0, wide);
    }
    // They have their pages before the title asks for its own.
    items.push(Item::control(set.items[last].id, Control::PageFence, &next.styles));
    set.placed.keep_before(end);
    set.pages.end = end;
    diagnostics.retain(|d| d.page.is_none_or(|page| page < end));
    Ok(items)
}

/// The book keeps the text of a box at the measure of its own section. An
/// edit cannot start from there when the box stands on other sheets.
pub(super) fn pin(set: &Settled, work: &mut Working<'_>) {
    fn visit(item: &Item, work: &mut Working<'_>) {
        match &item.content {
            Content::Inset(frame) => frame.items().for_each(|child| visit(child, work)),
            Content::Text { paragraph, generated: None, .. } => {
                let own = work.measured.get(item.id.chapter).and_then(|c| c.get(item.id.index)?.as_deref());
                let own = own.and_then(|own| own.paragraph.lines.first());
                if own.zip(paragraph.lines.first()).is_some_and(|(a, b)| (a.measure - b.measure).abs() > 0.01) {
                    work.influence.insert(item.id, Influence::Pinned);
                }
            }
            _ => (),
        }
    }
    let boxed = |s: &&Slice| s.floating && s.lines.start == 0;
    set.placed.slices.iter().filter(boxed).for_each(|s| visit(&set.items[s.item], work));
}

/// An object that waits for a page, at the measure it finds there. `door`
/// tells the manuscript where the sheets change.
pub(super) fn again(
    plan: &Plan<'_>,
    worker: &mut Composer,
    item: &Item,
    (door, sheet): (Option<&measure::Door>, &Arc<Styles>),
    stats: &mut Statistics,
    job: &mut Job<'_>,
) -> Result<Item> {
    if let (Content::Inset(_), Some(door)) = (&item.content, door) {
        let door = door.at(item.id);
        let spill = measure::Spill { door: &door, sheet, end: None, depth: 1. };
        let mut work = Working::new(plan.chapters, None);
        let made = measure::spill(plan, worker, stats, &mut work, job, &spill)?;
        if let Some(made) = made.into_iter().find(|made| made.id == item.id && made.floats().is_some()) {
            return Ok(made);
        }
    }
    let local = Plan { styles: sheet, main: sheet, ..*plan };
    let width = if plan.main_measure { joints::opening(sheet) } else { joints::width(sheet) };
    joints::again(&local, worker, item, width)
}
