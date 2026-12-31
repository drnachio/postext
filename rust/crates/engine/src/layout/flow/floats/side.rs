//! The column of floats beside one column of text. Figures and boxes
//! stack in it next to the text that names them and never move that text,
//! so their places follow from the text already placed.
use super::{Band, Floats, Frame, Geometry, Space, widths};
use crate::{
    layout::{
        Content, Control, Item,
        flow::{Pagination, Slice},
        objects::margin::{Corner, Margin},
    },
    style::PageBreak,
    vdt::Role,
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

const EPS: f64 = 0.01;

/// An object that leaves the flow for the side column.
pub(super) struct Aside {
    /// Ordinal of the item it stands before, or that cites it.
    pub at: usize,
    pub item: usize,
    pub cited: bool,
    /// The place of its name in the text that cites it.
    pub mention: usize,
    /// Block and source offset of a reference inside a divisible box.
    pub within: Option<(crate::BlockId, usize)>,
    /// Objects numbered together keep their order.
    pub kind: Option<Arc<str>>,
}

/// Anchor, whether that item names it, the place of the name and the item.
pub(super) type Order = (usize, bool, usize, usize);

impl Aside {
    pub fn order(&self) -> Order {
        (self.at, self.cited, if self.cited { self.mention } else { 0 }, self.item)
    }
}

/// What a figure of the side column is numbered with, and the page that
/// takes the last of those before it.
pub(super) type Holds = BTreeMap<usize, (Arc<str>, usize)>;

/// A side column of one band of text, in flow units from the head of the
/// content area.
struct Column {
    top: f64,
    bottom: f64,
    foot: f64,
    /// Heads and feet of what stands in the column on its own account.
    standing: Vec<(f64, f64)>,
    /// The figure whose words took the foot of the column.
    cut_by: Option<usize>,
}
impl Column {
    fn new(top: f64, bottom: f64) -> Self {
        Self { top, bottom, foot: top, standing: vec![], cut_by: None }
    }

    /// The first grid line from `y` where an object clears everything that
    /// stands in the column by `gap`.
    fn clear(&self, mut y: f64, depth: f64, gap: f64, grid: f64) -> f64 {
        let mut moved = true;
        while std::mem::take(&mut moved) {
            for &(head, foot) in &self.standing {
                if y < foot + gap - EPS && y + depth + gap > head + EPS {
                    y = y.max(up(foot + gap, grid));
                    moved = true;
                }
            }
        }
        y
    }
}

fn up(y: f64, grid: f64) -> f64 {
    ((y - EPS) / grid).ceil() * grid
}

/// Depth a side column has used, from its head and from the page's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Depth {
    used: f64,
    /// The first grid line under what it holds.
    foot: f64,
    /// Where the column ends, above the words that took its foot.
    bottom: f64,
}

/// The words of a figure placed at the head or foot of the text column.
#[derive(Clone, Copy)]
pub(super) struct Caption {
    pub at: usize,
    pub before: bool,
    pub item: usize,
    pub page: usize,
    pub band: usize,
    /// Head and depth of the body with its words beside it.
    pub y: f64,
    pub depth: f64,
    pub foot: bool,
}

/// An object as wide as the page set at its foot while the text ran. It
/// covers the side column, which may already hold something there.
#[derive(Clone)]
pub(super) struct Crossing {
    pub item: usize,
    /// The turn it was offered the page at, and its place in the queue.
    pub at: usize,
    /// It was set after the last item before that turn, boxes included.
    pub closing: bool,
    pub order: (usize, usize),
    pub kind: Option<Arc<str>>,
    pub page: usize,
    pub band: usize,
    /// Foot of the page before it and with it.
    pub before: f64,
    pub foot: f64,
}

/// Which figures keep their words under them, and where the others start.
#[derive(Clone, Default)]
pub(super) struct Verdict {
    pub under: BTreeSet<usize>,
    /// Refused for good: a taller object needs the whole side column.
    forced: BTreeSet<usize>,
    heads: BTreeMap<usize, f64>,
}
impl Verdict {
    pub fn follow(&mut self, previous: &Self) {
        self.forced.extend(&previous.forced);
        self.under.extend(&self.forced);
    }
    pub fn keep(&mut self, previous: &Self) {
        self.under.extend(&previous.under);
    }
}

pub(super) fn margin(item: &Item) -> Option<&Arc<Margin>> {
    if let Content::Display(d) = &item.content { d.margin.as_ref() } else { None }
}

#[derive(Clone, Copy, PartialEq)]
enum Fit {
    /// Under what the column holds, if it holds the object whole.
    Strict,
    /// At the head of a page, where an empty column takes any object.
    Fresh,
}

struct Waiting {
    item: usize,
    at: usize,
    page: usize,
    band: usize,
    column: usize,
    y: f64,
}

struct Stack<'a> {
    items: &'a [Item],
    /// How many of the items are text.
    regular: usize,
    flow: &'a Pagination,
    grid: f64,
    /// Owed under a figure in the text, from its own foot.
    embed: f64,
    height: f64,
    /// Head and foot that objects across the page take on each sheet.
    wide: &'a dyn Fn(u32) -> Band,
    /// Where the side column runs on a page, from the column of text.
    across: &'a dyn Fn(usize) -> (f64, f64),
    columns: BTreeMap<(usize, usize), Column>,
    /// Pages that a title opens, when they take no figure.
    openers: BTreeSet<usize>,
    figures: Vec<usize>,
    holds: Holds,
    boxes: Vec<(usize, usize)>,
    /// The text has ended, and what is left goes to pages of its own.
    draining: bool,
    awaiting: Vec<Waiting>,
    captions: Vec<Caption>,
    /// Objects that cross the column, in the order they came.
    crossings: std::iter::Peekable<std::slice::Iter<'a, Crossing>>,
    /// Place of each figure in the text.
    orders: BTreeMap<usize, (usize, usize)>,
    /// The figures that the text names there.
    named: BTreeSet<usize>,
    limits: Vec<((usize, u32), f64)>,
    verdict: Verdict,
    page: usize,
    band: usize,
    column: usize,
    y: f64,
    out: Vec<Placed>,
    /// The pages of `out`.
    filled: BTreeSet<usize>,
    excess: Vec<(usize, f64)>,
    after: BTreeMap<usize, usize>,
    lost: BTreeSet<usize>,
    sized: BTreeMap<usize, Arc<Item>>,
}

struct Placed {
    item: usize,
    page: usize,
    band: usize,
    y: f64,
    depth: f64,
}

/// What the side columns of a book hold.
#[derive(Default)]
pub(super) struct Sides {
    pub placed: Vec<Slice>,
    pub owners: Vec<(super::super::Key, usize)>,
    pub used: BTreeMap<(usize, usize), Depth>,
    pub captions: Verdict,
    pub excess: Vec<(usize, f64)>,
    /// Objects on the pages opened after the text, and those pages.
    pub after: BTreeMap<usize, usize>,
    /// Objects that no page took.
    pub lost: BTreeSet<usize>,
    /// Pictures reduced to the room of their column.
    pub sized: BTreeMap<usize, Arc<Item>>,
    /// Pages that only what is left over at the end of a run opens.
    pub opened: Vec<usize>,
    /// Depth that the side column has for objects that did not fit over it.
    pub limits: Vec<((usize, u32), f64)>,
}

fn boundary(item: &Item) -> bool {
    match &item.content {
        Content::Control(c) => matches!(
            c,
            Control::Break { target: PageBreak::Page | PageBreak::Odd | PageBreak::Even, .. }
                | Control::PageFence
                | Control::Leaf
                | Control::Sheets(_)
                | Control::Comic { .. }
                | Control::Part(_)
                | Control::EndPart
        ),
        _ => !matches!(item.style.break_before, PageBreak::Auto | PageBreak::Column),
    }
}

/// Where a page-wide band stands, by columns spanned, and where a column does.
type Seats<'a> = (&'a dyn Fn(u32) -> Band, &'a dyn Fn(usize) -> (f64, f64));

pub(super) fn stack(
    (asides, regular, holds): (&[Aside], usize, Holds),
    items: &[Item],
    flow: &Pagination,
    (grid, height, embed): (f64, f64, f64),
    (wide, across): Seats<'_>,
    mut captions: Vec<Caption>,
    openers: BTreeSet<usize>,
) -> Sides {
    let mut s = Stack {
        items,
        regular,
        flow,
        grid,
        embed,
        height,
        wide,
        across,
        columns: BTreeMap::new(),
        openers,
        figures: vec![],
        holds,
        boxes: vec![],
        draining: false,
        awaiting: vec![],
        captions: vec![],
        crossings: flow.space.crossings.iter().peekable(),
        orders: asides.iter().map(|a| (a.item, (a.at, a.mention))).collect(),
        named: asides.iter().filter(|a| a.cited).map(|a| a.item).collect(),
        limits: vec![],
        verdict: Verdict::default(),
        page: 0,
        band: 0,
        column: 0,
        y: 0.,
        out: vec![],
        filled: BTreeSet::new(),
        excess: vec![],
        after: BTreeMap::new(),
        lost: BTreeSet::new(),
        sized: BTreeMap::new(),
    };
    let mut sides = Sides::default();
    let (mut a, mut k) = (0, 0);
    captions.sort_by_key(|c| (c.at, !c.before));
    let mut captions = captions.into_iter().peekable();
    let hung = items[..regular].iter().rposition(|item| margin(item).is_some());
    let last = asides.last().map_or(0, |a| a.at).max(hung.unwrap_or(0));
    let mut index = 0;
    let mut enclosed = Vec::new();
    // Whatever follows the last object only matters until it is placed.
    while a < asides.len()
        || index <= last
        || captions.peek().is_some()
        || s.crossings.peek().is_some()
        || !s.captions.is_empty()
        || !s.idle()
    {
        let item = items.get(index).filter(|_| index < regular);
        // What the item before cited had its turn before a box at this one.
        let page = s.page;
        s.cross(|c| c.at < index || c.at == index && !c.closing && c.order.0 < index && c.page <= page);
        while let Some(v) = asides.get(a).filter(|v| v.at == index && !v.cited) {
            s.figures(Fit::Strict, s.page, s.band);
            s.enter(v, item.is_none_or(boundary));
            a += 1;
        }
        while let Some(c) = captions.next_if(|c| c.at <= index && c.before) {
            s.captions.push(c);
        }
        let Some(item) = item else {
            s.captions.extend(captions);
            s.close(usize::MAX, &mut sides.opened);
            break;
        };
        if boundary(item) {
            s.close(index, &mut sides.opened);
        } else {
            s.cross(|c| c.at <= index);
            s.figures(Fit::Strict, s.page, s.band);
        }
        while let Some(v) = asides.get(a).filter(|v| v.at == index) {
            if let Some((block, offset)) = v.within {
                enclosed.push((block, offset, v.item));
            } else {
                s.figures.push(v.item);
            }
            a += 1;
        }
        while let Some(c) = captions.next_if(|c| c.at <= index) {
            s.captions.push(c);
        }
        while let Some(slice) = flow.slices.get(k).filter(|slice| slice.item <= index || slice.item >= regular) {
            k += 1;
            if slice.item == index || slice.item >= regular {
                s.advance(slice);
            }
            // A box can span several pages. Only release the figures
            // cited by these rows, before opening the next side column.
            if slice.item == index && !enclosed.is_empty() {
                let rows = flow.stream(slice).copied().unwrap_or_else(|| slice.lines.clone().into());
                let before = enclosed.len();
                super::notes::passages(item, Some(rows), &mut |id, range| {
                    enclosed.retain(|&(block, offset, figure)| {
                        if id != block || !range.contains(&offset) {
                            return true;
                        }
                        s.figures.push(figure);
                        false
                    });
                });
                if before != enclosed.len() {
                    s.figures(Fit::Strict, s.page, s.band);
                }
            }
        }
        // Preserve the figure even when a suppressed passage supplied
        // no rows in which to find the reference.
        s.figures.extend(enclosed.drain(..).map(|(_, _, figure)| figure));
        if item.lines() > 0 && !matches!(item.role, Role::Heading(_)) {
            s.settle();
        }
        index += 1;
    }
    let mut bands = BTreeMap::new();
    for slice in flow.slices.iter().filter(|s| s.wide && !s.floating) {
        *bands.entry(slice.page).or_insert(0_usize) += 1;
    }
    for p in s.out {
        if bands.get(&p.page).is_some_and(|&n| p.band < n) {
            sides.owners.push(((p.item, 0), p.band));
        }
        sides.placed.push(Slice {
            item: p.item,
            page: p.page,
            column: 1,
            lines: match &items[p.item].content {
                Content::Inset(frame) => 0..frame.rows(),
                _ => 0..1,
            },
            y: p.y,
            depth: p.depth,
            wide: false,
            before: 0.,
            grid_end: false,
            floating: true,
        });
    }
    sides.used = s
        .columns
        .into_iter()
        .map(|(k, c)| (k, Depth { used: c.foot - c.top, foot: up(c.foot, grid), bottom: c.bottom }))
        .collect();
    sides.captions = s.verdict;
    sides.excess = s.excess;
    sides.limits = s.limits;
    (sides.after, sides.lost, sides.sized) = (s.after, s.lost, s.sized);
    sides
}

impl Stack<'_> {
    fn idle(&self) -> bool {
        self.figures.is_empty() && self.boxes.is_empty() && self.awaiting.is_empty()
    }

    fn side(&mut self, page: usize, band: usize) -> Option<&mut Column> {
        if self.flow.parts.contains_key(&page) || self.flow.fixed.contains_key(&page) {
            return None;
        }
        if !self.columns.contains_key(&(page, band)) {
            // A band below the first is recorded where it opens.
            let reserved = (self.wide)(page as u32);
            let top = if band == 0 { reserved.head } else { return None };
            let crossings = &self.flow.space.crossings;
            debug_assert!(crossings.is_sorted_by_key(|c| c.page));
            let first = crossings.get(crossings.partition_point(|c| c.page < page)).filter(|c| c.page == page);
            let foot = first.map_or(reserved.foot, |c| c.before);
            self.columns.insert((page, band), Column::new(top, self.height - foot));
        }
        self.columns.get_mut(&(page, band)).filter(|c| c.bottom - c.top > 0.5)
    }

    /// A box waits beside its fence, a figure for the next block.
    fn enter(&mut self, v: &Aside, closing: bool) {
        let Content::Inset(frame) = &self.items[v.item].content else {
            self.figures.push(v.item);
            return;
        };
        let after = frame.aside == Some(true) && !closing;
        let (page, band) = (self.page, self.band);
        if self.side(page, band).is_none() {
            self.boxes.push((v.item, page));
        } else if after || !self.awaiting.is_empty() {
            let (column, y) = (self.column, self.y);
            self.awaiting.push(Waiting { item: v.item, at: v.at, page, band, column, y });
        } else if !self.set(v.item, page, band, Some(self.y), Fit::Strict) {
            self.boxes.push((v.item, page));
        }
    }

    /// Words take their room at the same time as their figure.
    fn words(&mut self) {
        let page = self.page;
        let (now, later) = std::mem::take(&mut self.captions).into_iter().partition(|c: &Caption| c.page <= page);
        self.captions = later;
        for c in now {
            self.word(c);
        }
    }

    fn word(&mut self, c: Caption) {
        let grid = self.grid;
        let Some(height) = margin(&self.items[c.item]).map(|m| m.height) else { return };
        let Some(column) = self.side(c.page, c.band) else {
            self.verdict.under.insert(c.item);
            return;
        };
        if c.foot {
            let head = c.y + c.depth - height - grid;
            if column.foot > head + 0.5 || column.standing.iter().any(|s| s.1 > head + 0.5) {
                self.verdict.under.insert(c.item);
                return;
            }
            if column.bottom - head > 0.5 {
                column.cut_by = Some(c.item);
            }
            column.bottom = column.bottom.min(head).max(column.top);
        } else {
            let drop = if column.foot > c.y + 0.5 { column.foot - c.y } else { 0. };
            column.foot = column.foot.max(c.y + drop + height + grid).min(column.bottom);
            self.verdict.heads.insert(c.item, drop);
        }
    }

    /// A figure set in the text keeps its words beside it where the side
    /// column is free from its head to their foot.
    fn hang(&mut self, slice: &Slice) {
        let grid = self.grid;
        let Some(height) = margin(&self.items[slice.item]).map(|m| m.height) else { return };
        let (head, foot) = (slice.y, slice.y + height);
        if let Some(c) = self.side(slice.page, self.band)
            && c.foot <= head + 0.5
            && foot <= c.bottom + 0.5
            && !c.standing.iter().any(|s| s.1 + grid > head + 0.5 && s.0 - grid < foot - 0.5)
        {
            c.standing.push((head, foot));
        } else {
            self.verdict.under.insert(slice.item);
        }
    }

    /// What the design of a title draws in the side column keeps its place.
    fn mark(&mut self, slice: &Slice) {
        let Content::Designed(title) = &self.items[slice.item].content else { return };
        if title.marks.is_empty() {
            return;
        }
        let (left, right) = (self.across)(slice.page);
        let Some(c) = self.side(slice.page, self.band) else { return };
        for m in &title.marks {
            let (head, foot) = (slice.y + m.y, slice.y + m.bottom());
            if m.right() > left + 0.5 && m.x < right - 0.5 && foot > c.top + 0.5 && head < c.bottom - 0.5 {
                c.standing.push((head, foot));
            }
        }
    }

    fn figures(&mut self, fit: Fit, page: usize, band: usize) {
        self.words();
        if self.openers.contains(&page) {
            return;
        }
        let mut waiting: Vec<Arc<str>> = vec![];
        for item in std::mem::take(&mut self.figures) {
            let hold = self.holds.get(&item).cloned();
            let free = hold.as_ref().is_none_or(|(kind, from)| {
                // One across the page that is still to come goes first.
                let first = |c: &&Crossing| {
                    c.kind.as_ref() == Some(kind) && self.orders.get(&item).is_some_and(|o| c.order < *o)
                };
                *from <= page
                    && !waiting.contains(kind)
                    && !self.crossings.clone().take_while(|c| c.page <= page).any(|c| first(&c))
            });
            // After the text, a figure keeps behind the boxes before it.
            let place = |i: &usize| self.orders.get(i).map(|o| o.0);
            let own = place(&item).map(|at| at + usize::from(self.named.contains(&item)));
            let behind = self.draining && self.boxes.iter().any(|b| place(&b.0) < own);
            if !free || behind || !self.set(item, page, band, None, fit) {
                self.figures.push(item);
                waiting.extend(hold.map(|h| h.0));
            }
        }
    }

    fn turn_to(&mut self, page: usize) {
        while self.page < page {
            self.page += 1;
            (self.band, self.column, self.y) = (0, 0, 0.);
            self.open(self.page);
        }
    }

    /// The objects across the page that are due take the foot of the side
    /// column, if what stands in it leaves them room.
    fn cross(&mut self, due: impl Fn(&Crossing) -> bool) {
        while let Some(c) = self.crossings.next_if(|c| due(c)) {
            self.turn_to(c.page);
            let later = |i: &usize| self.orders.get(i).is_some_and(|o| *o > c.order);
            let (later, sooner) = std::mem::take(&mut self.figures).into_iter().partition(later);
            self.figures = sooner;
            self.figures(Fit::Strict, self.page, self.band);
            self.figures.extend::<Vec<_>>(later);
            let held = c.before > 0. || (self.wide)(c.page as u32).head > 0. || self.filled.contains(&c.page);
            let least = if held { super::seats::LEAST_TEXT * self.grid } else { 0. };
            let bottom = self.height - c.foot;
            let Some(column) = self.side(c.page, c.band) else { continue };
            let free = column.bottom - column.foot - least;
            if column.bottom - bottom > free + EPS {
                self.limits.push(((c.item, c.page as u32), free));
            } else {
                column.bottom = bottom.max(column.top);
            }
        }
    }

    fn advance(&mut self, slice: &Slice) {
        self.turn_to(slice.page);
        self.hang(slice);
        self.mark(slice);
        let style = &self.items[slice.item].style;
        let mut y = slice.y + slice.depth + self.flow.gap(slice);
        if slice.wide {
            let bottom = match self.side(self.page, self.band) {
                Some(c) => {
                    let bottom = c.bottom;
                    c.bottom = slice.y.max(c.top);
                    bottom
                }
                None => self.height - (self.wide)(self.page as u32).foot,
            };
            match self.items[slice.item].content {
                Content::Designed(_) => {}
                Content::Display(_) => y += self.embed,
                _ => y = up(y, self.grid),
            }
            self.band += 1;
            self.columns.insert((self.page, self.band), Column::new(y, bottom));
        } else if let Content::Display(d) = &self.items[slice.item].content
            && d.floating.is_none()
        {
            y = y.max(slice.y + d.depth + self.embed);
        } else if !slice.grid_end {
            y += style.after.max(0.);
        }
        self.column = slice.column;
        self.y = y;
    }

    fn open(&mut self, page: usize) {
        self.words();
        while let Some(&(item, _)) = self.boxes.first() {
            if !self.set(item, page, 0, None, Fit::Fresh) {
                break;
            }
            self.boxes.remove(0);
        }
        self.figures(Fit::Fresh, page, 0);
    }

    /// Set the boxes that wait for the text after their fence, level with
    /// that text if it went on in another column.
    fn settle(&mut self) {
        for w in std::mem::take(&mut self.awaiting) {
            let (mut page, mut band, mut y) = (w.page, w.band, w.y);
            if matches!(&self.items[w.item].content, Content::Inset(f) if f.aside == Some(true)) {
                let at = self.flow.reach(self.regular, w.at, false);
                if let Some(first) = self.flow.text_from(self.regular, at).filter(|s| !s.wide)
                    && (first.page, first.column) != (w.page, w.column)
                {
                    (page, y) = (first.page, first.y);
                    band =
                        self.flow.slices[..at].iter().rev().take_while(|s| s.page == page).filter(|s| s.wide).count();
                }
            }
            if self.set(w.item, page, band, Some(y), Fit::Strict) {
                continue;
            }
            if !(page + 1..=self.page).any(|p| self.set(w.item, p, 0, None, Fit::Fresh)) {
                self.boxes.push((w.item, self.page));
            }
        }
    }

    /// The end of a run of text. What still waits takes the room its pages
    /// have left, and then pages of its own.
    fn close(&mut self, index: usize, opened: &mut Vec<usize>) {
        self.settle();
        self.cross(|c| c.at <= index);
        self.figures(Fit::Strict, self.page, self.band);
        while let Some(&(item, from)) = self.boxes.first() {
            let free = (from + 1..=self.page)
                .flat_map(|p| (0..8).map(move |b| (p, b)))
                .filter(|k| k.1 == 0 || self.columns.contains_key(k))
                .collect::<Vec<_>>();
            if !free.into_iter().any(|(p, b)| self.set(item, p, b, None, Fit::Strict)) {
                break;
            }
            self.boxes.remove(0);
        }
        // Figures without text around them still have their words here.
        self.draining = true;
        while !self.idle() || !self.captions.is_empty() {
            let before = self.out.len();
            self.page += 1;
            (self.band, self.column, self.y) = (0, 0, 0.);
            self.open(self.page);
            self.after.extend(self.out[before..].iter().map(|p| (p.item, p.page)));
            if self.out.len() > before {
                opened.push(self.page);
            } else if self.captions.is_empty()
                && !self.figures.iter().any(|i| self.holds.get(i).is_some_and(|h| h.1 > self.page))
            {
                break;
            }
        }
        self.draining = false;
        let boxes = std::mem::take(&mut self.boxes).into_iter().map(|b| b.0);
        self.lost.extend(boxes.chain(std::mem::take(&mut self.figures)));
    }

    fn set(&mut self, item: usize, page: usize, band: usize, beside: Option<f64>, fit: Fit) -> bool {
        let (grid, height) = (self.grid, self.height);
        let items = self.items;
        let entry = &items[item];
        let mut depth = entry.height();
        let boxed = matches!(entry.content, Content::Inset(_));
        let below = if boxed { grid.max(entry.style.after) } else { grid };
        let Some(c) = self.side(page, band) else { return false };
        let (top, bottom, foot, cut_by) = (c.top, c.bottom, c.foot, c.cut_by);
        let standing = !c.standing.is_empty();
        let free = bottom - foot;
        let raw = beside.map_or(foot, |y| y.max(foot));
        let mut y = c.clear(up(raw, grid), depth, below, grid);
        // The gap below is owed only to what follows a box.
        let over = |y: f64, depth: f64| y - foot + depth + if boxed { 0. } else { below } - free;
        if over(y, depth) > EPS && raw > foot + 0.5 {
            // Beside its text the box runs off the column. Slide it up to
            // the lowest place that holds it.
            let low = ((bottom - depth + EPS) / grid).floor() * grid;
            if low >= foot - EPS && c.clear(low, depth, below, grid) == low {
                y = low;
            }
        }
        let mut small = None;
        if over(y, depth) > EPS {
            let short = bottom - top < height - 0.5;
            let last = fit == Fit::Fresh && foot <= top + 0.5 && !standing && !(short && depth <= height + EPS);
            // A picture is reduced to the room of any slot when it may, and
            // to that of the column that has to take it.
            if let Content::Display(d) = &entry.content
                && let Some(picture) = d.picture_fit.as_ref().filter(|p| p.shrink().is_some_and(|s| s.any || last))
            {
                let head = |d: &crate::layout::Display| c.clear(up(raw, grid), d.depth, below, grid);
                let found = picture.shrunk(d, |d| over(head(d), d.depth)).ok().flatten();
                if let Some((d, _)) = found.filter(|(_, fits)| *fits || last) {
                    (y, depth) = (head(&d), d.depth);
                    small = Some(Arc::new(Item { content: Content::Display(d), ..entry.clone() }));
                }
            }
        }
        if over(y, depth) > EPS {
            let short = bottom - top < height - 0.5;
            if fit == Fit::Strict || foot > top + 0.5 || standing || short && depth <= height + EPS {
                return false;
            }
            self.verdict.forced.extend(cut_by);
            let over = y - foot + depth - free;
            if boxed && over > 0.5 {
                self.excess.push((item, over));
            }
        }
        self.sized.extend(small.map(|small| (item, small)));
        let c = self.side(page, band).expect("side column");
        c.foot = (y + depth + below).min(bottom);
        self.filled.insert(page);
        self.out.push(Placed { item, page, band, y, depth });
        true
    }
}

impl Space {
    /// Depth that the objects as wide as the page take at its foot.
    pub(in crate::layout::flow) fn foot_across(&self, page: u32) -> f64 {
        self.beside.get(&page).map_or(0., |b| b.foot)
    }
    /// Consumed depth of the side column of a band.
    pub(in crate::layout::flow) fn beside(&self, page: usize, band: usize) -> f64 {
        self.sides.get(&(page, band)).map_or(0., |d| d.used)
    }
    /// Foot of what the side column of a band holds, if it holds anything.
    pub(in crate::layout::flow) fn side_foot(&self, page: u32, band: usize) -> Option<f64> {
        self.sides.get(&(page as usize, band)).filter(|d| d.used > 0.5).map(|d| d.foot)
    }
    /// Head and foot of the side column, and the depth between them.
    pub(in crate::layout::flow) fn side_area(&self, page: u32, band: usize, depth: f64) -> (f64, f64) {
        let b = self.beside.get(&page).copied().unwrap_or_default();
        let bottom = self.sides.get(&(page as usize, band)).map_or(f64::INFINITY, |d| d.bottom);
        (b.head, (depth - b.head - b.foot).min(bottom - b.head).max(0.))
    }
}

impl Floats {
    /// Choose how each figure is described before the next placement.
    pub(super) fn describe(&self, items: &mut [Item], verdict: &Verdict) {
        for &i in &self.margins {
            if let Content::Display(d) = &mut items[i].content
                && let Some(margin) = d.margin.clone()
            {
                margin.set(d, (!verdict.under.contains(&i)).then(Corner::default));
            }
        }
    }

    /// Move the words to the side column of the sheet their figure is on.
    pub(super) fn hang(&self, plan: &Geometry<'_>, items: &mut [Item], flow: &Pagination, verdict: &Verdict) {
        for slice in &flow.slices {
            if self.margins.binary_search(&slice.item).is_err() || verdict.under.contains(&slice.item) {
                continue;
            }
            let slots = plan.styles.page.slots(slice.page, plan.styles.body.rtl);
            let item = &mut items[slice.item];
            let Some(side) = slots.get(1) else { continue };
            let left = widths::frame(&slots, slice, item).x;
            if let Content::Display(d) = &mut item.content
                && let Some(margin) = d.margin.clone()
            {
                let inner = if let Some(Frame::Narrow { offset, .. }) = d.frame { offset } else { 0. };
                let head = verdict.heads.get(&slice.item).copied();
                let foot = slice.floating && head.is_none();
                let corner = Corner { x: side.x - left - inner, y: head.unwrap_or(0.) + margin.top(foot) };
                margin.set(d, Some(corner));
            }
        }
    }
}
