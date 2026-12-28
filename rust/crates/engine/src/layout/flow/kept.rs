//! Placements that share most of their pages. Balancing places the text
//! again after each round, with other white in a few columns. Nothing is
//! open where text starts a page after a break: the pages from there to the
//! next such place are those of the last placement, as long as they start on
//! the same sheet with the same state and none of their items changed.
use super::{Flow, FlowCursor, Item, Padding, Pagination, UnderOpener, floats, stops, turns::Turns};
use crate::{
    Paragraph,
    layout::{Content, Control},
    style::PageBreak,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ops::Range,
    sync::Arc,
};

/// Everything the flow takes with it over the start of a page.
#[derive(Clone, PartialEq)]
pub(super) struct State {
    page: u32,
    following_space: f64,
    flags: [bool; 10],
    under_opener: Option<UnderOpener>,
    parted: Option<(usize, usize)>,
    cutting: super::cuts::Closed,
    live: floats::Carried,
    requested: usize,
}

/// The pages from one start to the next.
struct Stretch {
    items: Range<usize>,
    from: State,
    to: State,
    out: Pagination,
    live: floats::Pages,
    /// Paragraphs broken again for the ends of their columns.
    broken: BTreeMap<usize, Paragraph>,
}

/// The stretches of the last placement, for the next one with the same cuts.
#[derive(Default)]
pub(super) struct Kept {
    stretches: Vec<Arc<Stretch>>,
    /// Items that changed since, in what they hold or in the white they get.
    changed: BTreeSet<usize>,
}

/// The stretches of one placement, to know again later.
#[derive(Default)]
pub(super) struct Marks(Vec<Arc<Stretch>>);

#[cfg(test)]
mod tests;

impl Kept {
    pub fn change(&mut self, item: usize) {
        self.changed.insert(item);
    }

    /// The next placement has nothing in common with the last one.
    pub fn forget(&mut self) {
        *self = Self::default();
    }

    pub fn marks(&self) -> Marks {
        Marks(self.stretches.clone())
    }

    /// Pages that no placement has set since `marks`, in order. Their items
    /// have not changed either.
    pub fn since(&self, marks: &Marks) -> Vec<Range<usize>> {
        let known = |s: &&Arc<Stretch>| {
            let at = marks.0.binary_search_by_key(&s.items.start, |old| old.items.start);
            at.is_ok_and(|at| Arc::ptr_eq(&marks.0[at], s))
        };
        self.stretches.iter().filter(known).map(|s| s.from.page as usize..s.to.page as usize).collect()
    }

    /// Start a placement. `entry` tells the place of an object among those
    /// that wait. One without a place can be anywhere.
    pub fn begin(&mut self, regular: usize, entry: impl Fn(usize) -> Option<usize>) -> Reuse<'_> {
        let changed = std::mem::take(&mut self.changed);
        let entries = changed.range(regular..).map(|&item| entry(item)).collect::<Option<BTreeSet<_>>>();
        let mut last = std::mem::take(&mut self.stretches);
        if entries.is_none() {
            last.clear();
        }
        #[cfg(test)]
        tests::allow(&mut last);
        Reuse { kept: self, last, changed, entries: entries.unwrap_or_default(), open: None }
    }
}

/// A stretch that is being set, and what stood before it.
struct Open {
    item: usize,
    state: State,
    slices: usize,
    blanks: (usize, usize),
}

/// A placement that takes what it can from the last one.
pub(super) struct Reuse<'a> {
    kept: &'a mut Kept,
    last: Vec<Arc<Stretch>>,
    changed: BTreeSet<usize>,
    entries: BTreeSet<usize>,
    open: Option<Open>,
}

/// Whether the text can start a page at item `at` after a break.
fn starts(items: &[Item], at: usize) -> bool {
    let breaks =
        |i: &Item| matches!(i.content, Content::Control(Control::Break { target, .. }) if target != PageBreak::Column);
    at == 0 || stops(&items[at]) || breaks(&items[at - 1])
}

impl Reuse<'_> {
    /// The flow is about to set item `at`. Take the pages that did not change
    /// from there on, and return the item that follows them.
    pub fn pass(
        &mut self,
        flow: &mut Flow,
        seats: &floats::Seats<'_>,
        items: &[Item],
        at: usize,
        out: &mut Pagination,
        mut turns: Option<&mut Turns<'_>>,
    ) -> usize {
        if !starts(items, at) || self.open.as_ref().is_some_and(|open| open.item >= at) {
            return at;
        }
        let Some(mut state) = flow.state(seats, at, out) else { return at };
        if let Some(open) = self.open.take()
            && let Some(set) = out.since(&open, at, state.page as usize)
        {
            let live = flow.live.pages(open.state.page);
            let broken = turns.as_deref().map(|t| t.broken(open.item..at)).unwrap_or_default();
            let set = Stretch { items: open.item..at, from: open.state, to: state.clone(), out: set, live, broken };
            self.kept.stretches.push(Arc::new(set));
            #[cfg(test)]
            tests::count(false);
        }
        let mut at = at;
        while let Some(same) = self.same(at, &state) {
            out.extend(&same.out);
            flow.live.resume(&same.live, state.page);
            flow.resume(&same.to);
            if let Some(turns) = turns.as_deref_mut() {
                turns.restore(&same.broken);
            }
            state = same.to.clone();
            at = same.items.end;
            self.kept.stretches.push(same);
            #[cfg(test)]
            tests::count(true);
        }
        flow.live.log();
        let blanks = (out.blanks.len(), out.blanks.last().map_or(0, |b| b.pages.end));
        self.open = Some(Open { item: at, state, slices: out.slices.len(), blanks });
        at
    }

    fn same(&self, at: usize, state: &State) -> Option<Arc<Stretch>> {
        let found = self.last.binary_search_by_key(&at, |s| s.items.start).ok()?;
        let s = &self.last[found];
        // The text before a title looks at it.
        let own = self.changed.range(s.items.start..=s.items.end).next().is_none();
        let objects = s.from.live.asked()..s.to.live.asked();
        (own && self.entries.range(objects).next().is_none() && s.from == *state).then(|| s.clone())
    }
}

impl Flow {
    /// What the flow holds at the start of a page. None while anything can
    /// still go back over it, or waits.
    fn state(&self, seats: &floats::Seats<'_>, item: usize, out: &Pagination) -> Option<State> {
        let page = self.cursor.page_index;
        let fresh = self.cursor == FlowCursor { page_index: page, ..FlowCursor::default() };
        let from = page as usize..;
        let apart = out.numbers.range(from.clone()).next().is_none()
            && out.fixed.range(from.clone()).next().is_none()
            && out.parts.range(from).next().is_none();
        if !fresh || self.top != 0. || self.band != 0 || !apart {
            return None;
        }
        Some(State {
            page,
            following_space: self.following_space,
            flags: [
                self.balance,
                self.external_next,
                self.heading_follows,
                self.heading_run,
                self.opener_snaps,
                self.opener_above,
                self.opener_keeps,
                self.deferred_cap,
                self.closing,
                self.reentered,
            ],
            under_opener: self.under_opener,
            parted: self.parted,
            cutting: self.cutting.closed()?,
            live: self.live.carried(seats, item, page)?,
            requested: out.requested_pages,
        })
    }

    fn resume(&mut self, state: &State) {
        self.cursor = FlowCursor { page_index: state.page, ..FlowCursor::default() };
        self.following_space = state.following_space;
        [
            self.balance,
            self.external_next,
            self.heading_follows,
            self.heading_run,
            self.opener_snaps,
            self.opener_above,
            self.opener_keeps,
            self.deferred_cap,
            self.closing,
            self.reentered,
        ] = state.flags;
        (self.under_opener, self.parted) = (state.under_opener, state.parted);
        self.cutting = state.cutting.into();
    }
}

impl Pagination {
    /// A copy of what was set since a stretch opened, up to item `end` and
    /// page `until`. None if it also changed what stood before.
    fn since(&self, open: &Open, end: usize, until: usize) -> Option<Self> {
        let blank = self.blanks[..open.blanks.0].last().map_or(0, |b| b.pages.end);
        let slices = self.slices.get(open.slices..)?;
        let (items, from) = (open.item..end, open.state.page as usize);
        if blank != open.blanks.1 || slices.iter().any(|s| s.page < from || !items.contains(&s.item)) {
            return None;
        }
        macro_rules! copy {
            ($map:ident, $range:expr) => {
                self.$map.range($range).map(|(k, v)| (k.clone(), v.clone())).collect()
            };
        }
        let rows = (items.start, 0)..(items.end, 0);
        let bands = (from, 0)..(until, 0);
        let columns = (from, 0, 0)..(until, 0, 0);
        Some(Self {
            slices: slices.to_vec(),
            fitted: copy!(fitted, items.clone()),
            pieces: copy!(pieces, rows.clone()),
            numbers: copy!(numbers, from..until),
            caps: copy!(caps, bands.clone()),
            // Asked for where the item after the band stops it.
            asked: copy!(asked, items.start + 1..=items.end),
            boundaries: copy!(boundaries, bands),
            heading_space: copy!(heading_space, columns.clone()),
            gaps: copy!(gaps, columns),
            callout_excess: copy!(callout_excess, items),
            streams: copy!(streams, rows),
            blanks: self.blanks[open.blanks.0..]
                .iter()
                .map(|b| Padding { pages: b.pages.clone(), reason: b.reason })
                .collect(),
            requested_pages: self.requested_pages,
            fixed: copy!(fixed, from..until),
            parts: copy!(parts, from..until),
            space: floats::Space::default(),
            spills: Default::default(),
            rests: Default::default(),
            reads: Default::default(),
        })
    }

    fn extend(&mut self, more: &Self) {
        macro_rules! join {
            ($($map:ident)*) => {
                $(self.$map.extend(more.$map.iter().map(|(k, v)| (k.clone(), v.clone())));)*
            };
        }
        self.slices.extend_from_slice(&more.slices);
        join!(fitted pieces numbers caps asked boundaries heading_space gaps callout_excess streams fixed parts);
        self.blanks.extend(more.blanks.iter().map(|b| Padding { pages: b.pages.clone(), reason: b.reason }));
        self.requested_pages = more.requested_pages;
    }
}
