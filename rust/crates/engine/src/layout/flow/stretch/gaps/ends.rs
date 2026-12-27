//! What ends a column before the text fills it.
use crate::layout::flow::{Content, Control, Geometry, Item, PageBreak, Pagination, Slice};

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Break {
    None,
    Column,
    Page,
}

pub(super) fn forced(plan: &Geometry<'_>, last: &Slice, next: &Slice, items: &[Item]) -> Break {
    if last.item >= next.item {
        return Break::None;
    }
    let following = &items[next.item];
    let mut result = match following.style.break_before {
        PageBreak::Auto if items[last.item].id.chapter == following.id.chapter => Break::None,
        PageBreak::Column => Break::Column,
        _ => Break::Page,
    };
    for item in &items[last.item + 1..next.item] {
        match &item.content {
            Content::Control(Control::Break { target: PageBreak::Column, .. }) if result == Break::None => {
                result = Break::Column;
            }
            Content::Control(Control::Break { target: PageBreak::Column, .. }) => (),
            _ if crate::layout::flow::runs_on(plan, item) => (),
            Content::Control(
                Control::Break { .. }
                | Control::PageFence
                | Control::Leaf
                | Control::Comic { .. }
                | Control::Sheets(_)
                | Control::Part(_)
                | Control::EndPart,
            ) => return Break::Page,
            _ => (),
        }
    }
    result
}

/// A page-wide box that finds no room under a band ends the page there,
/// unless that band was cut level for it.
pub(super) fn leaves(
    plan: &Geometry<'_>,
    placed: &Pagination,
    band: usize,
    next: &Slice,
    items: &[Item],
    page: usize,
) -> bool {
    let item = &items[next.item];
    crate::layout::flow::crosses(item)
        && next.lines.start == 0
        && plan.styles.page.banded()
        && plan.styles.settings["headings"]["balancing"]["beforeSpan"] != false
        && placed.caps.get(&(page, band)).is_none_or(|cut| cut.after_layout)
}

/// So does a title across the page.
pub(super) fn left(next: &Slice, items: &[Item]) -> bool {
    next.lines.start == 0 && crate::layout::flow::heading::banded(&items[next.item]).is_some()
}
