//! Lists that give space back: an item that lacks a fraction of a line to
//! keep one more of them at the foot of its column takes it from the
//! space between the items (`headings.balancing.shrinkListSpacing`).
use super::{
    BLK_FLAG_LIST, BLK_FLAG_LIST_GIVES, BLK_FLAG_LIST_OPENS, Content, FIT_EPS, FlowCursor, FlowFrame, FlowRunOutput,
    Geometry, Item, Role, SLICE_F64_STRIDE, SLICE_U32_STRIDE, Slice,
};
use crate::{BlockKind, markup::Inline};
use postext_layout::paginate::ColumnTurn;
use std::cell::Cell;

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

/// The depth of a block without the space that the list under it added.
pub(super) fn own(item: &Item, geo: &[f64; SLICE_F64_STRIDE], grid: f64) -> f64 {
    if item.style.snap { super::panels::snap(geo[0] + geo[2] + item.style.after, grid) - geo[0] } else { geo[2] }
}

/// Take that space from the text at the foot of a column, whose list went
/// to the next one: a closing band is not cut for it.
pub(super) fn part(plan: &Geometry<'_>, items: &[Item], out: &mut FlowRunOutput, grid: f64) {
    let places = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
    let depths = out.slices_f64.as_chunks_mut::<SLICE_F64_STRIDE>().0;
    for (pair, geo) in places.windows(2).zip(depths) {
        let [at, next] = [pair[0], pair[1]];
        let (index, below) = (at[0] as usize, next[0] as usize);
        if (at[2], at[3]) != (next[2], next[3])
            && index + 1 == below
            && gap(plan, &items[index], items.get(below)) == Some(Gap::Kept)
        {
            geo[3] = geo[3].min(own(&items[index], geo, grid));
        }
    }
}

/// The items that open a list under a box of their run, whose space above
/// holds what brings the box to the grid. The items after them can take all
/// of it, but they themselves no more than their own margin.
pub(super) struct Lent<'a> {
    pub items: &'a [usize],
    pub grid: f64,
    pub frames: &'a [FlowFrame],
    /// The depth of the columns of the first page and of the others.
    pub depths: [f64; 2],
    /// What the column asked about offers, and where its text ends with the
    /// margin that it owes.
    pub at: Cell<(f64, f64)>,
}

impl Lent<'_> {
    pub fn gives(&self, item: &Item, turn: ColumnTurn, section: u32) -> bool {
        let line = item.height();
        if self.items.binary_search(&turn.block).is_err() || line <= 0. {
            return true;
        }
        let (offered, used) = self.at.get();
        let frame = self.frames.iter().find(|f| (f.page, f.column) == (turn.page, turn.column));
        let depth = self.depths[usize::from(turn.page != section)];
        let depth = frame.map_or(depth, |f| f.height.min(depth)).min(offered);
        let room = depth - super::panels::snap(used, self.grid) - item.style.before;
        let lines = ((room + FIT_EPS) / line).floor().max(0.) + 1.;
        lines * line - room <= item.style.before + FIT_EPS
    }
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
