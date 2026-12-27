//! What a pass has at the start of a page, and the pages between two of
//! them, for a placement that sets only some pages again.
use super::super::super::kept::{Kept, Reuse};
use super::{Column, Live, Seats, Sheet, Space};

/// What goes on over the start of a page where no object waits.
#[derive(Clone, PartialEq)]
pub(in crate::layout::flow) struct Carried {
    /// No page was open before.
    first: bool,
    /// The page is open, and it opens a run of text.
    open: Option<bool>,
    titled: bool,
    unread: Option<(u32, usize, usize)>,
    passing: bool,
    broken: bool,
    until: u32,
    asked: usize,
    started: usize,
    turn: usize,
    headed: Vec<usize>,
}

impl Carried {
    /// Entries of the queue that had their turn.
    pub fn asked(&self) -> usize {
        self.asked
    }
}

/// The objects of the pages between two starts, page by page.
pub(in crate::layout::flow) struct Pages {
    closed: Vec<Space>,
    last: Box<Sheet>,
}

impl Seats<'_> {
    /// Whether a page that starts at an item can be told apart from those
    /// before it.
    fn parts(&self, item: usize) -> bool {
        // The end of a chapter looks again at all the notes it called.
        let chapters = &self.notes.chapters;
        let first = chapters.partition_point(|&c| c <= item).checked_sub(1).map_or(0, |i| chapters[i]);
        let noted = self.notes.gated(first..item).is_empty();
        noted && !self.alongside && !self.side
    }

    pub fn reuse<'k>(&self, kept: &'k mut Kept) -> Reuse<'k> {
        kept.begin(self.regular, |item| self.entry_of(item))
    }
}

impl Live {
    /// What goes on from the pages before `page`. None if an object or a
    /// note waits, or the page already holds something.
    pub fn carried(&self, seats: &Seats<'_>, item: usize, page: u32) -> Option<Carried> {
        let s = &self.sheet;
        let until = s.desk.idle().filter(|_| s.waiting.is_empty())?;
        let open = s.page == Some(page) && !s.closed;
        let bare = |c: &Column| (c.head, c.foot, c.used, c.load) == (0., 0., 0., 0.) && !c.held && !c.taken;
        let empty = s.space.placed.is_empty()
            && s.columns.iter().all(bare)
            && (s.band, s.top, s.part) == (0, 0., false)
            && s.cut.is_none()
            && s.height.is_none();
        if self.stuck || !seats.parts(item) || s.page.is_some_and(|p| p >= page) && !(open && empty) {
            return None;
        }
        Some(Carried {
            first: s.page.is_none(),
            open: open.then(|| s.space.opened.contains(&page)),
            titled: s.titled == Some(page),
            unread: s.unread,
            passing: s.passing,
            broken: s.broken,
            until,
            asked: s.asked,
            started: s.started,
            turn: s.turn,
            headed: s.headed.iter().copied().filter(|&e| e >= s.asked).collect(),
        })
    }

    /// Keep the pages that end from here on.
    pub fn log(&mut self) {
        self.log = Some(vec![]);
    }

    /// The pages since the text started `page`.
    pub fn pages(&mut self, page: u32) -> Pages {
        let log = self.log.take().unwrap_or_default();
        let closed = log.into_iter().filter(|(at, _)| *at >= page).map(|(_, space)| space).collect();
        Pages { closed, last: Box::new(self.sheet.clone()) }
    }

    /// Go on after pages that another placement set, from `page` on.
    pub fn resume(&mut self, pages: &Pages, page: u32) {
        if !self.sheet.closed && self.sheet.page.is_some_and(|p| p < page) {
            self.done.absorb(std::mem::take(&mut self.sheet.space));
        }
        pages.closed.iter().for_each(|space| self.done.absorb(space.clone()));
        self.sheet = (*pages.last).clone();
        self.entry = None;
    }
}
