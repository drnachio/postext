use crate::Offset;
use std::ops::Range;

/// Minimum interval in percent used when moving dividers and sharing free space.
pub const MIN_PERCENT: f64 = 5.;

/// Direction in which the panels follow each other.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    /// Top to bottom, separated by a slash.
    Rows,
    /// In reading direction, separated by a vertical bar.
    Columns,
}
impl Axis {
    /// Direction of the next nested split.
    pub fn cross(self) -> Self {
        match self {
            Self::Rows => Self::Columns,
            Self::Columns => Self::Rows,
        }
    }
}

/// Width of a column or height of a row at its two ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Size {
    /// One share of the remaining space.
    Auto {
        /// No explicit asterisk was written.
        implicit: bool,
    },
    /// A fixed percentage, optionally slanted and optionally labelled.
    Fixed {
        /// Proportion at the first side.
        start: f64,
        /// Proportion at the opposite side, if a slant was written.
        end: Option<f64>,
        /// Retain explicit percent signs through a divider edit.
        percent: bool,
    },
}
impl Size {
    pub(super) fn values(self) -> Option<[f64; 2]> {
        match self {
            Self::Auto { .. } => None,
            Self::Fixed { start, end, .. } => Some([start.max(0.), end.unwrap_or(start).max(0.)]),
        }
    }
}

/// One panel or a nested group of panels.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitItem {
    /// Authored size, before normalization.
    pub size: Size,
    /// Range of the size alone. An implicit size has an empty token.
    pub token: Range<Offset>,
    /// Range of the item, including its optional nested group.
    pub source: Range<Offset>,
    /// Nested list inside brackets, in reading order.
    pub children: Option<Box<SplitList>>,
}

/// One sequence of rows or columns.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitList {
    /// A single-item list has no separator.
    pub axis: Option<Axis>,
    /// Children in logical order.
    pub items: Vec<SplitItem>,
    /// Location relative to the beginning of the split expression.
    pub source: Range<Offset>,
}

/// A recoverable split error. Cells and their source ranges remain available.
#[derive(Clone, Debug, PartialEq)]
pub struct SplitIssue {
    /// Authored interval responsible for this issue.
    pub source: Range<Offset>,
    /// Text of the corresponding authoring warning.
    pub message: String,
    /// Total percent for an overflow, absent for a syntax issue.
    pub total: Option<f64>,
}

/// Recoverable result of parsing an authored comic split expression.
#[derive(Clone, Debug, PartialEq)]
pub struct Split {
    /// All cells. An empty expression describes one implicit panel.
    pub tree: SplitList,
    /// Syntax, axis and overflow issues, in that order.
    pub issues: Vec<SplitIssue>,
}

pub(super) fn tenth(n: f64) -> f64 {
    let v = n * 10.;
    let base = v.floor();
    (if v - base >= 0.5 { base + 1. } else { base }) / 10.
}

impl SplitList {
    /// Locate a group, returning nothing for a missing group or leaf.
    pub fn list(&self, path: &[usize]) -> Option<&Self> {
        let mut group = self;
        for &i in path {
            group = group.items.get(i)?.children.as_deref()?;
        }
        Some(group)
    }

    /// Visit size tokens in source order using a single path buffer.
    /// The visitor gets the parent path, item index and item.
    pub fn visit(&self, mut visitor: impl FnMut(&[usize], usize, &SplitItem)) {
        fn walk(list: &SplitList, path: &mut Vec<usize>, visit: &mut impl FnMut(&[usize], usize, &SplitItem)) {
            for (i, item) in list.items.iter().enumerate() {
                visit(path, i, item);
                if let Some(children) = &item.children {
                    path.push(i);
                    walk(children, path, visit);
                    path.pop();
                }
            }
        }
        walk(self, &mut Vec::new(), &mut visitor);
    }

    /// Number of panels, excluding non-leaf groups.
    pub fn panels(&self) -> usize {
        self.items.iter().map(|item| item.children.as_deref().map_or(1, Self::panels)).sum()
    }

    /// Pairs of divider percentages at the start and end of the frame.
    /// A list of N cells has N-1 dividers. The last edge always reaches 100%.
    pub fn lines(&self) -> Vec<[f64; 2]> {
        boundaries(self.items.iter().map(|item| item.size))
    }
}

// Use the same resolver for authored and tentative sizes. A move can
// test two alternative tokens without cloning the nested groups.
pub(super) fn boundaries(sizes: impl Iterator<Item = Size> + Clone) -> Vec<[f64; 2]> {
    let mut fixed = [0.; 2];
    let mut stars = 0usize;
    let mut n = 0;
    for size in sizes.clone() {
        n += 1;
        if let Some(v) = size.values() {
            fixed[0] += v[0];
            fixed[1] += v[1];
        } else {
            stars += 1;
        }
    }
    if n < 2 {
        return vec![];
    }
    let room = 100. - stars as f64 * MIN_PERCENT;
    let scale = fixed.map(|sum| if sum > room && sum > 0. { room / sum } else { 1. });
    let share = |end: usize| (100. - fixed[end] * scale[end]).max(0.) / stars.max(1) as f64;
    let mut at = [0.; 2];
    let mut prior = [0.; 2];
    let mut out = Vec::with_capacity(n - 1);
    for size in sizes.take(n - 1) {
        let values = size.values();
        for end in 0..2 {
            at[end] += values.map_or_else(|| share(end), |v| v[end] * scale[end]);
            prior[end] = at[end].max(prior[end]).min(100.);
        }
        out.push(prior);
    }
    out
}
