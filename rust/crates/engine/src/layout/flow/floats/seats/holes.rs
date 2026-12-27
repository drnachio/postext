//! Lines keep clear of the holes that a die cuts in their page. A hole is
//! known before anything stands on the page, and it takes the lines beside
//! it as an object does, from the side of the column that it is nearer.
use super::{FlowCursor, Item, Live, Seats, beside::Beside};
use crate::{
    Rect, Transform,
    layout::{
        Plan,
        beside::Wrap,
        leaves::{Dice, Die},
    },
    paint::outline,
    vdt::DieHole,
};
use std::sync::Arc;

/// Bands that the shape of a hole is cut into.
const BANDS: f64 = 48.;

/// What the dies of the book ask of a run of pages.
pub(in crate::layout::flow) struct Holes {
    dice: Dice,
    /// Pages of the book before the first one. Its leaves count them.
    before: usize,
    /// The columns of a front and of a back, on the axes of the flow.
    columns: [Vec<Rect>; 2],
    axes: Transform,
    /// The die in force from an item on, where that changes.
    runs: Vec<(usize, Option<Arc<Die>>)>,
}

impl Holes {
    pub fn read(plan: &Plan<'_>, items: &[Item]) -> Option<Self> {
        let dice = Dice::read(plan.styles).filter(Dice::wraps)?;
        let page = &plan.styles.page;
        let axes = page.page_to_flow(page.trim());
        let columns = [0, 1]
            .map(|n| page.frames(n + page.before % 2, plan.styles.body.rtl).iter().map(|f| axes.bounds(*f)).collect());
        let mut runs: Vec<(usize, Option<Arc<Die>>)> = vec![];
        if plan.outline.fences.cuts() {
            for (i, item) in items.iter().enumerate() {
                let die = plan.outline.fences.die(item.id).and_then(|id| dice.find(id));
                let last = runs.last().and_then(|(_, d)| d.as_ref());
                if last.map(|d| &d.id) != die.map(|d| &d.id) {
                    runs.push((i, die.cloned()));
                }
            }
        }
        (!runs.is_empty() || dice.on_pages()).then_some(Self { dice, before: page.before, columns, axes, runs })
    }

    fn die(&self, index: usize) -> Option<&Arc<Die>> {
        let n = self.runs.partition_point(|(from, _)| *from <= index);
        self.runs[n.checked_sub(1)?].1.as_ref()
    }
}

/// A die in force on a page, with that page.
pub(super) type Placed = (usize, Arc<Die>);

impl Live {
    /// Item `index` comes to the open band. The first one of a page tells
    /// what cuts it, unless the pages of the die are listed.
    pub fn pierce(&mut self, seats: &Seats<'_>, index: usize) {
        let (Some(holes), Some(page)) = (seats.holes, self.sheet.page.filter(|_| !self.sheet.closed)) else { return };
        let (page, band) = (page as usize + holes.before, self.sheet.band);
        let depth = self.sheet.cut.unwrap_or(f64::INFINITY).min(self.sheet.height.unwrap_or(seats.height));
        let place = Some((page, band, depth));
        if self.sheet.pierced == place {
            return;
        }
        // A band that is cut elsewhere meets other holes.
        self.sheet.beside.retain(|b| !b.pierces(b.column()));
        let dies = &mut self.sheet.dies;
        dies.retain(|(at, die)| at / 2 + die.leaves > page / 2);
        if let Some(die) = holes.die(index).filter(|_| dies.iter().all(|(at, _)| *at != page)) {
            dies.push((page, die.clone()));
        }
        self.sheet.pierced = place;
        for hole in holes.dice.holes(page, usize::MAX, dies.iter().cloned()).holes.iter().filter(|h| h.clearance > 0.) {
            self.avoid(seats, holes, page, depth, hole);
        }
    }

    /// The text comes to a column. One with a hole beside its text keeps its
    /// own length. What a float covers is not beside the text.
    pub fn reach(&mut self, seats: &Seats<'_>, column: u32) {
        if seats.holes.is_none() {
            return;
        }
        let Some(c) = self.sheet.columns.get(column as usize) else { return };
        let room = (self.sheet.top + c.head, self.edge(seats, column as usize));
        if let Some(page) = self.sheet.page
            && self.sheet.beside.iter().any(|b| b.pierces(column as usize) && b.meets(room))
        {
            self.sheet.space.shaped.insert((page, self.sheet.band, column));
        }
    }

    /// The author ended the page. What is left of it does not
    /// count as used, with a hole or without.
    pub fn broken(&mut self) {
        self.sheet.beside.retain(|b| !b.pierces(b.column()));
        self.sheet.broken = true;
    }

    fn avoid(&mut self, seats: &Seats<'_>, holes: &Holes, page: usize, depth: f64, hole: &DieHole) {
        let path = outline::transformed(&hole.path, holes.axes);
        let Some(bounds) = outline::hull(&path) else { return };
        let shape = outline::polygons(&path);
        let gap = hole.clearance;
        let grown = bounds.expand(gap);
        // The head of a page of vertical text changes with its margins.
        let columns = &holes.columns[page % 2];
        let origin = columns.first().map_or(seats.origin, |c| c.y);
        let (top, bottom) = (origin + self.sheet.top, origin + depth);
        if grown.bottom() <= top || grown.y >= bottom {
            return;
        }
        for (column, frame) in columns.iter().enumerate() {
            if grown.right() <= frame.x || grown.x >= frame.right() {
                continue;
            }
            let (start, end) = (grown.right() - frame.x, frame.right() - grown.x);
            let width = start.min(end).clamp(0., frame.width);
            let step = (bounds.height / BANDS).max(1.);
            let rows = (bounds.height / step - 1e-6).ceil().max(0.) as usize;
            let bands: Arc<[Rect]> = (0..rows)
                .filter_map(|n| {
                    let y = bounds.y + n as f64 * step;
                    let foot = (y + step).min(bounds.bottom());
                    let [left, right] = outline::extent(&shape, (y, foot))?;
                    Some(Rect::new(left - frame.x, y - origin, right - left, foot - y).expand(gap))
                })
                .collect();
            let wrap = Arc::new(Wrap::hole(start > end, width, gap));
            let bands = Some(bands).filter(|b| !b.is_empty());
            self.sheet.beside.push(Beside::hole(column, (grown.y - origin, grown.height), wrap, bands));
        }
    }

    /// The same for an item that the paginator does not place by itself.
    pub fn meets(&mut self, seats: &Seats<'_>, index: usize, item: &Item, cursor: &mut FlowCursor) {
        if seats.holes.is_none() {
            return;
        }
        self.pierce(seats, index);
        self.reach(seats, cursor.col_index);
        if !super::runs(item) {
            self.clear_beside(seats, cursor);
        }
    }
}
