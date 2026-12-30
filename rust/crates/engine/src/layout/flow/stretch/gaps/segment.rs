//! What is found in the pages between two forced breaks.
use super::super::{BOX_EPS, Driver, Pagination};
use crate::layout::flow::BTreeMap;
use std::{
    collections::BTreeSet,
    ops::{Range, RangeInclusive},
    sync::Arc,
};

/// Where an adjustment goes: an item, and how many pieces of it stand before
/// the one that is lowered. It follows the piece when the text above moves.
/// A picture that grows is addressed as piece [`GROWN`].
pub(in super::super) type Key = (usize, u32);

pub(in super::super) const GROWN: u32 = u32::MAX;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Kind {
    Heading(u8),
    List,
    Display,
    /// Under a float, and the float itself when it covers more columns.
    Float(Option<Wide>),
    /// A box that ends the column, and the room under it.
    Box(f64),
    Loose,
    /// A picture with a safe area, and the lines that it can still take.
    Picture(f64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) struct Wide {
    /// Its page, and its place among the slices there.
    pub slice: (usize, usize),
    pub under: usize,
}

#[derive(Clone, Copy, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(in super::super) struct Candidate {
    pub key: Key,
    pub kind: Kind,
    pub item: usize,
}

#[derive(Clone, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(in super::super) struct Gap {
    pub page: usize,
    pub column: usize,
    /// The measure of a part page.
    pub measure: Option<f64>,
    pub lines: usize,
    pub candidates: Vec<Candidate>,
}

impl Gap {
    /// The paragraphs that it can set a line longer.
    pub fn texts(&self) -> impl Iterator<Item = usize> + '_ {
        self.candidates.iter().filter(|c| c.kind == Kind::Loose).map(|c| c.item)
    }
}

pub(super) type Shape = BTreeMap<(usize, usize, usize), Vec<(usize, bool)>>;

/// The last page before the text that follows a segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(in super::super) enum Last {
    /// The segment ends its chapter.
    Closing(usize),
    /// The chapter goes on after it, blank pages included.
    Before(usize),
}

/// Pages between two forced breaks. No line moves across either.
#[derive(Clone, Debug)]
#[cfg_attr(test, derive(PartialEq))]
pub(in super::super) struct Segment {
    pub pages: RangeInclusive<usize>,
    /// The last page with text. Only objects that wait stand after it.
    pub text: usize,
    /// Where the pages up to the next text end.
    pub last: Option<Last>,
    pub gaps: Arc<Vec<Gap>>,
    pub shape: Arc<Shape>,
    pub rounds: usize,
    pub done: bool,
}

/// A segment that is being read.
#[derive(Default)]
pub(super) struct Open {
    pub gaps: Vec<Gap>,
    pub shape: Shape,
}

/// What was found in a former placement, and the pages that it still holds
/// for, in order.
#[derive(Default)]
pub(in super::super) struct Known<'a> {
    pub segments: &'a [Segment],
    pub pages: &'a [Range<usize>],
}

impl Known<'_> {
    /// The segment whose text starts at `page`, when all of it still holds.
    pub(super) fn at(&self, page: usize) -> Option<&Segment> {
        let pages = &self.pages[self.pages.partition_point(|p| p.end <= page)..];
        let pages = pages.first().filter(|p| p.contains(&page))?;
        let found = self.segments.get(self.segments.partition_point(|s| s.text < page))?;
        let starts = found.shape.keys().next().is_some_and(|k| k.0 == page);
        (starts && found.text < pages.end).then_some(found)
    }
}

impl Segment {
    pub fn empty(&self) -> usize {
        self.gaps.iter().map(|g| g.lines).sum()
    }
    /// The objects on the pages of the text.
    pub fn objects(&self) -> BTreeSet<usize> {
        let places = self.shape.iter().filter(|((page, band, _), _)| *page <= self.text && *band == usize::MAX);
        places.flat_map(|(_, blocks)| blocks.iter().map(|b| b.0)).collect()
    }
    /// Whether both hold the same pages of text, with no more pages after them.
    pub fn stands(&self, next: &Self) -> bool {
        self.pages.start() == next.pages.start()
            && self.text == next.text
            && next.pages.end() <= self.pages.end()
            // A chapter is balanced like a document of its own.
            && match (self.last, next.last) {
                (Some(Last::Closing(own)), Some(Last::Closing(next))) => next <= own,
                (own, next) => own == next,
            }
    }
    pub fn box_room(&self) -> f64 {
        let rooms = self.gaps.iter().flat_map(|g| &g.candidates);
        rooms.filter_map(|c| if let Kind::Box(px) = c.kind { Some(px) } else { None }).sum()
    }
    pub fn settled(&self) -> bool {
        self.empty() == 0 && self.box_room() <= BOX_EPS
    }
    /// The boxes that take the room below them, among sorted `keys`.
    pub fn frames(&self, keys: &[Key]) -> Vec<Key> {
        let boxes = self.gaps.iter().flat_map(|g| &g.candidates).filter(|c| matches!(c.kind, Kind::Box(_)));
        let mut found: Vec<Key> = boxes.map(|c| c.key).filter(|k| keys.binary_search(k).is_ok()).collect();
        found.sort_unstable();
        found.dedup();
        found
    }
    /// The first page and column that hold other content in `next`.
    pub fn divergence(&self, next: &[Self]) -> Option<(usize, usize)> {
        self.shape
            .iter()
            .find(|(place, blocks)| {
                next.iter().find(|s| s.pages.contains(&place.0)).and_then(|s| s.shape.get(place)) != Some(blocks)
            })
            .map(|(place, _)| (place.0, place.2))
    }
}

impl Driver<'_, '_, '_, '_, '_> {
    /// The segments of the last placement. Most of its pages can be those of
    /// the one before, which were read then.
    pub(in super::super) fn collect(&mut self, placed: &Pagination) -> Vec<Segment> {
        let pages = self.kept.since(&self.found.0);
        let known = Known { segments: &self.found.1, pages: &pages };
        let found = super::collect(self.on.plan, &self.policy, self.on.items, placed, &known);
        #[cfg(test)]
        {
            let known = Known::default();
            assert_eq!(found, super::collect(self.on.plan, &self.policy, self.on.items, placed, &known));
        }
        self.found = (self.kept.marks(), found.clone());
        found
    }
}
