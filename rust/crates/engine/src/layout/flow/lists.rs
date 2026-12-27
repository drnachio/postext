//! Lists that give space back: an item that lacks a fraction of a line to
//! keep one more of them at the foot of its column takes it from the
//! space between the items (`headings.balancing.shrinkListSpacing`).
use super::{
    BLK_FLAG_LIST, BLK_FLAG_LIST_GIVES, BLK_FLAG_LIST_OPENS, Content, FlowCursor, Geometry, Item, Role, Slice,
};
use crate::{BlockKind, markup::Inline};

pub(super) fn give(styles: &crate::Styles) -> bool {
    let v = &styles.settings["headings"]["balancing"];
    v["enabled"] != false && v["shrinkListSpacing"] == true
}

/// Whether the end of an item that closed on the grid stands off it, moved
/// up by the space that an item below it took.
pub(super) fn raised(end: f64, grid: f64) -> bool {
    grid > 0. && (end - (end / grid).round() * grid).abs() > 0.05
}

/// Under a box that closed on the grid, the room below its `foot` is space
/// above the list that follows, so the list can give it back too.
pub(super) fn under(plan: &Geometry<'_>, next: Option<&Item>, foot: f64, cursor: &mut FlowCursor) {
    let Some(next) = next.filter(|n| give(plan.styles) && n.style.snap_top != Some(true)) else { return };
    if flags(plan, next) & BLK_FLAG_LIST_OPENS != 0 {
        cursor.pending_spacing = cursor.used_height - foot + cursor.pending_spacing.max(next.style.before);
        cursor.used_height = foot;
    }
}

/// Whether an item opens a list on a grid line. The space over it belongs to
/// the grid and is not one that its list can give back.
pub(super) fn seated(plan: &Geometry<'_>, item: &Item) -> bool {
    item.style.snap_top == Some(true) && give(plan.styles) && flags(plan, item) & BLK_FLAG_LIST_OPENS != 0
}

/// The space above the first block of a run, at `y`. The slice of a box right
/// above it holds what [under] lent to the list, which counts only once.
/// Over a list that opens on the grid nothing is told as space.
pub(super) fn owed(slices: &[Slice], (item, page, column): (usize, usize, usize), before: f64, y: f64) -> f64 {
    match slices.last() {
        Some(s)
            if (s.item + 1, s.page, s.column) == (item, page, column) && (s.y + s.depth - y + before).abs() > 0.01 =>
        {
            y - s.y - s.depth
        }
        _ => before,
    }
}

/// How the space between a block and the list under it is told, so that
/// the list gives back the space that 1.x takes. It counts what stands
/// between them on the page, also what brings a box to the grid, but never
/// the space over a list that opens on a grid line itself.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Gap {
    /// The list holds all of it.
    Given,
    /// The block above holds all of it.
    Kept,
}

pub(super) fn gap(plan: &Geometry<'_>, item: &Item, next: Option<&Item>) -> Option<Gap> {
    let next = next?;
    let boxed = matches!(item.content, Content::Inset(_)) && item.style.snap;
    let text = matches!(item.role, Role::Paragraph | Role::Quote | Role::Heading(_));
    let text = text && matches!(item.content, Content::Text { .. });
    if !(boxed || text) || flags(plan, next) & BLK_FLAG_LIST_OPENS == 0 {
        return None;
    }
    if next.style.snap_top == Some(true) { Some(Gap::Kept) } else { boxed.then_some(Gap::Given) }
}

/// The depth of a slice that has to stand in its column. An item that moved
/// up has lines at the foot, with the way to the grid line under it past them.
pub(super) fn inked(styles: &crate::Styles, item: &Item, s: &Slice) -> f64 {
    let list = matches!(item.role, Role::ListItem(_)) && matches!(item.content, Content::Text { .. });
    if list && give(styles) { s.depth.min(s.lines.len() as f64 * item.height()) } else { s.depth }
}

/// The space under the block above a list that opens on the grid.
pub(super) fn kept(item: &Item, next: &Item, grid: f64) -> f64 {
    let (after, before) = (item.style.after, next.style.before);
    if item.style.snap && grid > 0. { after + (before / grid - 1e-6).ceil() * grid } else { after.max(before) }
}

pub(super) fn flags(plan: &Geometry<'_>, item: &Item) -> u32 {
    if !matches!(item.role, Role::ListItem(_)) || !matches!(item.content, Content::Text { .. }) {
        return 0;
    }
    let Some(chapter) = plan.chapters.get(item.id.chapter) else { return BLK_FLAG_LIST };
    let above = (0..item.id.index)
        .rev()
        .filter_map(|i| chapter.block(i))
        .filter(|b| b.footnote.is_none())
        .find(|b| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_) | BlockKind::Directive(_)));
    let opens = !above.is_some_and(|b| matches!(b.kind, BlockKind::ListItem(..)));
    // The notes that its lines cite take their room at the same foot.
    let cites = plan.styles.settings["footnotes"]["placement"] != "chapterEnd"
        && chapter
            .block(item.id.index)
            .is_some_and(|b| b.text.spans.iter().any(|span| matches!(span.role, Inline::Footnote(_))));
    BLK_FLAG_LIST | if opens { BLK_FLAG_LIST_OPENS } else { 0 } | if cites { BLK_FLAG_LIST_GIVES } else { 0 }
}
