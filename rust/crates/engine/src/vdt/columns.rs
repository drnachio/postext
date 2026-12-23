//! Physical sub-columns inside a page column or a box.
use super::Callout;
use crate::{BlockId, Color, Rect};
use std::ops::Range;

/// The part of one authored `:::columns` passage placed in this frame.
/// A group inside another box has no extra visual container. Use the
/// enclosing [Callout::groups] to find it by its own opening fence.
#[derive(Clone, Debug, PartialEq)]
pub struct ColumnGroup {
    /// Opening fence in the source chapter.
    pub block: BlockId,
    /// Closing fence when present. Positions are resolved by the owning snapshot.
    pub closing: Option<BlockId>,
    /// True for independent streams continued in their original slots.
    pub parallel: bool,
    /// True on a portion following a page or column break.
    pub continued: bool,
    /// Whether each slot measures less than six body em units.
    pub narrow: bool,
    /// Slots in flow order, including empty ones.
    pub columns: Box<[GroupColumn]>,
    /// Optional painted dividers, one per gutter, in sheet coordinates.
    pub rules: Box<[(Rect, Color)]>,
}

/// A slot in a [ColumnGroup]. Its children keep their own text
/// coordinates, direction, source and semantic role.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupColumn {
    /// Available breadth and the height of the tallest occupied slot.
    pub bounds: Rect,
    /// Range in the page fragment array including any descendant boxes.
    pub children: Range<usize>,
}

impl Callout {
    /// Divider geometry and color, in group and gutter order.
    pub fn column_rules(&self) -> impl Iterator<Item = &(Rect, Color)> {
        self.groups.iter().flat_map(|g| g.rules.iter())
    }
}

impl super::Fragment {
    /// Physical group owning this otherwise transparent frame. A titled
    /// box can contain further groups in [Callout::groups].
    pub fn column_group(&self) -> Option<&ColumnGroup> {
        self.callout.as_ref()?.groups.first().filter(|g| g.block == self.block)
    }
}

impl crate::Snapshot {
    /// Entire fenced passage for any of the group's continued placements.
    /// Use [Self::source] on [ColumnGroup::block] for the opening line alone.
    pub fn column_source(&self, group: &ColumnGroup) -> Option<crate::SourceRange> {
        let mut range = self.source(group.block)?;
        if let Some(closing) = group.closing {
            range.end = self.source(closing)?.end;
        }
        Some(range)
    }
}
