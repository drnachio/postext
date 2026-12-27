//! Findings about objects that ask for text beside them.
use super::{Content, Control, Item, Pagination, Plan, Slice, authored};
use crate::{Diagnostic, Fragment};

/// The page that an object left because the rest of its column was too short
/// for it, with whether that column holds a block of the text. No break
/// stands between them.
fn left(placed: &Pagination, at: usize, items: &[Item]) -> Option<(usize, bool)> {
    let s = &placed.slices[at];
    let own = |l: &&Slice| !l.floating && l.item < s.item;
    let last = placed.slices[..at].iter().rev().find(own).filter(|_| !s.floating)?;
    let near = items[last.item].id.chapter == items[s.item].id.chapter;
    let breaks = |i: &Item| match &i.content {
        Content::Control(c) => !matches!(c, Control::Number(_) | Control::Skip(_)),
        _ => false,
    };
    let moved = !last.wide && !s.wide && (last.page, last.column) != (s.page, s.column);
    // A box that lines may run beside is no block of the text.
    let beside = |i: &Item| matches!(i.content, Content::Inset(_)) && i.wrap().is_some();
    let block = |l: &Slice| (l.page, l.column) == (last.page, last.column) && !l.floating && !beside(&items[l.item]);
    let text = placed.slices[..at].iter().rev().take_while(|l| l.page >= last.page).any(block);
    (near && moved && !items[last.item + 1..s.item].iter().any(breaks)).then_some((last.page, text))
}

/// An object without the text beside it that it asks for, one that left its
/// column to have it, and one whose outline is not known.
pub(super) fn tell(
    plan: &Plan<'_>,
    (placed, at): (&Pagination, usize),
    items: &[Item],
    piece: &Fragment,
    diagnostics: &mut Vec<Diagnostic>,
) {
    let s = &placed.slices[at];
    let item = placed.shown(items, s);
    if s.lines.start > 0 || item.refused().is_none() && item.wrap().is_none() {
        return;
    }
    let boxed = matches!(item.content, Content::Inset(_));
    let known = item.anchor.as_deref();
    // Each outline is told of once.
    let told = |d: &Diagnostic| {
        let v = d.details.as_ref().filter(|_| d.code == "textWrap");
        v.is_some_and(|v| v["reason"] == "noContour" && v["resourceId"].as_str() == known)
    };
    let unknown = item.wrap().is_some_and(|w| w.unknown) && !diagnostics.iter().any(told);
    let mut tell = |reason: &str, page: usize| {
        let mut d = Diagnostic::warning("textWrap", format!("no text stands beside an object as it asks: {reason}"));
        d.page = Some(page);
        if boxed {
            d.source = plan.chapters[item.id.chapter].range(item.id.index);
            d = d.with("reason", reason).with("box", piece.callout.as_ref().map(|c| c.style.to_string()));
        } else {
            d.source = authored(plan, item).filter(|_| !s.floating);
            d = d.with("reason", reason).with("resourceId", known);
        }
        diagnostics.push(d);
    };
    let left = left(placed, at, items);
    if let Some(why) = item.refused() {
        // It was refused where the text came to it.
        return tell(why.code(), left.map_or(s.page, |(page, _)| page));
    }
    if let Some((page, true)) = left {
        tell("moved", if boxed { page } else { s.page });
    }
    if unknown {
        tell("noContour", s.page);
    }
}
