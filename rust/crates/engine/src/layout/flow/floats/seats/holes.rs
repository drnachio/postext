//! Lines keep clear of the holes that a die cuts in their page. A hole is
//! known before anything stands on the page, and it takes the lines beside
//! it as an object does, from the side of the column that it is nearer.
use super::{
    Content, FlowCursor, Item, Live, Seats,
    beside::{Beside, undivided},
};
use crate::{
    Rect, Transform,
    layout::{
        Plan,
        beside::Wrap,
        flow::panels,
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
    /// The text of a part page, where the columns have another measure.
    part: Option<[Rect; 2]>,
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
        let part = crate::layout::flow::others::sheet(plan.styles, items)
            .map(|sheet| [0, 1].map(|n| axes.bounds(sheet.content_area(n + page.before % 2))));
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
        (!runs.is_empty() || dice.on_pages()).then_some(Self { dice, before: page.before, columns, part, axes, runs })
    }

    fn die(&self, index: usize) -> Option<&Arc<Die>> {
        let n = self.runs.partition_point(|(from, _)| *from <= index);
        self.runs[n.checked_sub(1)?].1.as_ref()
    }

    /// The text column of a page of a book that opens a part.
    fn part(&self, page: usize) -> Option<&Rect> {
        self.part.as_ref().map(|sides| &sides[page % 2])
    }

    /// What a hole takes from the columns of a band between two depths.
    fn avoid(
        &self,
        seats: &Seats<'_>,
        (page, part): (usize, bool),
        (top, depth): (f64, f64),
        hole: &DieHole,
        out: &mut Vec<Beside>,
    ) {
        let path = outline::transformed(&hole.path, self.axes);
        let Some(bounds) = outline::hull(&path) else { return };
        let shape = outline::polygons(&path);
        let gap = hole.clearance;
        let grown = bounds.expand(gap);
        // The head of a page of vertical text changes with its margins.
        let part = self.part(page).filter(|_| part);
        let columns = part.map_or(&self.columns[page % 2][..], std::slice::from_ref);
        let origin = columns.first().map_or(seats.origin, |c| c.y);
        let (top, bottom) = (origin + top, origin + depth);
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
            out.push(Beside::hole(column, (grown.y - origin, grown.height), wrap, bands));
        }
    }
}

/// The room of a hole in a column, with its gap around it.
pub(super) struct Block {
    pub room: Rect,
    pub gap: f64,
    /// What the lines beside it lose on each side of the column.
    pub sides: [f64; 2],
    /// The width of the column.
    pub across: f64,
}

impl Block {
    /// Whether it takes some of the depth and of the width of an area.
    fn meets(&self, area: Rect, gap: f64) -> bool {
        let own = self.room;
        own.y + gap < area.bottom() - 0.01
            && own.bottom() - gap > area.y + 0.01
            && own.x + gap < area.right() - 0.01
            && own.right() - gap > area.x + 0.01
    }

    /// Whether more than one line between it and a wrapped object at `y` is
    /// too short. The object goes under it then, as one that it touches.
    fn squeezes(&self, wrap: &Wrap, y: f64, (column, grid): (f64, f64)) -> bool {
        if self.room.bottom() <= y + grid + 0.01 {
            return false;
        }
        let mut sides = self.sides;
        let own = &mut sides[usize::from(wrap.end)];
        *own = own.max(wrap.width);
        column - sides[0] - sides[1] + 0.01 < wrap.least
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
            holes.avoid(seats, (page, self.sheet.part), (self.sheet.top, depth), hole, &mut self.sheet.beside);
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

    /// The text goes on under the objects beside the cursor. If its next line
    /// has no room there, it goes down to the first foot after which the line
    /// has it, and runs on beside what is deeper. `line` is the height of the
    /// line and the room that it needs.
    pub fn send_under(&mut self, seats: &Seats<'_>, cursor: &mut FlowCursor, line: Option<(f64, f64)>) {
        let column = cursor.col_index as usize;
        let Some((c, (leading, room))) = self.sheet.columns.get(column).zip(line) else {
            return self.clear_beside(seats, cursor, None);
        };
        let origin = self.sheet.top + c.head;
        let width = self.measure(seats, column);
        let has_room = |y: f64| {
            let [start, end] = self.insets(seats, cursor.col_index, y, leading).first().copied().unwrap_or_default();
            width - start - end >= room
        };
        // Where each object that takes room from the text begins and ends.
        let own = self.sheet.beside.iter().filter(|b| b.column() == column);
        let spans = own.filter_map(|b| b.span()).map(|(from, foot)| (from - origin, foot - origin)).collect::<Vec<_>>();
        let mut y = cursor.used_height + cursor.owed(false);
        let mut fits = has_room(y);
        while !fits {
            let beside = spans.iter().filter(|(from, foot)| *from < y + leading - 0.01 && *foot > y + 0.01);
            // An object at the foot of the column has nothing under it.
            let Some(foot) = beside.map(|s| s.1).reduce(f64::min).filter(|foot| foot.is_finite()) else { break };
            y = foot;
            fits = has_room(y);
        }
        if y > cursor.used_height + cursor.owed(false) + 0.01 {
            (cursor.used_height, cursor.pending_spacing, cursor.exact_spacing) = (y, 0., None);
        }
        if !fits {
            return self.clear_beside(seats, cursor, None);
        }
        self.sheet.beside.retain(|b| b.column() != column || b.span().is_none_or(|(_, foot)| foot - origin > y + 0.01));
        if let Some(page) = self.sheet.page {
            self.sheet.space.under.insert((page, self.sheet.band, cursor.col_index), origin + y);
        }
    }

    /// The same for an item that the paginator does not place by itself.
    pub fn meets(&mut self, seats: &Seats<'_>, index: usize, (item, cut): (&Item, bool), cursor: &mut FlowCursor) {
        if seats.holes.is_none() {
            return;
        }
        self.pierce(seats, index);
        self.reach(seats, cursor.col_index);
        if !super::runs(item) {
            self.clear_beside(seats, cursor, Some((item, cut)));
        }
    }

    /// The measure of the text in a column of the open page.
    pub(super) fn measure(&self, seats: &Seats<'_>, column: usize) -> f64 {
        let part = seats.holes.filter(|_| self.sheet.part).and_then(|h| h.part(0));
        part.map_or(seats.widths[column], |own| own.width)
    }

    fn holes(&self, seats: &Seats<'_>, column: usize) -> Vec<Block> {
        let width = self.measure(seats, column);
        self.sheet.beside.iter().filter(|b| b.pierces(column)).map(|b| b.block(width)).collect()
    }

    /// The place under the cursor that is clear of holes, and whether the
    /// column holds the block there.
    pub(super) fn lands(&self, seats: &Seats<'_>, item: &Item, cursor: &FlowCursor) -> (f64, bool) {
        let column = cursor.col_index as usize;
        let origin = self.sheet.top + self.sheet.columns[column].head;
        let holes = self.holes(seats, column);
        stand(seats, item, &self.headed_at(cursor), &holes, origin, self.depth(seats, cursor.col_index, false))
    }

    /// The cursor under a box that is no block of the text. There is no
    /// margin there, as at the head of a column.
    fn headed_at(&self, cursor: &FlowCursor) -> FlowCursor {
        let blocks_in_col = if self.unread(cursor.col_index) { 0 } else { cursor.blocks_in_col };
        FlowCursor { blocks_in_col, ..*cursor }
    }

    /// The first hole that takes room from a box that can be cut, between two
    /// depths of its column.
    pub fn parting(
        &mut self,
        seats: &Seats<'_>,
        (index, item): (usize, &Item),
        column: u32,
        (from, to): (f64, f64),
    ) -> Option<[f64; 2]> {
        seats.holes.as_ref()?;
        self.pierce(seats, index);
        self.reach(seats, column);
        let column = column as usize;
        let width = self.measure(seats, column);
        let origin = self.sheet.top + self.sheet.columns[column].head;
        let [start, end] = extent(seats, item, width);
        let own = Rect::new(start, origin + from, end - start, to - from);
        let holes = self.holes(seats, column).into_iter().filter(|h| h.meets(own, h.gap));
        let first = holes.min_by(|a, b| a.room.y.total_cmp(&b.room.y))?;
        Some([first.room.y - origin, first.room.bottom() - origin])
    }

    /// Whether a box that can be cut begins in its column, whose last title
    /// ends at the cursor: whole and clear of holes, or with the rows above
    /// the first hole. `cuts` tells whether some rows end within a depth.
    pub fn begins(&self, seats: &Seats<'_>, item: &Item, cursor: &FlowCursor, cuts: impl Fn(f64) -> bool) -> bool {
        if seats.holes.is_none() || self.lands(seats, item, cursor).1 {
            return true;
        }
        let column = cursor.col_index as usize;
        let origin = self.sheet.top + self.sheet.columns[column].head;
        let snap = matches!(&item.content, Content::Inset(f) if f.snap_top);
        let y = panels::origin(*cursor, item.style.before, snap, seats.grid);
        let own = area(seats, item, self.measure(seats, column), origin + y);
        let holes = self.holes(seats, column);
        let first = holes.iter().filter(|h| h.meets(own, h.gap)).map(|h| h.room.y).reduce(f64::min);
        first.is_none_or(|top| cuts(top - origin - y))
    }

    /// Where a block that is not cut goes in its column, so that it covers
    /// no hole. None if it stays where the cursor is: it meets none, or no
    /// room under them holds it.
    pub(super) fn sinks(&self, seats: &Seats<'_>, item: &Item, cursor: &FlowCursor) -> Option<f64> {
        let (used, fits) = self.lands(seats, item, cursor);
        if fits {
            return (used > cursor.used_height + 0.01).then_some(used);
        }
        let column = cursor.col_index as usize;
        let origin = self.sheet.top + self.sheet.columns[column].head;
        let holes = self.holes(seats, column);
        // Under text, the room beside a hole counts as used. A designed title
        // as deep as its page takes what is left under the hole: its design
        // hangs from the page.
        let designed = matches!(&item.content, Content::Designed(_));
        let at = origin + cursor.used_height + 0.01;
        let beside = holes.iter().filter(|h| h.room.y < at && h.room.bottom() > at);
        beside.map(|h| h.room.bottom() - origin).reduce(f64::max).filter(|_| designed || cursor.blocks_in_col > 0)
    }

    /// Whether a block leaves its column because a hole takes its room. At the
    /// head of the column, another one of this page or of the next must have
    /// that room. There a title counts with the `run` that stays with it and
    /// with the `least` room for the text after that, if some column has both.
    pub fn yields(
        &self,
        seats: &Seats<'_>,
        index: usize,
        (run, least): (&[Item], f64),
        cursor: &FlowCursor,
        other: impl Fn(usize, (u32, u32)) -> Option<Arc<Item>>,
    ) -> bool {
        let column = cursor.col_index as usize;
        let own = other(0, (cursor.page_index, cursor.col_index));
        let item = own.as_deref().unwrap_or(&run[0]);
        if seats.holes.is_none() || self.sheet.page.is_none() || !undivided(item) {
            return false;
        }
        if cursor.blocks_in_col > 0 {
            let (used, fits) = self.lands(seats, item, cursor);
            return !fits && used > cursor.used_height + 0.01;
        }
        let here = self.holes(seats, column);
        let leaves = |run: &[Item], least: f64| {
            let (origin, depth) = self.span_of(seats, column);
            let at = (cursor.page_index, cursor.col_index);
            !here.is_empty()
                && holds(seats, (run, least), at, (&here, origin, depth), &other) == Holds::Pierced
                && self.elsewhere(seats, index, (run, least), column, &other)
        };
        leaves(run, least) || (run.len() > 1 || least > 0.) && leaves(&run[..1], 0.)
    }

    /// Whether no column holds a table clear of holes, neither this one at the
    /// cursor nor another one of this page or of the next. It is cut then.
    pub fn obstructed(
        &self,
        seats: &Seats<'_>,
        (index, item): (usize, &Item),
        cursor: &FlowCursor,
        other: impl Fn(usize, (u32, u32)) -> Option<Arc<Item>>,
    ) -> bool {
        if seats.holes.is_none() || self.sheet.page != Some(cursor.page_index) {
            return false;
        }
        let (used, fits) = self.lands(seats, item, cursor);
        let run = std::slice::from_ref(item);
        !fits
            && used > cursor.used_height + 0.01
            && !self.elsewhere(seats, index, (run, 0.), cursor.col_index as usize, &other)
    }

    /// The head of a column in its page, and its depth.
    fn span_of(&self, seats: &Seats<'_>, column: usize) -> (f64, f64) {
        (self.sheet.top + self.sheet.columns[column].head, self.depth(seats, column as u32, false))
    }

    /// Whether a column after `column`, or one of the next page, holds some
    /// blocks clear of holes.
    fn elsewhere(
        &self,
        seats: &Seats<'_>,
        index: usize,
        run: (&[Item], f64),
        column: usize,
        other: &impl Fn(usize, (u32, u32)) -> Option<Arc<Item>>,
    ) -> bool {
        let (Some(holes), Some(open)) = (seats.holes, self.sheet.page) else { return false };
        let whole = |at: (u32, usize), blocks: &[Block], (origin, depth): (f64, f64)| {
            holds(seats, run, (at.0, at.1 as u32), (blocks, origin, depth), other) == Holds::Whole
        };
        if (column + 1..seats.columns).any(|c| whole((open, c), &self.holes(seats, c), self.span_of(seats, c))) {
            return true;
        }
        let page = open as usize + 1 + holes.before;
        let mut dies = self.sheet.dies.clone();
        dies.extend(holes.die(index).map(|die| (page, die.clone())));
        dies.retain(|(at, die)| at / 2 + die.leaves > page / 2);
        let mut found = vec![];
        for hole in holes.dice.holes(page, usize::MAX, dies.into_iter()).holes.iter().filter(|h| h.clearance > 0.) {
            holes.avoid(seats, (page, false), (0., seats.height), hole, &mut found);
        }
        (0..seats.columns).any(|c| {
            let own = found.iter().filter(|b| b.column() == c).map(|b| b.block(seats.widths[c])).collect::<Vec<_>>();
            whole((open + 1, c), &own, (0., seats.height))
        })
    }
}

/// How a column takes some blocks from its head on.
#[derive(PartialEq)]
enum Holds {
    Whole,
    /// It does not hold them, and a hole is in their way.
    Pierced,
    Short,
}

/// Whether a column, with its holes, its head in the page and its depth,
/// holds the blocks of a run one under the other and some room after them.
fn holds(
    seats: &Seats<'_>,
    (run, least): (&[Item], f64),
    at: (u32, u32),
    (holes, origin, depth): (&[Block], f64, f64),
    other: &impl Fn(usize, (u32, u32)) -> Option<Arc<Item>>,
) -> Holds {
    let mut head = FlowCursor { col_index: at.1, ..FlowCursor::default() };
    let width = across(seats, at.1, holes);
    let mut pierced = false;
    let mut fits = true;
    for (n, block) in run.iter().enumerate() {
        let own = other(n, at);
        let block = own.as_deref().unwrap_or(block);
        let (used, whole) = stand(seats, block, &head, holes, origin, depth);
        if used > head.used_height + 0.01 {
            (head.used_height, head.pending_spacing, head.exact_spacing) = (used, 0., None);
            pierced = true;
        }
        if !whole {
            fits = false;
            break;
        }
        let snap = matches!(&block.content, Content::Inset(f) if f.snap_top);
        let y = panels::origin(head, block.style.before, snap, seats.grid);
        let foot = y + area(seats, block, width, y).height;
        head = panels::after(head, (block, block.style.snap), foot, seats.grid, depth).0;
        // A title right under another one does not begin at a grid line.
        if run.get(n + 1).is_some_and(|next| matches!(next.role, crate::vdt::Role::Heading(_))) {
            (head.used_height, head.pending_spacing) = (foot, block.style.after);
        }
    }
    match fits && head.used_height + head.pending_spacing + least <= depth + 0.01 {
        true => Holds::Whole,
        false if pierced => Holds::Pierced,
        false => Holds::Short,
    }
}

/// The place of a block across its column.
fn extent(seats: &Seats<'_>, item: &Item, width: f64) -> [f64; 2] {
    if let Some(wrap) = item.wrap() {
        let own = wrap.width - wrap.gap;
        return if wrap.end { [width - own, width] } else { [0., own] };
    }
    match &item.content {
        Content::Text { paragraph, .. } if !seats.mirrored && !item.style.rtl && rebroken(item, width).is_none() => {
            let ends = paragraph.lines.iter().map(|l| [l.offset, l.offset + l.natural]);
            ends.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]).unwrap_or_default()
        }
        _ => [0., width],
    }
}

/// Whether a hole takes room from a block. Each line of a title counts with
/// its own words.
fn covers(hole: &Block, item: &Item, own: Rect, width: f64) -> bool {
    match &item.content {
        Content::Text { paragraph, .. } if (own.x > 0. || own.width > 0.) && rebroken(item, width).is_none() => {
            let step = own.height / paragraph.lines.len().max(1) as f64;
            paragraph.lines.iter().enumerate().any(|(n, line)| {
                let line = Rect::new(own.x.max(line.offset), own.y + n as f64 * step, line.natural, step);
                hole.meets(line, hole.gap)
            })
        }
        _ => hole.meets(own, hole.gap),
    }
}

/// The lines of a title that was set for a wider column, counted from the
/// length of its words. It is broken again when it stands there.
fn rebroken(item: &Item, width: f64) -> Option<usize> {
    let Content::Text { paragraph, .. } = &item.content else { return None };
    let own = paragraph.lines.iter().map(|l| l.natural);
    if width <= 0. || own.clone().all(|w| w <= width + 0.01) {
        return None;
    }
    Some(((own.sum::<f64>() / width).ceil() as usize).max(paragraph.lines.len()))
}

/// The width of a column with some holes.
fn across(seats: &Seats<'_>, column: u32, holes: &[Block]) -> f64 {
    holes.first().map_or(seats.widths[column as usize], |h| h.across)
}

/// The area of a block `y` below the head of the page.
fn area(seats: &Seats<'_>, item: &Item, width: f64, y: f64) -> Rect {
    let [start, end] = extent(seats, item, width);
    let lines = rebroken(item, width).unwrap_or_else(|| item.lines()).max(1);
    Rect::new(start, y, end - start, item.height() * lines as f64)
}

/// A picture may stand over a hole. A block with words may not.
fn worded(item: &Item) -> bool {
    !matches!(&item.content, Content::Display(_)) || matches!(item.role, crate::vdt::Role::Table)
}

/// The cursor for a block that keeps clear of the holes of its column, and
/// whether the column holds it there. A block goes under a hole that the
/// cursor is beside, unless it is wrapped and stands clear of it.
fn stand(seats: &Seats<'_>, item: &Item, cursor: &FlowCursor, holes: &[Block], origin: f64, room: f64) -> (f64, bool) {
    let mut at = *cursor;
    let column = (across(seats, cursor.col_index, holes), seats.grid);
    loop {
        let snap = matches!(&item.content, Content::Inset(f) if f.snap_top);
        let y = panels::origin(at, item.style.before, snap, seats.grid);
        let own = area(seats, item, column.0, origin + y);
        let used = origin + at.used_height + 0.01;
        let meets = |h: &&Block| {
            let beside = h.room.y < used && h.room.bottom() > used;
            // Lines that are too short do not send it out of its column.
            let under = |w: &Wrap| h.room.bottom() + own.height <= room + 0.01 && h.squeezes(w, own.y, column);
            beside && item.wrap().is_none_or(|w| h.meets(own, 0.) || under(w))
                || worded(item) && covers(h, item, own, column.0)
        };
        let Some(hole) = holes.iter().find(meets) else {
            return (at.used_height, y + own.height <= room + 0.01);
        };
        at.used_height = hole.room.bottom() - origin;
        (at.pending_spacing, at.exact_spacing) = (0., None);
    }
}
