//! Balancing goes through the whole book at once, and some of its steps are
//! taken for every chapter as soon as one of them asks for it. Each chapter
//! leaves here what it asked for, so that one set again alone takes the same
//! steps, and the others can stand only while the book still takes them.
use super::{Driver, Segment};
use crate::layout::flow::{Item, Pagination, floats::Floats};
use std::collections::{BTreeMap, BTreeSet};

/// What a chapter asks of the balancing of its book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Asks {
    bits: u32,
    /// The rounds that moved the start of the chapters after it, or its own
    /// pages. What such a round finds in those chapters is not about them.
    moves: u64,
    /// The rounds that tried something in it.
    tried: u64,
    /// A bit for each value that its placements left in [Left::rest].
    rests: u32,
}

/// What a chapter leaves to the next one, although that starts on a page of
/// its own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Left {
    /// Its last band changes the first cuts, before balancing and after.
    pub cuts: [bool; 2],
    /// The marks of its last title across the page.
    pub rest: u8,
}

impl Asks {
    const fn bit(n: u32) -> Self {
        Self { bits: 1 << n, moves: 0, tried: 0, rests: 0 }
    }

    /// Whether a round of the book moved one chapter and tried another after
    /// it, where one of both is among the `own`. Alone they do not meet.
    pub fn meet(chapters: &[Self], own: impl Fn(usize) -> bool) -> bool {
        let (mut all, mut mine) = (0, 0);
        chapters.iter().enumerate().any(|(n, c)| {
            let own = own(n);
            let met = c.tried & if own { all } else { mine } != 0;
            all |= c.moves;
            mine |= if own { c.moves } else { 0 };
            met
        })
    }

    /// A band ends with a box that leaves it, or was short before its cut.
    pub const EXITS: Self = Self::bit(0);
    /// A column ends short.
    pub const SHORT: Self = Self::bit(1);
    /// Something could fill it.
    pub const OFFERS: Self = Self::bit(2);
    /// A band that ends its section was cut.
    pub const CLOSES: Self = Self::bit(3);
    /// A lever stayed.
    pub const MOVED: Self = Self::bit(4);
    /// A round was placed for it.
    pub const TRIED: Self = Self::bit(5);
    /// It has objects that leave the text.
    pub const FLOATS: Self = Self::bit(6);
    /// Lines were set at another measure when the bands were opened.
    pub const RESET: Self = Self::bit(7);
    /// The same during the rounds.
    pub const BROKEN: Self = Self::bit(8);
    /// Bands stay cut after the first rounds.
    pub const CUT: Self = Self::bit(9);
    /// Its last band left something to the cuts of the next chapter, or not,
    /// before balancing and after.
    const SPILLS: [[Self; 2]; 2] = [[Self::bit(13), Self::bit(14)], [Self::bit(15), Self::bit(16)]];
    /// Its own cuts depend on what the chapter before left.
    const READS: [Self; 2] = [Self::bit(17), Self::bit(18)];
    /// `MOVED`, `TRIED` and `BROKEN` after the closing cuts.
    const LATER: [(Self, Self); 3] =
        [(Self::MOVED, Self::bit(10)), (Self::TRIED, Self::bit(11)), (Self::BROKEN, Self::bit(12))];

    fn has(self, other: Self) -> bool {
        self.bits & other.bits != 0
    }

    pub fn add(&mut self, other: Self) {
        self.bits |= other.bits;
    }

    /// Whether a book with these requests goes past the first look.
    fn runs(self) -> bool {
        self.has(Self::EXITS) || self.has(Self::SHORT) && self.has(Self::OFFERS)
    }

    pub fn spills(&mut self, later: bool, left: bool) {
        self.add(Self::SPILLS[usize::from(later)][usize::from(left)]);
    }

    pub fn reads(&mut self, later: bool) {
        self.add(Self::READS[usize::from(later)]);
    }

    pub fn rests(&mut self, rest: u8) {
        self.rests |= 1 << rest;
    }

    /// Whether the first of these chapters with text stays as it is when the
    /// one before it leaves `now` and not `old`.
    pub fn bears(chapters: &[Self], old: Option<Left>, now: Option<Left>) -> bool {
        let (Some(old), Some(now)) = (old, now) else { return false };
        let near = chapters.iter().position(|a| a.rests != 0).map_or(chapters.len(), |n| n + 1);
        let reads = |k: usize| chapters[..near].iter().any(|a| a.has(Self::READS[k]));
        near == 0 || old.rest == now.rest && (0..2).all(|k| old.cuts[k] == now.cuts[k] || !reads(k))
    }

    /// What the last chapter with text of these leaves to the next one.
    /// `None` if one placement left another thing than the next.
    pub fn left(chapters: &[Self]) -> Option<Left> {
        let Some(last) = chapters.iter().rev().find(|a| a.rests != 0) else { return Some(Left::default()) };
        let one = Self::SPILLS.iter().all(|[no, yes]| !(last.has(*no) && last.has(*yes)));
        let cuts = Self::SPILLS.map(|[_, yes]| last.has(yes));
        (one && last.rests.is_power_of_two()).then(|| Left { cuts, rest: last.rests.trailing_zeros() as u8 })
    }

    /// The same request in the rounds after the closing cuts.
    pub fn later(self) -> Self {
        Self::LATER.iter().find(|(first, _)| *first == self).map_or(self, |(_, later)| *later)
    }

    /// Whether rounds that left these requests end with pages placed anew.
    fn places(self, [moved, tried, broken]: [Self; 3]) -> bool {
        self.has(moved) || self.has(tried) && (self.has(Self::FLOATS) || self.has(broken))
    }

    /// The steps that every chapter takes.
    pub fn steps(self) -> Steps {
        let closing = self.runs() && self.has(Self::CLOSES);
        let first = self.places(Self::LATER.map(|(first, _)| first));
        Steps {
            runs: self.runs(),
            closing,
            again: first || closing && self.has(Self::RESET),
            cut: self.has(Self::CUT),
            last: self.places(Self::LATER.map(|(_, later)| later)),
        }
    }

    /// Those of a book.
    pub fn all(chapters: &[Self]) -> Self {
        chapters.iter().fold(Self::default(), |a, b| Self { bits: a.bits | b.bits, ..a })
    }
}

/// The steps of balancing that belong to the whole book.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct Steps {
    /// Some column of the book is looked into.
    pub runs: bool,
    /// The closing bands are opened first.
    pub closing: bool,
    /// The text is placed again after the first rounds. The bands do not
    /// take their first cuts back.
    pub again: bool,
    /// The columns are filled once more after the cuts.
    pub cut: bool,
    /// The text is placed again after those rounds.
    pub last: bool,
}

/// The chapter of the text on a page.
pub(super) fn chapters(items: &[Item], placed: &Pagination) -> BTreeMap<usize, usize> {
    let text = placed.slices.iter().filter(|s| !s.floating);
    text.map(|s| (s.page, items[s.item].id.chapter)).collect()
}

/// Where the chapters stand.
#[derive(Default, PartialEq)]
pub(super) struct Stand {
    /// The first page with text of each chapter.
    pub starts: BTreeMap<usize, usize>,
    /// The chapter of each page with text.
    pub of: BTreeMap<usize, usize>,
}

impl Stand {
    pub fn read(items: &[Item], placed: &Pagination) -> Self {
        let of = chapters(items, placed);
        let mut starts = BTreeMap::new();
        of.iter().for_each(|(&page, &chapter)| {
            starts.entry(chapter).or_insert(page);
        });
        Self { starts, of }
    }
}

/// The chapters that a round set on other pages, counted from their own
/// start, or with another number of them.
pub(super) fn moved((stand, segments): (&Stand, &[Segment]), (next, found): (&Stand, &[Segment])) -> BTreeSet<usize> {
    let read = |Stand { starts, of }: &Stand, segments: &[Segment]| {
        let mut read: BTreeMap<usize, Vec<(isize, isize)>> = BTreeMap::new();
        let ends = starts.values().skip(1).map(|&end| Some(end)).chain([None]);
        for ((&chapter, &start), end) in starts.iter().zip(ends) {
            read.insert(chapter, vec![(0, end.map_or(0, |end| end as isize - start as isize))]);
        }
        for s in segments {
            let Some(chapter) = of.get(&s.text) else { continue };
            let from = |page: usize| page as isize - starts[chapter] as isize;
            read.entry(*chapter).or_default().push((from(*s.pages.start()), from(*s.pages.end())));
        }
        read
    };
    let (before, after) = (read(stand, segments), read(next, found));
    before.into_iter().filter(|(chapter, own)| after.get(chapter) != Some(own)).map(|(chapter, _)| chapter).collect()
}

/// The chapters with a cut that `which` accepts.
pub(super) fn cut(
    items: &[Item],
    placed: &Pagination,
    which: impl Fn(&super::Cut) -> bool,
) -> impl Iterator<Item = usize> {
    let mut pages: Vec<usize> = placed.caps.iter().filter(|(_, c)| which(c)).map(|(k, _)| k.0).collect();
    pages.dedup();
    let of = if pages.is_empty() { BTreeMap::new() } else { chapters(items, placed) };
    pages.into_iter().filter_map(move |p| of.get(&p).copied())
}

/// What the first look at the columns finds.
pub(super) fn look(asks: &mut [Asks], (items, floats): (&[Item], &Floats), placed: &Pagination, segments: &[Segment]) {
    cut(items, placed, |c| c.exit.is_some() || c.closing && c.short).for_each(|c| asks[c].add(Asks::EXITS));
    cut(items, placed, |c| c.closing).for_each(|c| asks[c].add(Asks::CLOSES));
    let of = chapters(items, placed);
    for s in segments {
        let Some(&chapter) = of.get(&s.text) else { continue };
        if !s.settled() {
            asks[chapter].add(Asks::SHORT);
        }
        if s.gaps.iter().any(|g| !g.candidates.is_empty()) {
            asks[chapter].add(Asks::OFFERS);
        }
    }
    if !floats.is_empty() {
        let mut own: Vec<usize> = floats.objects(items).map(|i| items[i].id.chapter).collect();
        if own.is_empty() {
            own = items.iter().map(|i| i.id.chapter).collect();
        }
        own.into_iter().for_each(|c| asks[c].add(Asks::FLOATS));
    }
}

impl Driver<'_, '_, '_, '_, '_> {
    pub(super) fn ask(&mut self, chapters: impl IntoIterator<Item = usize>, what: Asks) {
        let asks = &mut self.on.fit.trace.asks;
        chapters.into_iter().for_each(|c| asks[c].add(what));
    }

    /// The chapters of the lines set at another measure ask for this.
    pub(super) fn ask_set(&mut self, what: Asks) {
        self.ask(self.set(), what);
    }

    fn set(&self) -> Vec<usize> {
        self.on.fit.original.keys().map(|&i| self.on.items[i].id.chapter).collect()
    }

    /// Round `n` moved some chapters and tried others.
    pub(super) fn round(&mut self, n: usize, moved: &BTreeSet<usize>, mut tried: Vec<usize>) {
        tried.append(&mut self.set());
        let asks = &mut self.on.fit.trace.asks;
        moved.iter().for_each(|&c| asks[c].moves |= 1 << n);
        tried.into_iter().for_each(|c| asks[c].tried |= 1 << n);
    }
}
