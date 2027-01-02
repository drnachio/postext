//! One forward pass of the objects that leave the text. An object asks for
//! room when the line that names it is placed, in the columns the text has
//! not reached, and the text that follows works around it. Nothing placed
//! before that line ever moves.
//!
//! The state of the open page is small and can be copied, so a trial of a
//! shorter closing band starts from a copy and seats the same objects again.
mod across;
mod beside;
mod desk;
mod heads;
mod holes;
mod kept;
mod rows;

use super::super::{FIT_EPS, FlowCursor, stretch};
use super::{
    Band, Content, FloatPosition, Floats, Geometry, Item, Pending, Slice, Space, at_foot, foot_of, gaps, notes, pins,
    side,
};
use super::{asks::Pin, pads};
use crate::layout::objects::{
    Frame,
    divide::{Excess, Search, across},
};
use postext_layout::paginate::{ColumnPart, HeadingRewind};
use std::{borrow::Cow, collections::BTreeMap, sync::Arc};

/// Lines of text that a column with one object keeps from a second one.
pub(super) const LEAST_TEXT: f64 = 3.;
/// Pages that a full-page plate waits for one it can have to itself.
const PATIENCE: u8 = 3;

/// What stays the same during a pass.
pub(in crate::layout::flow) use beside::{Insets, runs};
pub(in crate::layout::flow) use desk::Lines;
pub(in crate::layout::flow) use holes::Holes;
pub(in crate::layout::flow) use kept::{Carried, Pages};

pub(in crate::layout::flow) struct Seats<'a> {
    queue: &'a [Pending],
    /// The objects, numbered after the `regular` items of the text.
    objects: &'a [Item],
    regular: usize,
    slots: &'a super::widths::Slots,
    notes: &'a notes::Notes,
    /// Fastened boxes and side columns, settled between passes.
    base: &'a Space,
    active: bool,
    columns: usize,
    height: f64,
    grid: f64,
    origin: f64,
    /// Page-wide objects differ from column ones.
    banded: bool,
    side: bool,
    under_opener: bool,
    /// The page that a title opens takes no object.
    spares_openers: bool,
    hug: bool,
    endnotes_at_foot: bool,
    /// Lines run beside some object.
    alongside: bool,
    holes: Option<&'a Holes>,
    pub stays: Option<&'a super::stays::Stays>,
    pub changes: Option<&'a crate::layout::flow::numbering::Changes>,
    /// Floats that head a page, by it, with their entry and column.
    heads: Vec<(u32, usize, usize)>,
    /// The entry of each object, numbered as `objects`.
    entries: &'a [u32],
    /// The slices of `base` by their page, where notes ask for them.
    fixed: Vec<(usize, usize)>,
    /// The numbered figures of the side column, and the page of each.
    asides: Vec<(&'a str, side::Order, u32)>,
    share: f64,
    levers: &'a stretch::Levers,
    row: bool,
    pull: bool,
    /// Measure of each column.
    widths: Vec<f64>,
    mirrored: bool,
}

static NOTHING: std::sync::LazyLock<Space> = std::sync::LazyLock::new(Space::default);

impl<'a> Seats<'a> {
    /// Text without floating objects.
    pub fn none(plan: &Geometry<'a>) -> Self {
        static EVEN: super::widths::Slots = super::widths::Slots::new();
        static SILENT: notes::Notes = notes::Notes::none();
        Self::over(plan, (&[], &SILENT), &[], (0, &EVEN), &NOTHING, false)
    }

    pub(super) fn new(plan: &Geometry<'a>, floats: &'a Floats, objects: &'a [Item], base: &'a Space) -> Self {
        let seats = Self::over(
            plan,
            (&floats.queue, &floats.notes),
            objects,
            (floats.regular, &floats.slots),
            base,
            floats.alongside,
        );
        let mut heads = floats.heads.set.iter().map(|(&e, &(page, column))| (page, e, column)).collect::<Vec<_>>();
        heads.sort_unstable();
        let mut fixed = vec![];
        if !floats.notes.is_empty() {
            fixed.extend(base.placed.iter().enumerate().map(|(i, s)| (s.page, i)));
            fixed.sort_unstable();
        }
        let mut asides = vec![];
        if seats.side && floats.asides.iter().any(|a| a.kind.is_some()) {
            let pages: BTreeMap<_, _> = base.placed.iter().rev().map(|s| (s.item, s.page as u32)).collect();
            let own = |a: &'a side::Aside| Some((a.kind.as_deref()?, a.order(), *pages.get(&a.item)?));
            asides.extend(floats.asides.iter().filter_map(own));
        }
        Self {
            holes: floats.holes.as_ref(),
            asides,
            stays: Some(&floats.stays),
            changes: Some(&floats.changes),
            heads,
            entries: &floats.entries,
            fixed,
            share: floats.share,
            row: floats.row,
            pull: floats.pulls,
            ..seats
        }
    }

    fn over(
        plan: &Geometry<'a>,
        (queue, notes): (&'a [Pending], &'a notes::Notes),
        objects: &'a [Item],
        (regular, slots): (usize, &'a super::widths::Slots),
        base: &'a Space,
        alongside: bool,
    ) -> Self {
        let style = &plan.styles.page;
        let layout = &plan.styles.settings["layout"];
        let content = style.content_area(0);
        let active = alongside || !queue.is_empty() || !base.bands.is_empty() || !notes.is_empty();
        let frames = if active { style.frames(0, plan.styles.body.rtl) } else { vec![] };
        Self {
            queue,
            objects,
            regular,
            slots,
            notes,
            base,
            active,
            columns: frames.len(),
            height: style.writing.depth(content),
            grid: plan.styles.body.text.leading,
            origin: if active { style.page_to_flow(style.trim()).bounds(content).y } else { 0. },
            banded: style.banded(),
            side: style.has_float_side(),
            under_opener: frames.len() > 1 && layout["floatsUnderOpener"] != false,
            spares_openers: layout["openerFloats"] == "avoid",
            holes: None,
            stays: None,
            changes: None,
            heads: vec![],
            entries: &[],
            fixed: vec![],
            asides: vec![],
            share: 1.,
            levers: plan.levers,
            row: false,
            pull: false,
            alongside,
            widths: frames.iter().map(|f| style.writing.measure(*f)).collect(),
            mirrored: style.mirrored_flow,
            hug: layout["hugClosingFloats"] != false && !style.writing.vertical() && !style.has_float_side(),
            endnotes_at_foot: plan.styles.settings["footnotes"]["chapterEndAlign"] != "text",
        }
    }

    /// The entry of the queue that sets an object.
    fn entry_of(&self, item: usize) -> Option<usize> {
        let entry = *self.entries.get(item.checked_sub(self.regular)?)?;
        (entry != super::NO_ENTRY).then_some(entry as usize)
    }

    /// The entries that head a page, with their columns.
    fn heads_of(&self, page: u32) -> &[(u32, usize, usize)] {
        let start = self.heads.partition_point(|h| h.0 < page);
        &self.heads[start..start + self.heads[start..].partition_point(|h| h.0 == page)]
    }

    /// What the base sets on a page, in its order.
    fn fixed_on(&self, page: usize) -> impl Iterator<Item = &'a Slice> + '_ {
        let start = self.fixed.partition_point(|f| f.0 < page);
        self.fixed[start..].iter().take_while(move |f| f.0 == page).map(|f| &self.base.placed[f.1])
    }

    fn object(&self, entry: usize) -> &'a Item {
        &self.objects[self.queue[entry].item - self.regular]
    }

    /// An object of `items` finds room on an empty page under text that takes
    /// `depth` of it.
    pub fn shares_page(&self, items: std::ops::Range<usize>, depth: f64) -> bool {
        self.queue.iter().enumerate().any(|(entry, p)| {
            let after = if p.before { p.anchor.checked_sub(1) } else { Some(p.anchor) };
            after.is_some_and(|i| items.contains(&i)) && {
                let item = self.object(entry);
                let y = foot_of(item, self.height, item.height(), self.grid, self.origin);
                y - gaps(item, self.grid).0 >= depth - 0.01
            }
        })
    }

    fn is_note(&self, item: usize) -> bool {
        item.checked_sub(self.regular)
            .and_then(|i| self.objects.get(i))
            .is_some_and(|i| matches!(i.role, crate::vdt::Role::Note(_)))
    }

    /// The columns the object covers, and whether they are the whole page.
    fn across(&self, item: &Item) -> (usize, bool) {
        let n = item.floats().map_or(1, |(_, n)| n).min(self.columns);
        let whole = (item.style.span || n > 1 && n == self.columns) && self.banded;
        (if whole { self.columns } else { n }, whole)
    }

    /// Whether anything on the pages shortens their columns.
    pub fn active(&self) -> bool {
        self.active
    }
    /// Whether a die cuts holes in some page.
    pub fn pierced(&self) -> bool {
        self.holes.is_some()
    }
    pub fn grid(&self) -> f64 {
        self.grid
    }

    /// The deepest foot that fastened boxes take on a page.
    pub fn foot(&self, page: u32) -> f64 {
        (0..self.columns as u32).map(|c| self.base.slot(page, c).foot).fold(0., f64::max)
    }

    /// The consumed foot of the side column of a band.
    pub fn side_foot(&self, page: u32, band: usize) -> Option<f64> {
        self.base.side_foot(page, band)
    }
}

/// A sheet of its own: a quarter turn, or a plate.
fn whole_sheet(item: &Item) -> bool {
    matches!(&item.content, Content::Display(d) if matches!(d.frame, Some(Frame::Turn { .. } | Frame::Plate(_))))
}

fn shrink(item: &Item) -> Option<crate::layout::objects::Shrink> {
    if let Content::Display(d) = &item.content { d.picture_fit.as_ref()?.shrink() } else { None }
}

/// The rows of a table that run across the page need more than its width.
fn too_wide(item: &Item) -> bool {
    across(item).is_some_and(|(height, extent)| height > extent + 0.01)
}

fn plate(item: &Item) -> bool {
    matches!(&item.content, Content::Display(d) if matches!(d.frame, Some(Frame::Plate(_))))
}

#[derive(Clone)]
struct Waiting {
    entry: usize,
    /// The rows of a table that found no room yet.
    rest: Option<Rest>,
    /// The line that names it is placed.
    free: bool,
    /// The page of that line.
    page: u32,
    /// Fresh pages it let go by, and the last of them.
    passed: (u8, u32),
    /// The page and the edge it waits for.
    pin: Option<Pin>,
}

#[derive(Clone)]
struct Rest {
    item: Arc<Item>,
    start: usize,
    /// The page and the last column of the part before.
    after: (u32, usize),
}

impl Waiting {
    fn item<'b>(&'b self, seats: &Seats<'b>) -> &'b Item {
        self.rest.as_ref().map_or_else(|| seats.object(self.entry), |rest| &rest.item)
    }

    /// The same at the width of the column that `slot` offers, with the
    /// white it has on that page.
    fn at<'b>(&'b self, seats: &Seats<'b>, slot: Slot, page: Option<u32>) -> Cow<'b, Item> {
        let item = self.sized(seats, slot);
        let pad = seats.levers.pads.get(&seats.queue[self.entry].item).filter(|_| self.rest.is_none());
        pad.and_then(|pad| pad.set(&item, page)).map_or(item, Cow::Owned)
    }

    fn sized<'b>(&'b self, seats: &Seats<'b>, slot: Slot) -> Cow<'b, Item> {
        let Some(slots) = seats.slots.get(&seats.queue[self.entry].item) else {
            return Cow::Borrowed(self.item(seats));
        };
        let item: &Item = &slots[slot.from];
        match &self.rest {
            Some(rest) => {
                let table = item.divided().expect("the rest of a table");
                Cow::Owned(table.rest(item, rest.start))
            }
            None => Cow::Borrowed(item),
        }
    }

    /// The column of a page where a part of the same table stands already.
    fn after(&self, page: u32) -> Option<usize> {
        self.rest.as_ref().filter(|r| r.after.0 == page).map(|r| r.after.1)
    }
}

/// An object as its place needs it.
enum Shown {
    Whole,
    Smaller(Arc<Item>),
    /// The rows from the first number to the second of a table, and those
    /// that are left for another place.
    Part {
        item: Arc<Item>,
        rows: std::ops::Range<usize>,
        rest: Option<Arc<Item>>,
    },
}

impl Shown {
    fn item<'a>(&'a self, measured: &'a Item) -> &'a Item {
        match self {
            Self::Whole => measured,
            Self::Smaller(item) | Self::Part { item, .. } => item,
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Column {
    head: f64,
    foot: f64,
    /// Depth of the text, from the end of `head`.
    used: f64,
    /// The same before the headings that close the column.
    before_headings: f64,
    /// The first of those headings.
    first_heading: usize,
    /// The last block that it holds is a box.
    boxed: bool,
    /// The last block will move down to the foot when the page is built.
    ends_in_note: bool,
    /// Depth that floating objects took of the column on this page.
    load: f64,
    /// An object stands in the column, in this band or in another.
    held: bool,
    /// A plate has the page to itself.
    taken: bool,
    /// Depth of the notes in `foot`, and the place of the last group of
    /// them.
    notes: f64,
    noted: Option<(f64, f64)>,
    /// Nothing but notes and fastened boxes stands at the foot.
    direct: bool,
}

/// The open page, and what still waits for a place.
#[derive(Clone, Default)]
struct Sheet {
    page: Option<u32>,
    /// That page is finished, and what it holds is with the other ones.
    closed: bool,
    band: usize,
    /// Where the band starts, from the head of the page.
    top: f64,
    /// Where the band is cut, from the head of the page.
    cut: Option<f64>,
    /// The band ends over a page-wide box.
    under_box: bool,
    columns: Vec<Column>,
    /// The band holds nothing but the page-wide heading that opened it.
    opener: bool,
    /// A part opens here. Nothing floats on such a page.
    part: bool,
    /// The last page that a title opened, when such pages take no object.
    titled: Option<u32>,
    /// The depth of a composed page, where it is not that of the others.
    height: Option<f64>,
    desk: desk::Desk,
    /// A floated box stands on the page.
    boxed: bool,
    stacks: Vec<Stack>,
    /// Everything at the foot of each column of the band: the entry, its
    /// place among those of the page, and whether it has the column alone.
    feet: Vec<Vec<(usize, usize, bool)>>,
    /// Objects that lines run beside, or may.
    beside: Vec<beside::Beside>,
    /// The page, band and column where only boxes that lines may run beside
    /// stand yet. The next block is the first one of its column.
    unread: Option<(u32, usize, usize)>,
    /// The next block goes on under what the text ran beside.
    passing: bool,
    /// The dies of the runs that can still go through the open page.
    dies: Vec<holes::Placed>,
    /// The page and band whose holes are among the objects above, with the
    /// depth of that band.
    pierced: Option<(usize, usize, f64)>,
    space: Space,
    waiting: Vec<Waiting>,
    /// Entries of the queue that already asked.
    asked: usize,
    /// Those set at the head of the page that names them before they asked.
    headed: Vec<usize>,
    /// The author ended the page.
    broken: bool,
    /// Items before this one had their turn.
    started: usize,
    /// The item at which the open page is offered.
    turn: usize,
    /// The item, the column and the depth of its text when this turn began.
    began: (usize, usize, f64),
}

/// Objects at the foot of the same columns, in the order they came. The last
/// one stands lowest, as they are read.
#[derive(Clone)]
struct Stack {
    from: usize,
    to: usize,
    /// It covers the side column too.
    beside: bool,
    /// Where each column ended before the first of them.
    feet: Vec<f64>,
    /// Entries of the queue, and their places among those of the page.
    entries: Vec<(usize, usize)>,
}

#[derive(Clone, Copy)]
struct Slot {
    from: usize,
    to: usize,
    top: bool,
    whole: bool,
}

impl Slot {
    fn has(&self, column: usize) -> bool {
        (self.from..self.to).contains(&column)
    }
}

/// Where an object would stand, and the foot it leaves or the head it takes.
#[derive(Clone, Copy)]
struct Seat {
    y: f64,
    need: f64,
    /// Where the text above a foot object must end.
    edge: f64,
}

/// A block that opened a page and does not break, with its depth.
type Hold = Option<f64>;

impl Sheet {
    /// Where the text of a column ends on the page. A box ends at the cut of
    /// its band, though the space below it goes on to a grid line.
    fn bottom(&self, column: usize) -> f64 {
        let c = &self.columns[column];
        let head = self.top + c.head;
        let cut = self.cut.filter(|_| c.boxed);
        head + cut.map_or(c.used, |cut| c.used.min((cut - head).max(0.)))
    }

    /// Keep the band of a column where the text of the page reads it.
    /// `before` is the foot it had.
    fn record(&mut self, page: u32, c: usize, before: f64) {
        let column = &self.columns[c];
        let key = (page, c as u32);
        let own = Band { head: column.head, foot: column.foot, direct: column.direct, notes: column.notes };
        if self.band == 0 {
            self.space.bands.insert(key, own);
        } else {
            let earlier = self.space.slot(page, c as u32);
            self.space.local.entry((page, 0, c as u32)).or_insert(earlier);
            let local = self.space.local.entry((page, self.band, c as u32)).or_default();
            local.head = column.head;
            local.foot += column.foot - before;
            let band = self.space.bands.entry(key).or_default();
            (band.foot, band.direct, band.notes) = (own.foot, own.direct, own.notes);
        }
    }

    /// An object at its foot shortens a column.
    fn end_at(&mut self, page: u32, c: usize, foot: f64) {
        let column = &mut self.columns[c];
        let before = std::mem::replace(&mut column.foot, foot);
        column.load += (foot - before).max(0.);
        // Objects set again from their first foot take the place of notes.
        column.notes = (column.notes - (before - foot).max(0.)).max(0.);
        column.direct = false;
        let last = self.started.saturating_sub(1);
        self.space.foot_changes.entry((page, c as u32)).or_default().push((last, before));
        self.record(page, c, before);
    }

    /// An object as the page shows it.
    fn shown<'b>(&'b self, seats: &Seats<'b>, entry: usize, placed: usize) -> &'b Item {
        let key = self.space.placed[placed].key();
        let shown = self.space.parts.get(&key).or_else(|| self.space.sized.get(&key.0));
        shown.map_or(seats.object(entry), |i| i)
    }

    /// The object placed last joins the others at the foot of its columns,
    /// under them. The columns keep the room above the first.
    fn stack(&mut self, seats: &Seats<'_>, entry: usize, slot: Slot, feet: Vec<f64>, plain: bool) {
        let newest = (entry, self.space.placed.len() - 1);
        let beside = slot.whole && seats.side;
        let own = |k: &Stack| (k.from, k.to, k.beside) == (slot.from, slot.to, beside);
        let same = self.stacks.iter().position(own).filter(|_| plain);
        let Some(at) = same else {
            self.stacks.retain(|k| k.to <= slot.from || slot.to <= k.from);
            if plain {
                self.stacks.push(Stack { from: slot.from, to: slot.to, beside, feet, entries: vec![newest] });
            }
            return;
        };
        let stack = &mut self.stacks[at];
        stack.entries.push(newest);
        let stack = &self.stacks[at];
        let mut floor = stack.feet.iter().copied().fold(f64::INFINITY, f64::min);
        let mut places = vec![];
        for &(entry, placed) in stack.entries.iter().rev() {
            let item = self.shown(seats, entry, placed);
            let y = foot_of(item, floor, item.height(), seats.grid, seats.origin);
            floor = y - gaps(item, seats.grid).0;
            places.push((placed, y));
        }
        // In its new order the stack must leave the text its place.
        let covers = |c: &Column| floor < self.top + c.head + c.used - 0.01;
        if self.columns[slot.from..slot.to].iter().any(covers) {
            self.stacks.remove(at);
            return;
        }
        for (placed, y) in places {
            self.space.placed[placed].y = y;
        }
        let page = self.page.expect("an open page");
        if beside {
            self.space.beside.entry(page).or_default().foot = seats.height - floor;
        }
        for c in slot.from..slot.to {
            if (self.columns[c].foot - (seats.height - floor)).abs() > 0.001 {
                self.end_at(page, c, seats.height - floor);
            }
        }
    }
}

/// What a band looks like after a trial cut.
#[derive(Default)]
pub(in crate::layout::flow) struct Outcome {
    /// Heads taken from each column.
    pub heads: Vec<f64>,
    /// Where notes and objects end each column.
    pub floors: Vec<f64>,
    /// The cut sent away an object that this page had, or brought text
    /// beside one.
    pub displaced: bool,
}

/// The state of a pass.
#[derive(Default)]
pub(in crate::layout::flow) struct Live {
    sheet: Sheet,
    /// The finished pages.
    done: Space,
    /// The finished pages one by one, where another placement can use them.
    log: Option<Vec<(u32, Space)>>,
    /// The state before the open page received anything.
    entry: Option<Box<Sheet>>,
    /// A whole page is too short for the rule and one line of a note.
    pub stuck: bool,
}

/// A place to return to before another trial, with the page as it was when the
/// text came to it if a later one was opened since.
pub(in crate::layout::flow) struct Mark(Option<Box<Sheet>>, Option<Option<Box<Sheet>>>);

impl Live {
    pub fn mark(&self, seats: &Seats<'_>) -> Mark {
        Mark(seats.active.then(|| Box::new(self.sheet.clone())), None)
    }

    /// The same on a page that the text can leave before it goes back there.
    pub fn mark_page(&self, seats: &Seats<'_>) -> Mark {
        Mark(seats.active.then(|| Box::new(self.sheet.clone())), Some(self.entry.clone()))
    }

    pub fn back(&mut self, mark: &Mark) {
        if let Some(sheet) = &mark.0 {
            self.restore((**sheet).clone());
        }
        if let Some(entry) = &mark.1 {
            self.entry.clone_from(entry);
        }
    }

    /// Forget the open page, which the text is about to enter again.
    pub fn reopen(&mut self) {
        if let Some(sheet) = self.entry.take() {
            // The page before it is finished, and stays so.
            self.cut_from(sheet.page.map_or(0, |p| p + 1));
            self.sheet = *sheet;
        }
    }

    fn restore(&mut self, sheet: Sheet) {
        self.cut_from(sheet.page.map_or(0, |p| p + u32::from(sheet.closed)));
        self.sheet = sheet;
    }

    fn cut_from(&mut self, page: u32) {
        self.done.cut_from(page);
        if let Some(log) = &mut self.log {
            while log.pop_if(|(at, _)| *at >= page).is_some() {}
        }
    }

    /// Where the space of a page is recorded.
    pub fn space(&self, page: u32) -> &Space {
        if self.sheet.page == Some(page) && !self.sheet.closed { &self.sheet.space } else { &self.done }
    }

    pub fn occupied(&self, page: u32) -> bool {
        self.sheet.page == Some(page) && !self.sheet.space.placed.is_empty()
    }

    /// The text entered this page before.
    pub fn is_open(&self, page: u32) -> bool {
        self.sheet.page.is_some_and(|p| p >= page)
    }

    pub fn waiting(&self) -> bool {
        !self.sheet.waiting.is_empty()
    }

    /// An object stands in the open band.
    pub fn crowded(&self) -> bool {
        self.sheet.columns.iter().any(|c| c.load > 0.)
    }

    /// Item `index` names the object at the head of a column.
    pub fn head_named_by(&self, seats: &Seats<'_>, column: usize, index: usize) -> bool {
        let entry = |s: &Slice| seats.entry_of(s.item).map(|e| &seats.queue[e]);
        let named = |s: &Slice| entry(s).is_some_and(|e| e.cited() && e.gate == index);
        self.sheet.space.placed.iter().any(|s| s.column == column && named(s))
    }

    /// Whether an object stands at the head of a column.
    pub fn headed(&self, column: u32) -> bool {
        self.sheet.columns.get(column as usize).is_some_and(|c| c.head > 0.)
    }

    /// The deepest head over a column that the text did not reach.
    pub fn bare_head(&self) -> f64 {
        self.sheet.columns.iter().filter(|c| c.used <= 0. && c.load > 0.).map(|c| c.head).fold(0., f64::max)
    }

    pub fn finish_pass(mut self, seats: &Seats<'_>) -> Space {
        self.leave_beside(None);
        let last = std::mem::take(&mut self.sheet.space);
        self.done.absorb(last);
        for (key, band) in &seats.base.bands {
            self.done.bands.entry(*key).or_insert(*band);
        }
        self.done
    }

    /// The text goes on in another band of the page.
    pub fn enter(&mut self, seats: &Seats<'_>, page: u32, band: usize, top: f64, opener: bool) {
        if !seats.active || self.sheet.page != Some(page) || (self.sheet.band, self.sheet.top) == (band, top) {
            return;
        }
        let s = &mut self.sheet;
        s.top = top;
        if s.band != band {
            s.band = band;
            s.cut = None;
            s.stacks.clear();
            s.feet.iter_mut().for_each(Vec::clear);
            s.beside.clear();
        }
        s.opener = opener && band > 0;
        for (c, column) in s.columns.iter_mut().enumerate() {
            let now = s.space.group(page, band).band(page, c as u32);
            *column = Column {
                head: now.head,
                foot: now.foot,
                used: 0.,
                before_headings: -1.,
                boxed: false,
                load: 0.,
                ..*column
            };
        }
    }

    pub fn cut_at(&mut self, cut: Option<f64>, under_box: bool) {
        self.sheet.cut = cut;
        self.sheet.under_box = under_box && cut.is_some();
    }

    /// Depth left to a column of the open band by everything but its text.
    fn room(&self, seats: &Seats<'_>, column: usize) -> f64 {
        let s = &self.sheet;
        let c = &s.columns[column];
        let free = s.height.unwrap_or(seats.height) - c.foot - s.top - c.head;
        let free = s.cut.map_or(free, |cut| free.min(cut - s.top - c.head));
        if c.taken { 0. } else { free }
    }

    fn free(&self, seats: &Seats<'_>, column: usize) -> f64 {
        (self.room(seats, column) - self.sheet.columns[column].used).max(0.)
    }

    /// The depth of the frame that receives the text.
    pub fn depth(&self, seats: &Seats<'_>, column: u32, wide: bool) -> f64 {
        if self.sheet.part {
            // Nothing but notes takes room from the text of a part.
            let c = &self.sheet.columns[0];
            if seats.notes.is_empty() { f64::INFINITY } else { seats.height - c.foot - self.sheet.top - c.head }
        } else if wide {
            (0..seats.columns).map(|c| self.room(seats, c)).fold(f64::INFINITY, f64::min)
        } else {
            self.room(seats, column as usize)
        }
    }

    /// Record how far the text goes in its column.
    pub fn follow(&mut self, cursor: &FlowCursor) {
        if let Some(c) = self.sheet.columns.get_mut(cursor.col_index as usize) {
            c.used = if cursor.blocks_in_col > 0 && !self.sheet.opener { cursor.used_height.max(0.) } else { 0. };
            if cursor.trailing_headings == 0 {
                // A box can stand under those that the column had.
                c.before_headings = -1.;
            }
        }
    }

    /// The text enters a page. What waits takes its room first.
    pub fn open(&mut self, seats: &Seats<'_>, page: u32, part: bool, hold: Hold) {
        if !seats.active || self.sheet.page.is_some_and(|p| p >= page) {
            return;
        }
        self.leave_notes(seats);
        self.leave_beside(None);
        let first = self.sheet.page.is_none();
        let closed = std::mem::take(&mut self.sheet.space);
        if let Some((log, page)) = self.log.as_mut().zip(self.sheet.page).filter(|_| !self.sheet.closed) {
            log.push((page, closed.clone()));
        }
        self.done.absorb(closed);
        self.sheet.closed = true;
        // Those that had their turn are not asked again.
        let asked = self.sheet.asked;
        self.sheet.headed.retain(|&entry| entry >= asked);
        self.entry = Some(Box::new(self.sheet.clone()));
        let s = &mut self.sheet;
        s.page = Some(page);
        s.closed = false;
        (s.band, s.top, s.cut, s.under_box, s.opener, s.boxed) = (0, 0., None, false, false, false);
        s.part = part;
        s.height = None;
        s.columns.clear();
        s.stacks.clear();
        s.feet = vec![vec![]; seats.columns];
        s.beside.clear();
        for c in 0..seats.columns as u32 {
            let band = seats.base.slot(page, c);
            if band != Band::default() {
                s.space.bands.insert((page, c), band);
            }
            s.columns.push(Column {
                head: band.head,
                foot: band.foot,
                direct: band.direct,
                load: band.head,
                before_headings: -1.,
                boxed: false,
                ..Column::default()
            });
        }
        if std::mem::take(&mut s.broken) || first {
            s.space.opened.insert(page);
        }
        if !part && !(first && self.sheet.waiting.is_empty()) {
            self.fill(seats, hold);
        }
        if seats.notes.is_empty() {
            return;
        }
        for slice in seats.fixed_on(page as usize) {
            self.call(seats, seats.notes.held(slice.item), None);
        }
        if !part {
            self.go_on(seats, 0);
        }
    }

    /// A part takes `page`, which may already be open and empty.
    pub fn divide(&mut self, seats: &Seats<'_>, page: u32) {
        self.open(seats, page, true, None);
        self.sheet.part |= self.sheet.page == Some(page);
    }

    /// A title is about to open `page`.
    pub fn titled(&mut self, seats: &Seats<'_>, page: u32) {
        if seats.spares_openers {
            self.sheet.titled = Some(page);
        }
    }

    fn spared(&self) -> bool {
        self.sheet.titled.is_some() && self.sheet.titled == self.sheet.page
    }

    /// A break that found the page empty offers it as a new one.
    pub fn refill(&mut self, seats: &Seats<'_>) {
        if seats.active && !self.sheet.part && self.sheet.page.is_some() {
            self.fill(seats, None);
        }
    }

    /// The turn of item `index`: what stands before it asks for room, then
    /// everything that may stand on the page is offered it.
    pub fn start(&mut self, seats: &Seats<'_>, index: usize, next: Option<&Item>, cursor: &mut FlowCursor) {
        if !seats.active || index < self.sheet.started {
            return;
        }
        self.follow(cursor);
        (self.sheet.started, self.sheet.turn) = (index + 1, index);
        let beside = |&n: &usize| seats.notes.list[n].site == notes::Site::Beside;
        self.call(seats, seats.notes.called(index..index + 1).filter(beside), None);
        // A box that stays in the text of this column, but not in that of the
        // next one, takes the titles over it there before it floats.
        let at = (cursor.page_index, cursor.col_index);
        let titled = cursor.trailing_headings > 0;
        let leaves =
            |e: &Pending| titled && seats.stays.is_some_and(|s| s.leaves(&seats.objects[e.item - seats.regular], at));
        self.ask(seats, |e| !e.cited() && e.anchor + usize::from(!e.before) <= index && !leaves(e));
        self.release(|e| e.gate < index, seats);
        self.offer(seats, next, false, cursor);
        self.ask(seats, |e| e.anchor <= index && e.cited());
        // One that another object kept back has passed its citation.
        self.release(|e| e.gate < index, seats);
        // A title across the page closes no run of titles that goes on with
        // the text once an object stands under it at the head of its column.
        let (s, page) = (&self.sheet, cursor.page_index);
        let alone = s.opener && (cursor.col_index, cursor.blocks_in_col, cursor.trailing_headings) == (0, 1, 1);
        if alone && s.space.group(page, s.band).top(page, 0) > 0. {
            cursor.trailing_headings = 0;
        }
    }

    /// Objects of the section before wait for the first page of this one.
    pub fn bring(&mut self, seats: &Seats<'_>) {
        self.ask(seats, |e| e.before && e.anchor == 0);
        self.release(|_| true, seats);
    }

    /// Queue the next entries for as long as `now` accepts them.
    fn ask(&mut self, seats: &Seats<'_>, now: impl Fn(&Pending) -> bool) {
        let s = &mut self.sheet;
        while let Some(e) = seats.queue.get(s.asked).filter(|e| now(e)) {
            if pins::pinned(seats.object(s.asked)) || s.headed.contains(&s.asked) {
                s.asked += 1;
                continue;
            }
            let page = s.page.unwrap_or(0);
            s.waiting.push(Waiting {
                entry: s.asked,
                rest: None,
                free: !e.cited(),
                page,
                passed: (0, u32::MAX),
                pin: e.ask.pin,
            });
            s.asked += 1;
        }
    }

    fn release(&mut self, now: impl Fn(&Pending) -> bool, seats: &Seats<'_>) {
        let page = self.sheet.page.unwrap_or(0);
        for w in self.sheet.waiting.iter_mut().filter(|w| !w.free && now(&seats.queue[w.entry])) {
            (w.free, w.page) = (true, page);
        }
    }

    /// Part of the text stands in its column.
    #[allow(clippy::too_many_arguments)]
    pub fn placed(
        &mut self,
        seats: &Seats<'_>,
        index: usize,
        item: &Item,
        part: ColumnPart,
        skip: usize,
        wide: bool,
        lines: Lines<'_, '_>,
    ) {
        if !seats.active {
            return;
        }
        let s = &mut self.sheet;
        s.opener &= wide;
        if let Some(c) = s.columns.get_mut(part.column as usize).filter(|_| !wide) {
            if matches!(item.role, crate::vdt::Role::Heading(_)) {
                if c.before_headings < 0. {
                    (c.before_headings, c.first_heading) = (c.used, index);
                }
            } else {
                c.before_headings = -1.;
            }
            c.used = part.used;
            c.boxed = matches!(item.content, Content::Inset(_));
            c.ends_in_note = seats.endnotes_at_foot && matches!(item.role, crate::vdt::Role::Note(_));
        }
        s.unread = None;
        if item.wrap().is_some() && !wide {
            self.stands(seats, item, part.column as usize, (part.top, part.used));
        }
        let end = part.lines.1 as usize + skip;
        self.cite(seats, (index, item), part, end, wide, lines);
        if self.sheet.waiting.iter().all(|w| w.free) {
            return;
        }
        // The lines as they stand, broken for the columns they are in.
        let next = match &item.content {
            Content::Text { .. } => {
                let line = lines(index).and_then(|p| p.lines.get(end));
                line.map_or(Some(0), |line| Some(line.source.start))
            }
            _ => None,
        };
        self.release(
            |e| e.gate == index && (part.last || e.offset.is_some_and(|at| next.is_none_or(|start| start > at))),
            seats,
        );
    }

    /// Part of a box that breaks stands in its column.
    pub fn boxed(
        &mut self,
        seats: &Seats<'_>,
        (item, index): (&Item, usize),
        span: crate::layout::inset::Span,
        column: Option<(usize, f64)>,
        last: bool,
    ) {
        if !seats.active {
            return;
        }
        self.sheet.opener = false;
        self.sheet.unread = None;
        if let Some((c, used)) = column {
            (self.sheet.columns[c].used, self.sheet.columns[c].boxed) = (used, true);
        }
        self.call(seats, seats.notes.in_rows(item, index, Some(span)), column.map(|c| c.0));
        if last {
            self.release(|e| e.gate == index, seats);
        } else if self.sheet.waiting.iter().any(|w| !w.free && seats.queue[w.entry].gate == index) {
            // A block of the box that ends here lets go what it names.
            let mut ended = vec![];
            notes::passages(item, Some(span), &mut |id, source| {
                if source.end == usize::MAX {
                    ended.push(id);
                }
            });
            // A floating ::resource has a source position but no rows of
            // its own. In a sequential box the next row also tells which
            // intervening directives have passed. A continued paragraph
            // still owns that row. Parallel streams can advance separately.
            let next = match &item.content {
                Content::Inset(frame) if !span.parallel() && span.end.row < frame.rows() => {
                    Some(frame.opens(span.end.row))
                }
                _ => None,
            };
            self.release(
                |e| {
                    e.gate == index
                        && e.within.is_some_and(|id| ended.contains(&id) || next.is_some_and(|after| id < after))
                },
                seats,
            );
        }
    }

    /// Headings left the foot of a column. They have their turn again where
    /// they go.
    pub fn rewound(&mut self, event: HeadingRewind) {
        if self.sheet.page == Some(event.page)
            && let Some(c) = self.sheet.columns.get_mut(event.column as usize)
        {
            if c.before_headings >= 0. {
                self.sheet.started = self.sheet.started.min(c.first_heading);
            }
            // The spaces above them are still taken from the column.
            c.used = c.before_headings.max(0.) + event.spacing;
            c.boxed = false;
        }
    }

    /// An earlier figure of the same kind goes to the side column of a later
    /// page, or to that of this one, which is only filled after its bands.
    fn after_aside(&self, seats: &Seats<'_>, at: usize, bands: bool) -> bool {
        let entry = &seats.queue[self.sheet.waiting[at].entry];
        let page = self.sheet.page.unwrap_or(0);
        seats.asides.iter().any(|(kind, order, on)| {
            entry.kind.as_deref() == Some(*kind) && *order < entry.order() && (*on > page || bands && *on == page)
        })
    }

    /// An earlier object of the same kind still waits.
    fn held_back(&self, seats: &Seats<'_>, at: usize) -> bool {
        let w = &self.sheet.waiting[at];
        // It waits for the page that its author asked for.
        if w.pin.is_some_and(|pin| self.sheet.page.unwrap_or(0) < w.page + pin.page) {
            return true;
        }
        let kind = &seats.queue[w.entry].kind;
        self.sheet.waiting[..at].iter().any(|w| seats.queue[w.entry].kind == *kind)
    }

    fn seat_in(&self, seats: &Seats<'_>, item: &Item, slot: Slot, on_cut: bool) -> Seat {
        let s = &self.sheet;
        let grid = seats.grid;
        let (above, below) = gaps(item, grid);
        let columns = &s.columns[slot.from..slot.to];
        if slot.top {
            let head = columns.iter().map(|c| c.head).fold(0., f64::max);
            let need = ((item.height() + below - 0.01) / grid).ceil() * grid;
            return Seat { y: s.top + head, need, edge: 0. };
        }
        let foot = |c: &Column| {
            let foot = seats.height - c.foot;
            s.cut.filter(|_| on_cut).map_or(foot, |cut| foot.min(cut))
        };
        let floor = (slot.from..slot.to)
            .map(|c| {
                let edge = seats.height - s.columns[c].foot - s.held_for(seats, item, slot, c);
                edge.min(foot(&s.columns[c]))
            })
            .fold(f64::INFINITY, f64::min);
        let y = foot_of(item, floor, item.height(), grid, seats.origin);
        let edge = y - above;
        Seat { y, need: columns.iter().map(foot).fold(0., f64::max) - edge, edge }
    }

    /// The places of the open page that the text did not reach yet.
    fn slots(
        &self,
        seats: &Seats<'_>,
        (item, after): (&Item, Option<usize>),
        cursor: &FlowCursor,
        any: bool,
    ) -> Vec<Slot> {
        let s = &self.sheet;
        if s.part || s.page.is_none() || self.spared() {
            return vec![];
        }
        let position = item.floats().map_or(FloatPosition::Auto, |(p, _)| p);
        let loose = any && !matches!(item.content, Content::Inset(_));
        let top = loose || position != FloatPosition::Bottom;
        let bottom = loose || position != FloatPosition::Top;
        let (n, whole) = seats.across(item);
        if whole {
            // The rows left of a table do not share a page with the others.
            if after.is_some() {
                return vec![];
            }
            let one = Slot { from: 0, to: seats.columns, top: false, whole };
            return if bottom && !s.under_box { vec![one] } else { vec![] };
        }
        let start = cursor.col_index as usize;
        let head = |c: usize| c > start || cursor.blocks_in_col == 0 || s.opener && c == 0 && seats.under_opener;
        let mut slots = vec![];
        for from in after.map_or(start, |c| start.max(c + 1))..(seats.columns + 1).saturating_sub(n) {
            let slot = Slot { from, to: from + n, top: true, whole };
            let level = s.columns[slot.from..slot.to].iter().all(|c| (c.head - s.columns[from].head).abs() < 0.5);
            if top && level && head(from) {
                slots.push(slot);
            }
            if bottom && !s.under_box {
                slots.push(Slot { top: false, ..slot });
            }
        }
        slots
    }

    fn fits(&self, seats: &Seats<'_>, item: &Item, slot: Slot, seat: &Seat, on_cut: bool) -> bool {
        (slot.from..slot.to).all(|c| {
            let column = &self.sheet.columns[c];
            if let Some(cut) = self.sheet.cut.filter(|_| !slot.top && !on_cut) {
                return seat.edge >= cut - 0.01;
            }
            if !slot.top && !self.clear_of_beside(item, c, seat) {
                return false;
            }
            let free = self.free(seats, c);
            let least = if column.held { LEAST_TEXT * seats.grid } else { 0. };
            seat.need <= free - least + 0.01
                // What remains of a cut column would take one line.
                || slot.top
                    && self.sheet.cut.is_some()
                    && column.used <= 0.
                    && seat.need <= free + 0.01
                    && free - seat.need <= seats.grid + 0.01
        })
    }

    /// The object would leave no column to the box that comes next. A space
    /// that the author wrote between them parts one from the other.
    fn starves(
        &self,
        seats: &Seats<'_>,
        slot: Slot,
        seat: &Seat,
        (next, above): (&Item, f64),
        cursor: &FlowCursor,
    ) -> bool {
        let Content::Inset(frame) = &next.content else { return false };
        if !frame.keep || next.style.span || next.skip > above + 0.01 || frame.pin.is_some() {
            return false;
        }
        let depth = next.height() + cursor.pending_spacing.max(next.style.before);
        let holds = |free: f64| free >= depth - 0.01;
        let columns = cursor.col_index as usize..seats.columns;
        let after = |c: usize| {
            let free = self.free(seats, c);
            if !slot.has(c) {
                free
            } else if slot.top {
                free - seat.need
            } else if self.sheet.cut.is_some() {
                free
            } else {
                free - (seats.height - self.sheet.columns[c].foot - seat.edge)
            }
        };
        columns.clone().any(|c| holds(self.free(seats, c))) && !columns.into_iter().any(|c| holds(after(c)))
    }

    /// Offer the open page to everything that waits.
    fn offer(&mut self, seats: &Seats<'_>, next: Option<&Item>, any: bool, cursor: &mut FlowCursor) {
        // A page-wide box takes the foot of the band. What waits goes over it.
        let over_box = seats.columns > 1
            && next.is_some_and(|i| i.style.span && matches!(&i.content, Content::Inset(f) if f.floating.is_none()));
        self.unpin(false);
        let mut at = 0;
        while at < self.sheet.waiting.len() {
            let w = self.sheet.waiting[at].clone();
            let item = w.item(seats);
            let page = whole_sheet(item) || too_wide(item);
            if !w.free
                || self.held_back(seats, at)
                || self.after_aside(seats, at, false)
                || page
                || over_box && item.style.span
            {
                at += 1;
                continue;
            }
            // The text above it goes down by the space written between them.
            let own = seats.queue[w.entry].above.filter(|(next, _)| *next == self.sheet.turn).map_or(0., |a| a.1);
            let column = cursor.col_index as usize;
            let used = self.sheet.columns.get(column).map_or(0., |c| c.used);
            // What the text spent of it already is in its depth.
            if (self.sheet.began.0, self.sheet.began.1) != (self.sheet.turn, column) {
                self.sheet.began = (self.sheet.turn, column, used);
            }
            let own = (own - (used - self.sheet.began.2).max(0.)).max(0.);
            let above = if cursor.blocks_in_col > 0 { own.min(self.free(seats, column)) } else { 0. };
            self.space_above(column, used + above);
            let mut slots = self.slots(seats, (item, w.after(self.sheet.page.unwrap_or(0))), cursor, any);
            if let Some(pin) = self.pinned(&w) {
                slots.sort_by_key(|s| !self.names(seats, pin, s));
            } else if over_box {
                slots.sort_by_key(|s| !s.top);
            } else if seats.row && !matches!(item.content, Content::Inset(_)) {
                self.row_first(&mut slots, cursor.col_index as usize);
            }
            // Another object written between it and the box parts them too.
            let turn = self.sheet.turn;
            let mut after = seats.queue[w.entry + 1..].iter().take_while(|e| e.precedes(turn));
            let parted = after.any(|e| !e.cited() && e.anchor + usize::from(!e.before) == turn);
            let follows = next.filter(|_| !parted);
            let offered = if seats.pull { slots.clone() } else { vec![] };
            let any_slot = shrink(item).is_some_and(|s| s.any);
            // An object across the page stands under what the side column has.
            let beside = seats.base.limits.get(&(seats.queue[w.entry].item, self.sheet.page.unwrap_or(0)));
            let found = slots.into_iter().find_map(|slot| {
                let limit = beside.copied().filter(|_| slot.whole && !slot.top).unwrap_or(f64::INFINITY);
                let item = &*w.at(seats, slot, self.sheet.page);
                if let Some(item) = self.row_crop(seats, item, slot) {
                    let seat = self.seat_in(seats, &item, slot, over_box);
                    if self.fits(seats, &item, slot, &seat, over_box)
                        && seat.need <= limit + 0.01
                        && !follows.is_some_and(|next| self.starves(seats, slot, &seat, (next, above), cursor))
                        && !self.cuts_caption(seats, &item, slot, seat.y)
                    {
                        return Some((slot, seat, Shown::Smaller(item)));
                    }
                }
                let mut seat = self.seat_in(seats, item, slot, over_box);
                let mut shown = Shown::Whole;
                if any_slot {
                    let text = |c: usize| if self.sheet.columns[c].held { LEAST_TEXT * seats.grid } else { 0. };
                    let room = (slot.from..slot.to).map(|c| self.free(seats, c) - text(c)).fold(limit, f64::min);
                    if seat.need > room + 0.01 {
                        let (item, at) =
                            self.reduce(seats, item, slot, room, over_box).filter(|r| r.2).map(|r| (r.0, r.1))?;
                        (shown, seat) = (Shown::Smaller(item), at);
                    }
                }
                if !self.fits(seats, item, slot, &seat, over_box) {
                    let less = self.pulled(seats, &w, slot, item, over_box);
                    (shown, seat) = less.or_else(|| self.head_of_table(seats, &w, slot))?;
                }
                (seat.need <= limit + 0.01
                    && !follows.is_some_and(|next| self.starves(seats, slot, &seat, (next, above), cursor))
                    && !self.cuts_caption(seats, shown.item(item), slot, seat.y))
                .then_some((slot, seat, shown))
            });
            self.space_above(column, used);
            if let Some((slot, seat, shown)) = found {
                if slot.top && slot.has(cursor.col_index as usize) && self.sheet.opener {
                    // The band of a page-wide heading starts under the object.
                    (cursor.used_height, cursor.pending_spacing, cursor.exact_spacing) = (0., 0., None);
                }
                let before = self.sheet.space.foot_across(self.sheet.page.unwrap_or(0));
                let rest = self.seat(seats, &w, slot, seat, shown);
                if seats.side && slot.whole && !slot.top {
                    self.crosses(seats, w.entry, before, any);
                }
                self.next(at, rest);
            } else {
                self.missed(seats, &w, &offered, over_box);
                at += 1;
            }
        }
    }

    fn space_above(&mut self, column: usize, used: f64) {
        if let Some(c) = self.sheet.columns.get_mut(column) {
            c.used = used;
        }
    }

    /// Note an object across the page for the side column it covers.
    fn crosses(&mut self, seats: &Seats<'_>, entry: usize, before: f64, closing: bool) {
        let (pending, s) = (&seats.queue[entry], &mut self.sheet);
        let page = s.page.unwrap_or(0);
        s.space.crossings.push(side::Crossing {
            item: pending.item,
            at: s.turn,
            closing,
            order: (pending.anchor, if pending.cited() { pending.mention } else { 0 }),
            kind: pending.kind.clone(),
            page: page as usize,
            band: s.band,
            before,
            foot: s.space.foot_across(page),
        });
    }

    /// Seat what waits on a page the text just entered.
    fn fill(&mut self, seats: &Seats<'_>, hold: Hold) {
        self.unpin(false);
        let first = |w: &Waiting| {
            let item = w.item(seats);
            !matches!((&item.content, item.floats()), (Content::Inset(_), Some((FloatPosition::Top, _))))
        };
        self.sheet.waiting.sort_by_key(first);
        for stage in 0..3 {
            loop {
                let mut progress = false;
                let mut at = 0;
                while at < self.sheet.waiting.len() {
                    let w = &self.sheet.waiting[at];
                    let item = w.item(seats);
                    let own = if whole_sheet(item) || seats.across(item).1 {
                        0
                    } else if seats.side && side::margin(item).is_some() {
                        1
                    } else {
                        2
                    };
                    if own == stage
                        && w.free
                        && !self.held_back(seats, at)
                        && !self.after_aside(seats, at, stage < 2)
                        && let Some(rest) = self.fresh(seats, at, hold)
                    {
                        self.next(at, rest);
                        progress = true;
                    } else {
                        at += 1;
                    }
                }
                if !progress {
                    break;
                }
            }
            if stage == 0 && self.heads_page(seats) {
                self.head(seats, hold, true);
            }
        }
        if self.heads_page(seats) {
            self.head(seats, hold, false);
        }
    }

    /// Forget the pins whose page went by. At the end of a chapter nothing
    /// waits for another page.
    fn unpin(&mut self, last: bool) {
        let page = self.sheet.page.unwrap_or(0);
        for w in self.sheet.waiting.iter_mut().filter(|w| w.free) {
            w.pin = w.pin.filter(|pin| if last { w.page + pin.page == page } else { w.page + pin.page >= page });
        }
    }

    /// The pin of an object on its page.
    fn pinned(&self, w: &Waiting) -> Option<Pin> {
        w.pin.filter(|pin| Some(w.page + pin.page) == self.sheet.page)
    }

    /// Whether a place is the one a pin names. A page without that column
    /// offers any.
    fn names(&self, seats: &Seats<'_>, pin: Pin, slot: &Slot) -> bool {
        let first = self.sheet.band * seats.columns;
        let column = pin.column.filter(|&c| c < first + seats.columns);
        slot.top == pin.top && (slot.whole || column.is_none_or(|c| c == first + slot.from))
    }

    fn heads_page(&self, seats: &Seats<'_>) -> bool {
        let page = self.sheet.page.unwrap_or(0);
        !seats.heads_of(page).is_empty() && !self.sheet.space.opened.contains(&page)
    }

    /// The least loaded columns that share an edge.
    fn lightest(&self, seats: &Seats<'_>, n: usize, top: bool, first: usize) -> Option<Slot> {
        let columns = &self.sheet.columns;
        let mut best: Option<(f64, usize)> = None;
        for from in first..(seats.columns + 1).saturating_sub(n) {
            let group = &columns[from..from + n];
            let edge = |c: &Column| if top { c.head } else { c.foot };
            if group.iter().any(|c| (edge(c) - edge(&group[0])).abs() >= 0.5) {
                continue;
            }
            let load = group.iter().map(|c| c.load).fold(0., f64::max);
            if best.is_none_or(|(least, _)| load < least - if n > 1 { 0.5 } else { 0. }) {
                best = Some((load, from));
            }
        }
        best.map(|(_, from)| Slot { from, to: from + n, top, whole: false })
    }

    /// What was asked for leaves the queue, or the rows it still has take its
    /// turn.
    fn next(&mut self, at: usize, rest: Option<Rest>) {
        if rest.is_some() {
            self.sheet.waiting[at].rest = rest;
        } else {
            self.sheet.waiting.remove(at);
        }
    }

    /// The rows of a table that a column holds at its head, when no text
    /// stands there. The others go on in the column after it.
    fn head_of_table(&self, seats: &Seats<'_>, w: &Waiting, slot: Slot) -> Option<(Shown, Seat)> {
        let columns = &self.sheet.columns[slot.from..slot.to];
        let empty = !(self.sheet.opener && slot.has(0)) && columns.iter().all(|c| c.used <= 0.);
        if !slot.top || slot.whole || !empty || w.item(seats).divided()?.excess != Excess::Continue {
            return None;
        }
        let text = |c: &Column| if c.held { LEAST_TEXT * seats.grid } else { 0. };
        let room = (slot.from..slot.to).map(|c| self.free(seats, c) - text(&self.sheet.columns[c]));
        self.cut(seats, w, slot, room.fold(f64::INFINITY, f64::min), false)
    }

    /// The rows of a table that `room` holds. Without `force` there may be
    /// none.
    fn cut(&self, seats: &Seats<'_>, w: &Waiting, slot: Slot, room: f64, force: bool) -> Option<(Shown, Seat)> {
        let item = &*w.at(seats, slot, self.sheet.page);
        let table = item.divided()?;
        let start = w.rest.as_ref().map_or(0, |r| r.start);
        let least = table.first(start) + 1;
        if least > table.len() {
            return None;
        }
        let depth = across(item).map_or_else(
            || ((room + 0.01) / seats.grid).floor() * seats.grid - gaps(item, seats.grid).1,
            |(_, extent)| extent,
        );
        let deep = |part: &Item| self.seat_in(seats, part, slot, false).need > room + 0.01;
        // No cut makes an upright table less deep. It waits for a column.
        let upright = matches!(&item.content, Content::Display(d) if matches!(d.frame, Some(Frame::Upright { .. })));
        if upright && !force && deep(item) {
            return None;
        }
        let fits = |part: &Item| across(part).map_or_else(|| !deep(part), |(height, extent)| height <= extent + 0.01);
        let search = Search { start, room: depth, least, force };
        let (part, piece) = table.cut(item, &search, fits)?;
        let mut seat = self.seat_in(seats, &piece, slot, false);
        let left = (slot.from..slot.to).map(|c| self.free(seats, c)).fold(f64::INFINITY, f64::min);
        if slot.top && left - seat.need < LEAST_TEXT * seats.grid {
            // A line or two under a table read worse than an empty foot.
            seat.need = seat.need.max(left);
        }
        let rest = part.continues.then(|| Arc::new(table.rest(item, part.end)));
        Some((Shown::Part { item: Arc::new(piece), rows: start..part.end, rest }, seat))
    }

    /// Offer a fresh page to an object. It stays in the queue without one.
    /// Otherwise the result is what is left of it.
    #[allow(clippy::option_option)]
    fn fresh(&mut self, seats: &Seats<'_>, at: usize, hold: Hold) -> Option<Option<Rest>> {
        let w = self.sheet.waiting[at].clone();
        let page = self.sheet.page.unwrap_or(0);
        let item = w.item(seats);
        let after = w.after(page);
        let own = whole_sheet(item);
        let (n, whole) = seats.across(item);
        if self.spared() {
            return None;
        }
        if plate(item) && !self.alone(hold) {
            // A plate wants a page of its own, for a while.
            let w = &mut self.sheet.waiting[at];
            if w.passed.1 == page {
                return None;
            }
            if w.passed.0 < PATIENCE {
                w.passed = (w.passed.0 + 1, page);
                return None;
            }
        }
        let position = item.floats().map_or(FloatPosition::Auto, |(p, _)| p);
        if (own || whole) && after.is_some() {
            return None;
        }
        let edges: &[bool] = match position {
            _ if own => &[true],
            FloatPosition::Auto => &[true, false],
            FloatPosition::Top => &[true],
            _ => &[false],
        };
        let mut slots = edges
            .iter()
            .filter_map(|&top| {
                if own || whole {
                    return Some(Slot { from: 0, to: seats.columns, top, whole: true });
                }
                self.lightest(seats, n, top, after.map_or(0, |c| c + 1))
            })
            .collect::<Vec<_>>();
        if let Some(pin) = self.pinned(&w) {
            let from = pin.column.filter(|c| c + n <= seats.columns && !whole);
            let named = from.map(|from| Slot { from, to: from + n, top: pin.top, whole });
            let named = named.or_else(|| match slots.iter().find(|s| s.top == pin.top) {
                Some(slot) => Some(*slot),
                None if whole => Some(Slot { from: 0, to: seats.columns, top: pin.top, whole }),
                None => self.lightest(seats, n, pin.top, 0),
            });
            slots.sort_by_key(|s| s.top != pin.top);
            slots.splice(0..0, named);
        }
        let mut fallback = None;
        let mut slots = slots.into_iter();
        let mut alternatives = vec![];
        while let Some(slot) = slots.next().or_else(|| alternatives.pop()) {
            let Some(slot) = self.wide_enough(seats, &w, slot) else { continue };
            let top = slot.top;
            let item = &*w.at(seats, slot, self.sheet.page);
            let columns = &self.sheet.columns[slot.from..slot.to];
            let least = (slot.from..slot.to).map(|c| self.free(seats, c)).fold(f64::INFINITY, f64::min);
            let loaded = columns.iter().any(|c| c.load > 0.);
            let holds = |seat: &Seat| {
                let Some(depth) = hold.filter(|_| slot.has(0)) else { return true };
                let foot = seats.height - self.sheet.columns[0].foot - seat.edge;
                self.free(seats, 0) - if top { seat.need } else { foot } >= depth - FIT_EPS
            };
            if let Some(item) = self.row_crop(seats, item, slot) {
                let seat = self.seat_in(seats, &item, slot, false);
                let text = if loaded { LEAST_TEXT * seats.grid } else { 0. };
                if seat.need <= least - text + 0.01 && holds(&seat) && !self.cuts_caption(seats, &item, slot, seat.y) {
                    return Some(self.seat(seats, &w, slot, seat, Shown::Smaller(item)));
                }
            }
            let mut shown = Shown::Whole;
            let mut seat = if own {
                Seat {
                    y: 0.,
                    need: self.seat_in(seats, item, slot, false).need.min(if plate(item) {
                        seats.height
                    } else {
                        f64::INFINITY
                    }),
                    edge: 0.,
                }
            } else {
                self.seat_in(seats, item, slot, false)
            };
            if loaded && !plate(item) && seat.need > least - LEAST_TEXT * seats.grid {
                // An object that comes from an earlier page can close one
                // that a box and other objects already share.
                let gallery = seat.need <= least + 0.01
                    && w.page < page
                    && self.sheet.boxed
                    && !matches!(item.content, Content::Inset(_));
                if gallery {
                    seat.need = seat.need.max(least);
                } else {
                    let room = least - LEAST_TEXT * seats.grid;
                    let fitted =
                        shrink(item).filter(|s| s.any).and_then(|_| self.reduce(seats, item, slot, room, false));
                    let Some((item, at, true)) = fitted else { continue };
                    (shown, seat) = (Shown::Smaller(item), at);
                }
            } else if !own && seat.need > least + 0.01 && shrink(item).is_some() {
                // It dominates the page. At its least scale it can still
                // run past the foot.
                if let Some((item, at, _)) = self.reduce(seats, item, slot, least, false) {
                    (shown, seat) = (Shown::Smaller(item), at);
                }
            } else if let Some(table) = item.divided()
                && (seat.need > least + 0.01 || too_wide(item))
            {
                if table.excess == Excess::Hide {
                    return Some(None);
                }
                if let Some(cut) = self.cut(seats, &w, slot, least, true) {
                    (shown, seat) = cut;
                }
            }
            if !holds(&seat) {
                continue;
            }
            if self.cuts_caption(seats, shown.item(item), slot, seat.y) {
                if fallback.is_none() {
                    // The lightest column is not necessarily the clearest.
                    // Each of its neighbours gets its own width and picture.
                    if !slot.whole && n == 1 {
                        for &top in edges.iter().rev() {
                            for from in (after.map_or(0, |c| c + 1)..seats.columns).rev() {
                                if from != slot.from || top != slot.top {
                                    alternatives.push(Slot { from, to: from + 1, top, whole: false });
                                }
                            }
                        }
                    }
                    fallback = Some((slot, seat, shown));
                }
                continue;
            }
            return Some(self.seat(seats, &w, slot, seat, shown));
        }
        // If no other column works, keep the figure and its diagnostic.
        fallback.map(|(slot, seat, shown)| self.seat(seats, &w, slot, seat, shown))
    }

    /// The column for a box that is deeper than the empty one it was offered.
    /// 1.x lets it run past the foot there. It goes to the column that takes
    /// it best, or waits for a page where that one is free.
    fn wide_enough(&self, seats: &Seats<'_>, w: &Waiting, slot: Slot) -> Option<Slot> {
        if slot.whole || slot.to - slot.from != 1 || !matches!(w.item(seats).content, Content::Inset(_)) {
            return Some(slot);
        }
        let at = |c: usize| Slot { from: c, to: c + 1, ..slot };
        let need = |c: usize| self.seat_in(seats, &w.at(seats, at(c), self.sheet.page), at(c), false).need;
        let own = need(slot.from);
        if self.sheet.columns[slot.from].load > 0. || own <= self.free(seats, slot.from) + 0.01 {
            return Some(slot);
        }
        let (best, least) =
            (0..seats.columns).map(|c| (c, need(c))).min_by(|a, b| a.1.total_cmp(&b.1)).expect("a column");
        if least >= own - 0.01 {
            return Some(slot);
        }
        let column = &self.sheet.columns[best];
        (column.load <= 0. && !column.taken).then(|| at(best))
    }

    fn alone(&self, hold: Hold) -> bool {
        hold.is_none()
            && self.sheet.space.placed.is_empty()
            && self.sheet.columns.iter().all(|c| c.head == 0. && c.foot == 0.)
    }

    /// The picture as large as `room` holds it in a slot, and whether that
    /// was enough.
    fn reduce(
        &self,
        seats: &Seats<'_>,
        item: &Item,
        slot: Slot,
        room: f64,
        on_cut: bool,
    ) -> Option<(Arc<Item>, Seat, bool)> {
        let Content::Display(d) = &item.content else { return None };
        let below = gaps(item, seats.grid).1;
        let set = |d: &crate::layout::Display| Item { content: Content::Display(d.clone()), ..item.clone() };
        let excess = |d: &crate::layout::Display| {
            if slot.top {
                d.depth + below - ((room + 0.01) / seats.grid).floor() * seats.grid
            } else {
                self.seat_in(seats, &set(d), slot, on_cut).need - room
            }
        };
        let (d, fits) = d.picture_fit.as_ref()?.shrunk(d, excess).ok()??;
        let item = Arc::new(set(&d));
        let seat = self.seat_in(seats, &item, slot, on_cut);
        Some((item, seat, fits))
    }

    /// Set an object in its place. The result is what is left of it.
    fn seat(&mut self, seats: &Seats<'_>, w: &Waiting, slot: Slot, seat: Seat, shown: Shown) -> Option<Rest> {
        let entry = w.entry;
        let s = &mut self.sheet;
        let page = s.page.expect("an open page");
        let pending = &seats.queue[entry];
        let measured = w.at(seats, slot, Some(page));
        let item = shown.item(&measured);
        let own = whole_sheet(item);
        let wide = if own { seats.columns > 1 } else { item.style.span && seats.banded };
        let mut wrap_depth = seat.need;
        if !slot.top && !s.beside.is_empty() {
            for c in slot.from..slot.to {
                let held = s.held_for(seats, item, slot, c);
                if held > 0. {
                    s.take_foot(page, c, held);
                    // Lend only the new band to text. A cut may shorten it.
                    wrap_depth = wrap_depth.min(seats.height - s.columns[c].foot - seat.edge);
                }
            }
        }
        let floor = seats.height - s.columns[slot.from..slot.to].iter().map(|c| c.foot).fold(0., f64::max);
        let feet = s.columns[slot.from..slot.to].iter().map(|c| seats.height - c.foot).collect::<Vec<_>>();
        for c in slot.from..slot.to {
            let column = &mut s.columns[c];
            // An object on another band still crowds the column.
            column.held = true;
            if own {
                column.taken = true;
                if !plate(item) {
                    s.space.full.insert((page, c as u32));
                }
            }
            if slot.top {
                column.head += seat.need;
                column.load += seat.need;
                if s.opener {
                    column.used = 0.;
                }
                let foot = column.foot;
                s.record(page, c, foot);
            } else {
                s.end_at(page, c, seats.height - seat.edge);
            }
        }
        if slot.whole {
            let side = s.space.beside.entry(page).or_default();
            if own {
                side.head = seats.height;
            } else if slot.top {
                side.head = side.head.max(if s.band == 0 { s.columns[0].head } else { 0. });
            } else {
                side.foot = seats.height - seat.edge;
            }
        }
        s.boxed |= matches!(item.content, Content::Inset(_));
        if let Some(margin) = side::margin(item)
            && let Content::Display(d) = &item.content
        {
            // Judge the room for the words with the figure set as if it
            // had them beside it.
            // The words of a figure that heads the sheet its paragraph turns
            // to are there from the start.
            let late = !pending.before && pending.mention == usize::MAX && s.started > pending.anchor + 1;
            let mut alone = d.clone();
            margin.set(&mut alone, Some(Default::default()));
            let y = if slot.top { seat.y } else { at_foot(&alone, floor, alone.depth, seats.grid, seats.origin) };
            s.space.words.push(side::Caption {
                at: pending.anchor + usize::from(late),
                before: pending.before || late,
                item: pending.item,
                page: page as usize,
                band: s.band,
                y,
                depth: alone.depth,
                foot: !slot.top,
            });
        }
        let (y, row) = if slot.top { (seat.y, false) } else { self.level(seats, slot, item, seat.y) };
        let s = &mut self.sheet;
        let mut lines = if let Content::Inset(frame) = &item.content { 0..frame.rows() } else { 0..1 };
        match (&shown, &w.rest) {
            (Shown::Smaller(item), _) => {
                s.space.sized.insert(pending.item, item.clone());
            }
            (Shown::Part { item, rows, .. }, _) => {
                lines = rows.clone();
                s.space.parts.insert((pending.item, rows.start), item.clone());
            }
            (Shown::Whole, Some(rest)) => {
                lines = rest.start..item.table_part().map_or(rest.start + 1, |p| p.end);
                s.space.parts.insert((pending.item, rest.start), Arc::new(item.clone()));
            }
            (Shown::Whole, None) if matches!(measured, Cow::Owned(_)) => {
                s.space.sized.insert(pending.item, Arc::new(item.clone()));
            }
            (Shown::Whole, None) if seats.slots.contains_key(&pending.item) => {
                s.space.sized.insert(pending.item, seats.slots[&pending.item][slot.from].clone());
            }
            (Shown::Whole, None) => {}
        }
        s.space.owners.insert((pending.item, lines.start), s.band);
        s.space.placed.push(Slice {
            item: pending.item,
            page: page as usize,
            column: slot.from,
            lines,
            y,
            depth: item.height(),
            wide,
            before: 0.,
            grid_end: false,
            floating: true,
        });
        let aside = side::margin(item).is_some() && !seats.base.captions.under.contains(&pending.item);
        let single = !slot.whole && slot.to - slot.from == 1;
        let whole = w.rest.is_none() && !matches!(shown, Shown::Part { .. });
        s.space.landings.entry(pending.item).or_insert(pads::Landing {
            page,
            asked: w.page,
            column: slot.from,
            band: s.band,
            top: slot.top,
            whole: slot.whole,
            alone: single && !aside && whole && pads::figure(item).is_some(),
        });
        if !slot.top {
            for c in slot.from..slot.to {
                s.feet[c].push((entry, s.space.placed.len() - 1, single));
            }
            // Words beside a figure keep it where it is. On a vertical page
            // the first object stays at the foot, and the others go over it.
            let plain = !aside
                && !item.style.writing.vertical()
                && !row
                && item.wrap().is_none()
                && !item.is_strip()
                && s.cut.is_none()
                && !(s.opener && slot.has(0))
                && !matches!(&item.content, Content::Display(d) if matches!(d.frame, Some(Frame::Upright { .. } | Frame::Turn { .. })));
            s.stack(seats, entry, slot, feet, plain);
        }
        self.offer_beside(seats, item, slot, y, wrap_depth);
        self.call(seats, seats.notes.held(pending.item), Some(slot.from));
        let Shown::Part { rows, rest: Some(item), .. } = shown else { return None };
        Some(Rest { item, start: rows.end, after: (page, slot.to - 1) })
    }

    /// Before the text of item `index` the flow stops: every object asked
    /// for so far takes what is left here, and then pages of its own.
    /// Returns the last page when it opened any. The objects at the foot
    /// follow the text up when `hugs` is set.
    pub fn close(
        &mut self,
        seats: &Seats<'_>,
        index: usize,
        cursor: &mut FlowCursor,
        max: usize,
        hugs: bool,
    ) -> Option<u32> {
        if !seats.active || seats.queue.is_empty() {
            return self.clear_desk(seats, index, cursor, max);
        }
        self.open(seats, cursor.page_index, false, None);
        self.end(seats, index, cursor);
        self.settle(seats, cursor);
        if seats.hug && hugs {
            self.hug(seats);
        }
        let mut last = None;
        while !self.sheet.waiting.is_empty() {
            let page = self.sheet.page.unwrap_or(0) + 1;
            if page as usize >= max {
                return Some(page);
            }
            let before = self.sheet.waiting.iter().map(|w| 1 + usize::from(w.passed.0)).collect::<Vec<_>>();
            self.open(seats, page, false, None);
            last = Some(page);
            let after = self.sheet.waiting.iter().map(|w| 1 + usize::from(w.passed.0)).collect::<Vec<_>>();
            if before == after && self.sheet.columns.iter().all(|c| c.head == 0. && c.foot == 0.) {
                let Sheet { waiting, space, .. } = &mut self.sheet;
                space.lost.extend(waiting.iter().map(|w| seats.queue[w.entry].item));
                break;
            }
        }
        let cursor = last.map_or(*cursor, |page_index| FlowCursor { page_index, ..FlowCursor::default() });
        self.clear_desk(seats, index, &cursor, max).or(last)
    }

    /// Whether the objects asked for before item `index` need more pages than
    /// the open one. Those pages leave the band as the text left it, unless
    /// the first of them crosses it.
    pub fn leaves(&self, seats: &Seats<'_>, index: usize, mut cursor: FlowCursor) -> bool {
        if !seats.active || seats.queue.is_empty() {
            return false;
        }
        let mut trial = Live { sheet: self.sheet.clone(), ..Live::default() };
        trial.open(seats, cursor.page_index, false, None);
        trial.follow(&cursor);
        trial.ask(seats, |e| e.precedes(index) || index == seats.regular);
        let crosses = trial.sheet.waiting.first().is_some_and(|w| seats.across(seats.object(w.entry)).1);
        trial.end(seats, index, &mut cursor);
        trial.settle(seats, &mut cursor);
        !crosses && !trial.sheet.waiting.is_empty()
    }

    /// Whether an object stands between two items or is named there.
    pub fn holds(&self, seats: &Seats<'_>, from: usize, to: usize) -> bool {
        // The queue is in the order of the text.
        let before = |index: usize| seats.queue.partition_point(|e| e.precedes(index));
        seats.active && before(from) < if to == seats.regular { seats.queue.len() } else { before(to) }
    }

    /// Everything asked for before item `index` is free, and is offered the
    /// page for the last time under its own terms.
    fn end(&mut self, seats: &Seats<'_>, index: usize, cursor: &mut FlowCursor) {
        self.follow(cursor);
        self.sheet.turn = index;
        // At the end of the text nothing follows to ask for the last ones.
        self.ask(seats, |e| e.precedes(index) || index == seats.regular);
        self.release(|_| true, seats);
        self.offer(seats, None, false, cursor);
    }

    /// At the end of the text an object takes either edge of the page.
    fn settle(&mut self, seats: &Seats<'_>, cursor: &mut FlowCursor) {
        self.unpin(true);
        self.offer(seats, None, false, cursor);
        self.offer(seats, None, true, cursor);
    }

    /// The run of text ended in the open band. `next` follows it, or the
    /// flow stops there.
    pub fn end_run(
        &mut self,
        seats: &Seats<'_>,
        index: usize,
        next: Option<&Item>,
        stops: bool,
        cursor: &mut FlowCursor,
    ) {
        if !seats.active {
        } else if stops {
            self.end(seats, index, cursor);
        } else {
            self.start(seats, index, next, cursor);
        }
    }

    /// The objects this page would have if the text stopped here, tables it
    /// would only begin included.
    pub fn homes(&self, seats: &Seats<'_>, mut cursor: FlowCursor) -> Vec<usize> {
        if self.sheet.waiting.is_empty() {
            return vec![];
        }
        // A strip does not hold the closing cut: it goes under it.
        let counts = |w: &&Waiting| w.rest.is_none() && !w.item(seats).is_strip();
        let waiting = self.sheet.waiting.iter().filter(counts).map(|w| w.entry).collect::<Vec<_>>();
        let mut trial = Live { sheet: self.sheet.clone(), ..Live::default() };
        trial.release(|_| true, seats);
        trial.settle(seats, &mut cursor);
        waiting.into_iter().filter(|e| !trial.sheet.waiting.iter().any(|w| w.entry == *e && w.rest.is_none())).collect()
    }

    /// The objects of the open page. A table counts where it starts.
    pub fn here(&self, seats: &Seats<'_>) -> Vec<usize> {
        let whole = self.sheet.space.placed.iter().filter(|s| s.lines.start == 0);
        whole.filter_map(|s| seats.entry_of(s.item)).collect()
    }

    pub fn outcome(&self, seats: &Seats<'_>, homes: &[usize], columns: u32) -> Outcome {
        if !seats.active {
            let n = columns as usize;
            return Outcome { heads: vec![0.; n], floors: vec![f64::INFINITY; n], displaced: false };
        }
        Outcome {
            heads: self.sheet.columns.iter().map(|c| c.head).collect(),
            floors: (0..self.sheet.columns.len()).map(|c| self.edge(seats, c) - self.sheet.top).collect(),
            displaced: self.sheet.waiting.iter().any(|w| homes.contains(&w.entry))
                || self.sheet.page.is_some_and(|page| self.shaped(page, self.sheet.band)),
        }
    }

    /// On the last page of a run the page-wide figures under the text move
    /// up to it. Their room stays reserved.
    fn hug(&mut self, seats: &Seats<'_>) {
        let grid = seats.grid;
        let s = &mut self.sheet;
        if s.space.placed.is_empty() || s.part || s.columns.iter().all(|c| c.used <= 0.) {
            return;
        }
        // A chapter note will fill the gap above the seated figures when
        // notes::finish aligns its last line. Lifting a page-wide figure
        // into that gap would cover the note in at least one column.
        if s.columns.iter().any(|c| c.ends_in_note) {
            return;
        }
        let bottom = (0..s.columns.len()).map(|c| s.bottom(c)).fold(0., f64::max);
        // A box counts from the last block that it holds.
        let from = |s: &Slice| {
            let item = s.item.checked_sub(seats.regular).and_then(|i| seats.objects.get(i));
            s.y + if let Some(Content::Inset(frame)) = item.map(|i| &i.content) { frame.last() } else { 0. }
        };
        let mut below = (0..s.space.placed.len())
            .filter(|&i| from(&s.space.placed[i]) >= bottom - 0.5 && !seats.is_note(s.space.placed[i].item))
            .collect::<Vec<_>>();
        below.sort_by(|&a, &b| s.space.placed[a].y.total_cmp(&s.space.placed[b].y));
        let mut y = ((bottom - 0.01) / grid).ceil() * grid + grid;
        // An object beside the text can end under it. 1.x prints the figure
        // over that one.
        let over = |n: &usize| !below.contains(n) && !seats.is_note(s.space.placed[*n].item);
        let ends = (0..s.space.placed.len()).filter(over).map(|n| s.space.placed[n].y + s.space.placed[n].depth);
        let lowest = ends.fold(0., f64::max);
        if lowest > y + 0.01 {
            y = ((lowest - 0.01) / grid).ceil() * grid + grid;
        }
        for (n, i) in below.into_iter().enumerate() {
            let slice = &self.sheet.space.placed[i];
            let Some(item) = slice.item.checked_sub(seats.regular).and_then(|i| seats.objects.get(i)) else { break };
            if seats.columns > 1 && !slice.wide
                || whole_sheet(item)
                || item.is_strip()
                || !matches!(&item.content, Content::Display(d) if d.frame.is_none())
            {
                // Nothing narrower than the page moves, nor what is under it.
                break;
            }
            if n == 0 && y < slice.y {
                let from = slice.y;
                y = self.ride(seats, from, y);
            }
            let s = &mut self.sheet;
            let slice = &mut s.space.placed[i];
            if y < slice.y - 0.5 {
                s.space.lifted.insert(slice.key(), slice.y);
                slice.y = y;
            }
            y = slice.y + slice.depth + grid;
        }
    }
}

impl Space {
    /// Drop what is recorded from `page` on.
    fn cut_from(&mut self, page: u32) {
        while let Some(s) = self.placed.pop_if(|s| s.page >= page as usize) {
            self.owners.remove(&s.key());
            self.lifted.remove(&s.key());
            self.parts.remove(&s.key());
            self.sized.remove(&s.item);
            if self.landings.get(&s.item).is_some_and(|l| l.page >= page) {
                self.landings.remove(&s.item);
            }
            self.noted.remove(&s.item);
            self.headed.remove(&s.item);
        }
        self.bands.split_off(&(page, 0));
        self.local.split_off(&(page, 0, 0));
        self.foot_changes.split_off(&(page, 0));
        self.beside.split_off(&page);
        while self.crossings.pop_if(|c| c.page >= page as usize).is_some() {}
        self.opened.split_off(&page);
        self.full.split_off(&(page, 0));
        self.shaped.split_off(&(page, 0, 0));
        self.under.split_off(&(page, 0, 0));
        self.ends.split_off(&(page, 0, 0));
        self.sunk.split_off(&(page, 0, 0));
        for (_, item) in self.lacking.split_off(&(page, 0)) {
            self.short.remove(&item);
        }
        while self.words.pop_if(|c| c.page >= page as usize).is_some() {}
    }

    /// Add a finished page. What it holds goes in one by one: joining two
    /// maps would go through all the pages before it.
    fn absorb(&mut self, mut page: Space) {
        self.bands.extend(page.bands);
        self.local.extend(page.local);
        self.foot_changes.extend(page.foot_changes);
        self.beside.extend(page.beside);
        self.crossings.append(&mut page.crossings);
        self.opened.extend(page.opened);
        self.full.extend(page.full);
        self.shaped.extend(page.shaped);
        self.under.extend(page.under);
        self.ends.extend(page.ends);
        self.sunk.extend(page.sunk);
        self.placed.append(&mut page.placed);
        self.words.append(&mut page.words);
        self.lifted.extend(page.lifted);
        self.sized.extend(page.sized);
        for (item, at) in page.landings {
            self.landings.entry(item).or_insert(at);
        }
        for (item, lack) in page.short {
            if let std::collections::btree_map::Entry::Vacant(place) = self.short.entry(item) {
                place.insert(lack);
                self.lacking.insert((lack.0, item));
            }
        }
        self.parts.extend(page.parts);
        self.owners.extend(page.owners);
        self.noted.extend(page.noted);
        self.headed.extend(page.headed);
    }
}
