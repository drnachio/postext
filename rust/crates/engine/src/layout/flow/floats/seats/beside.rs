//! Lines that run beside an object. The object takes its place as any other,
//! with the whole band of its column. When the next text can run beside it,
//! the column gets that band back and the lines that meet it are set short.
//! Everything else goes on under the object, or ends the column above it.
use super::{Column, FlowCursor, Item, Live, Seats, Slot};
use crate::{Rect, layout::beside::Wrap, vdt::Role};
use std::sync::Arc;

/// Space that the lines from one of a paragraph on lose at each end.
pub(in crate::layout::flow) type Insets = Vec<[f64; 2]>;

/// The outline of a picture. None for its whole box.
type Bands = Option<Arc<[Rect]>>;

/// Lines of room that let a block open its column under a box.
const LEAST_ROOM: f64 = 6.;

#[derive(Clone, Copy, PartialEq)]
enum State {
    /// In the text, with the whole band. The cursor stands under it.
    Under(f64),
    /// At the head or the foot of a column that does not run beside it yet.
    Head(f64),
    Foot(f64),
    /// The text runs beside it.
    OpenHead,
    OpenFoot(f64),
    /// A hole in the page, wherever the text has got to.
    Hole,
}

#[derive(Clone)]
pub(super) struct Beside {
    column: usize,
    /// Place and depth of its band on the page.
    y: f64,
    depth: f64,
    /// Where the object itself ends on the page.
    foot: f64,
    wrap: Arc<Wrap>,
    bands: Bands,
    /// A box, which is no block of the text.
    boxed: bool,
    state: State,
}

impl Beside {
    pub fn hole(column: usize, (y, depth): (f64, f64), wrap: Arc<Wrap>, bands: Bands) -> Self {
        Self { column, y, depth, foot: y + depth, wrap, bands, boxed: false, state: State::Hole }
    }

    pub fn column(&self) -> usize {
        self.column
    }

    pub fn pierces(&self, column: usize) -> bool {
        self.column == column && self.state == State::Hole
    }

    /// What it takes from the foot of a column whose text runs beside it.
    pub fn held(&self, column: usize) -> f64 {
        match self.state {
            State::OpenFoot(need) if self.column == column => need,
            _ => 0.,
        }
    }

    /// Where its band begins and ends on the page.
    pub fn band(&self) -> (f64, f64) {
        (self.y, self.y + self.depth)
    }

    /// The same while the text runs beside it. What stands at the foot of the
    /// column has no end.
    pub fn span(&self) -> Option<(f64, f64)> {
        match self.state {
            State::OpenHead | State::Hole => Some(self.band()),
            State::OpenFoot(_) => Some((self.y, f64::INFINITY)),
            _ => None,
        }
    }

    /// The room that it takes from a column `width` wide, its gap included.
    pub fn block(&self, width: f64) -> super::holes::Block {
        let own = self.wrap.width;
        let side = if self.wrap.end { [width - own, width] } else { [0., own] };
        // Lines leave free the strip between the hole and the edge of the
        // column. A box can stand there.
        let ends = self.bands.iter().flat_map(|bands| bands.iter()).map(|b| [b.x, b.right()]);
        let [start, end] = ends.reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])]).unwrap_or(side);
        let sides = if self.wrap.end { [0., own] } else { [own, 0.] };
        super::holes::Block {
            room: Rect::new(start, self.y, end - start, self.depth),
            bands: self.bands.clone(),
            gap: self.wrap.gap,
            sides,
            across: width,
        }
    }

    /// Whether its band stands in a stretch of the page.
    pub fn meets(&self, (from, to): (f64, f64)) -> bool {
        self.y + self.depth > from + 0.01 && self.y < to - 0.01
    }
}

/// Whether the text of an item may run beside an object.
pub(in crate::layout::flow) fn runs(item: &Item) -> bool {
    use crate::vdt::LineRole;
    let text = matches!(&item.content, super::Content::Text { kind: LineRole::Body, generated: None, .. });
    text && !item.style.span && matches!(item.role, Role::Paragraph | Role::Quote | Role::ListItem(_))
}

/// Whether a block stands in one column. Code goes on in the next one.
pub(super) fn undivided(item: &Item) -> bool {
    !matches!(item.content, super::Content::Text { .. }) || matches!(item.role, Role::Heading(_)) || item.lines() == 1
}

impl Seats<'_> {
    /// Whether lines run beside some object of the document.
    pub fn beside(&self) -> bool {
        self.alongside
    }

    /// The column at the width that its text takes.
    fn wraps(&self, item: &Item, y: f64, column: usize) -> Option<(Arc<Wrap>, Bands)> {
        let wrap = item.wrap()?.clone();
        let bands = wrap.bands(item, y, self.widths[column], self.mirrored);
        Some((wrap, bands))
    }
}

impl super::Sheet {
    pub(super) fn held_for(&self, seats: &Seats<'_>, item: &Item, slot: Slot, column: usize) -> f64 {
        if self.beside.is_empty() {
            return 0.;
        }
        let other = item.wrap().filter(|_| slot.to == slot.from + 1).map(|w| (&**w, seats.widths[column]));
        self.held_foot(column, other)
    }

    /// Opening a wrap lends the bottom of the column to lines. Another
    /// object can use that space only from the opposite side, if it fits.
    pub(super) fn held_foot(&self, column: usize, other: Option<(&Wrap, f64)>) -> f64 {
        let mut depth = 0_f64;
        let mut blocked = false;
        for b in &self.beside {
            let need = b.held(column);
            if need > 0. {
                depth = depth.max(need);
                blocked |= other.is_none_or(|(w, width)| w.end == b.wrap.end || w.width + b.wrap.width > width + 0.01);
            }
        }
        if blocked { depth } else { 0. }
    }

    /// The new object or note goes above these wraps. Text can no longer
    /// reach them. Opposite sides share the same band.
    pub(super) fn take_foot(&mut self, page: u32, column: usize, depth: f64) {
        if depth > 0. {
            self.beside.retain(|b| b.held(column) == 0.);
            self.end_at(page, column, self.columns[column].foot + depth);
        }
    }

    /// Full-width notes must clear the object itself, even when the last
    /// text next to it ends higher on the page.
    pub(super) fn occupied(&self, column: usize) -> f64 {
        self.beside
            .iter()
            .filter(|b| b.column == column && b.state == State::OpenHead)
            .map(|b| b.foot)
            .fold(self.bottom(column), f64::max)
    }

    /// The text ends above an object at the foot that it ran beside.
    fn close_above(&mut self, page: u32, column: usize, need: f64) {
        let Column { load, direct, .. } = self.columns[column];
        self.end_at(page, column, self.columns[column].foot + need);
        (self.columns[column].load, self.columns[column].direct) = (load, direct);
        *self.space.ends.entry((page, self.band, column as u32)).or_default() += need;
    }
}

impl Live {
    /// A float took the head or the foot of its column.
    pub(super) fn offer_beside(&mut self, seats: &Seats<'_>, item: &Item, slot: Slot, y: f64, need: f64) {
        let column = slot.from;
        let Some((wrap, bands)) = seats.wraps(item, y, column).filter(|_| slot.to - slot.from == 1) else { return };
        let (y, state) = if slot.top { (y, State::Head(need)) } else { (self.edge(seats, column), State::Foot(need)) };
        let foot = y + item.height();
        self.sheet.beside.push(Beside { column, y, depth: need, foot, wrap, bands, boxed: false, state });
    }

    /// Where the text of a column must end, from the head of the page.
    pub(super) fn edge(&self, seats: &Seats<'_>, column: usize) -> f64 {
        self.sheet.height.unwrap_or(seats.height) - self.sheet.columns[column].foot
    }

    /// An object of the text stands in its column. The text after it can
    /// come back up beside it.
    pub(super) fn stands(&mut self, seats: &Seats<'_>, item: &Item, column: usize, (top, used): (f64, f64)) {
        let y = self.sheet.top + self.sheet.columns[column].head + top;
        let Some((wrap, bands)) = seats.wraps(item, y, column) else { return };
        // Its band ends on a grid line, even past the foot of the column.
        let end = top + item.height() + wrap.gap - 0.01;
        let depth = if seats.grid > 0. { (end / seats.grid).ceil() * seats.grid } else { used }.max(used) - top;
        let boxed = matches!(item.content, super::Content::Inset(_));
        let foot = y + item.height();
        self.sheet.beside.push(Beside { column, y, depth, foot, wrap, bands, boxed, state: State::Under(used) });
    }

    /// The turn of an item in a column, before the objects that wait take
    /// theirs. Text can go back up beside the object above it. Anything
    /// else clears the column. An item that is cut to fit needs no room here.
    pub fn alongside(&mut self, seats: &Seats<'_>, (item, cut): (&Item, bool), text: bool, cursor: &mut FlowCursor) {
        if !seats.alongside || self.sheet.beside.is_empty() {
            return;
        }
        let column = cursor.col_index as usize;
        let origin = self.sheet.top + self.sheet.columns[column].head;
        let depth = self.depth(seats, cursor.col_index, false);
        // It needs room enough, or it would stand past the foot. What is
        // not divided needs its whole height.
        let whole = !matches!(item.content, super::Content::Text { .. }) || matches!(item.role, Role::Heading(_));
        let room = if cut {
            0.
        } else if whole {
            item.height() * item.lines().max(1) as f64
        } else {
            item.height().min(LEAST_ROOM * item.style.text.leading)
        };
        for b in &mut self.sheet.beside {
            let State::Under(used) = b.state else { continue };
            // Room that the author asked for keeps the text under the object.
            let beside = text && item.skip <= 0.;
            let first = b.boxed && cursor.blocks_in_col == 1;
            if b.column != column || (cursor.used_height - used).abs() >= 0.01 || item.skip > 0. && !first {
                continue;
            }
            let foot = if beside { b.y } else { b.y + b.depth } - origin;
            // Under a box that is no block of the text, that room stands at
            // the head of the column, and is lost there.
            if first && foot + room <= depth {
                self.sheet.unread = self.sheet.page.map(|page| (page, self.sheet.band, column));
            }
            if beside {
                cursor.used_height = b.y - origin;
                (cursor.pending_spacing, cursor.exact_spacing) = (0., None);
                b.state = State::OpenHead;
                if let Some(page) = self.sheet.page {
                    self.sheet.space.shaped.insert((page, self.sheet.band, column as u32));
                }
            } else {
                cursor.used_height = foot.max(used);
                (cursor.pending_spacing, cursor.exact_spacing) = (0., None);
            }
        }
        self.sheet.beside.retain(|b| !matches!(b.state, State::Under(_)));
        if !text || item.skip > 0. {
            self.clear_beside(seats, cursor, (!text).then_some((item, cut)));
            // A hole under the box can take the room that was there.
            if self.sheet.unread.is_some_and(|u| u.2 == column) && cursor.used_height + room > depth {
                self.sheet.unread = None;
            }
        }
    }

    /// A block that is not text goes on under an object that the text ran
    /// beside. What waits takes the foot of the column before it does.
    pub fn pass(&mut self, seats: &Seats<'_>, index: usize, item: &Item, cursor: &mut FlowCursor) {
        let open = |b: &Beside| b.column == cursor.col_index as usize && b.state == State::OpenHead;
        if matches!(item.content, super::Content::Inset(_)) || !self.sheet.beside.iter().any(open) {
            return;
        }
        self.sheet.passing = true;
        self.start(seats, index, Some(item), cursor);
        self.sheet.passing = false;
    }

    /// Whether an object at the foot of a column stands clear of those that
    /// the text ran, or runs, beside. Two of them may share lines from both
    /// sides of the column.
    pub(super) fn clear_of_beside(&self, item: &Item, column: usize, seat: &super::Seat) -> bool {
        let meets = |b: &Beside| {
            let apart = item.wrap().is_some_and(|w| w.end != b.wrap.end);
            let under =
                if self.sheet.passing { seat.edge < b.y + b.depth - 0.01 } else { !apart && seat.y < b.foot - 0.01 };
            b.column == column && b.state == State::OpenHead && under
        };
        !self.sheet.beside.iter().any(meets)
    }

    /// Whether the last block of a column is an object that the next text
    /// can run beside.
    pub fn over(&self, column: u32) -> bool {
        self.sheet.beside.iter().any(|b| b.column == column as usize && matches!(b.state, State::Under(_)))
    }

    /// Whether nothing but boxes that lines may run beside stands over the
    /// next block of a column.
    pub fn unread(&self, column: u32) -> bool {
        self.sheet.page.is_some_and(|page| self.sheet.unread == Some((page, self.sheet.band, column as usize)))
    }

    /// The text left every column but `stay`. What it ran beside there
    /// closes the column.
    pub fn leave_beside(&mut self, stay: Option<usize>) {
        let Some(page) = self.sheet.page.filter(|_| !self.sheet.beside.is_empty()) else { return };
        let mut feet = Vec::<f64>::new();
        for b in std::mem::take(&mut self.sheet.beside) {
            let slot = (page, self.sheet.band, b.column as u32);
            match b.state {
                State::OpenHead if Some(b.column) != stay => {
                    let under = self.sheet.space.under.entry(slot).or_default();
                    *under = under.max(b.y + b.depth);
                }
                State::OpenFoot(need) if Some(b.column) != stay => {
                    if feet.len() <= b.column {
                        feet.resize(b.column + 1, 0.);
                    }
                    feet[b.column] = feet[b.column].max(need);
                }
                // The text can still come to a column it has not reached.
                State::Hole if Some(b.column) != stay && self.sheet.columns[b.column].used > 0. => {
                    let c = self.sheet.columns[b.column];
                    let (reached, foot) = (self.sheet.top + c.head + c.used, b.y + b.depth);
                    if (b.y - 0.01..foot - 0.01).contains(&reached) {
                        let under = self.sheet.space.under.entry(slot).or_default();
                        *under = under.max(foot);
                    }
                }
                _ => self.sheet.beside.push(b),
            }
        }
        // Two objects on opposite sides stand in one band.
        for (column, need) in feet.into_iter().enumerate() {
            if need > 0. {
                self.sheet.close_above(page, column, need);
            }
        }
    }

    /// The text goes on under what it ran beside, and the column ends above
    /// what stands at its foot.
    /// `whole` is a block that covers no hole, and whether it can be cut: that
    /// one goes on over a hole if no room holds all of it.
    pub fn clear_beside(&mut self, seats: &Seats<'_>, cursor: &mut FlowCursor, whole: Option<(&Item, bool)>) {
        let column = cursor.col_index as usize;
        let Some(page) = self.sheet.page.filter(|&p| seats.alongside && p == cursor.page_index) else { return };
        let whole = whole.filter(|(item, cut)| undivided(item) && (!cut || self.lands(seats, item, cursor).1));
        let origin = self.sheet.top + self.sheet.columns.get(column).map_or(0., |c| c.head);
        let mut foot = 0_f64;
        let mut under = None;
        self.sheet.beside.retain(|b| {
            if b.column != column {
                return true;
            }
            match b.state {
                State::OpenHead => {
                    let foot = b.y + b.depth - origin;
                    if cursor.used_height < foot - 0.01 {
                        cursor.used_height = foot;
                        under = Some(b.y + b.depth);
                        (cursor.pending_spacing, cursor.exact_spacing) = (0., None);
                    }
                    false
                }
                State::OpenFoot(need) => {
                    foot = foot.max(need);
                    false
                }
                State::Under(_) => false,
                State::Hole => {
                    let (from, foot) = (b.y - origin, b.y + b.depth - origin);
                    if whole.is_some() || cursor.used_height < from - 0.01 {
                        return true;
                    }
                    if cursor.used_height < foot - 0.01 {
                        cursor.used_height = foot;
                        under = Some(b.y + b.depth);
                        (cursor.pending_spacing, cursor.exact_spacing) = (0., None);
                    }
                    false
                }
                _ => true,
            }
        });
        if let Some(used) = whole.and_then(|(item, _)| self.sinks(seats, item, cursor)) {
            cursor.used_height = used;
            (cursor.pending_spacing, cursor.exact_spacing) = (0., None);
            // The block can still leave the column. One without any has no foot.
            under = (cursor.blocks_in_col > 0).then_some(origin + used);
        }
        if let Some(foot) = under {
            self.sheet.space.under.insert((page, self.sheet.band, column as u32), foot);
        }
        if foot > 0. {
            self.sheet.close_above(page, column, foot);
        }
    }

    /// Text enters a column. It gets back the bands of the objects that it
    /// can run beside. The others keep theirs.
    pub fn open_beside(&mut self, seats: &Seats<'_>, cursor: &FlowCursor) {
        let Some(page) = self.sheet.page.filter(|_| seats.alongside) else { return };
        let column = cursor.col_index as usize;
        let boxed = self.sheet.beside.iter().any(|b| b.boxed && b.column == column);
        // An object of the text at the head of the column stands under the
        // others there, which keep their band.
        let headed = cursor.blocks_in_col > 0 && !boxed;
        for b in std::mem::take(&mut self.sheet.beside) {
            if b.column != column || !matches!(b.state, State::Head(_) | State::Foot(_)) {
                self.sheet.beside.push(b);
                continue;
            }
            let (y, depth) = (b.y, b.depth);
            let c = self.sheet.columns[column];
            let state = match b.state {
                State::Head(need) => {
                    let first = !headed && c.used <= 0. && cursor.used_height <= 0.01;
                    if !first || (y + depth - self.sheet.top - c.head).abs() > 0.5 {
                        continue;
                    }
                    self.sheet.columns[column].head -= need;
                    if boxed {
                        *self.sheet.space.sunk.entry((page, self.sheet.band, column as u32)).or_default() += need;
                    }
                    State::OpenHead
                }
                State::Foot(need) => {
                    let reached = self.sheet.top + c.head + cursor.used_height;
                    if (self.edge(seats, column) - y).abs() > 0.5 || reached > y + 0.01 {
                        continue;
                    }
                    self.sheet.columns[column].foot -= need;
                    State::OpenFoot(need)
                }
                _ => continue,
            };
            self.sheet.beside.push(Beside { state, ..b });
            self.sheet.space.shaped.insert((page, self.sheet.band, column as u32));
            self.sheet.record(page, column, c.foot);
        }
    }

    /// The text of the current column runs, or ran, beside an object.
    pub fn runs_beside(&self, column: u32) -> bool {
        self.sheet.page.is_some_and(|page| self.sheet.space.shaped.contains(&(page, self.sheet.band, column)))
    }

    /// Something stands beside the text of a band, whose columns then keep
    /// their own length.
    pub fn shaped(&self, page: u32, band: usize) -> bool {
        self.space(page).shaped.range((page, band, 0)..(page, band + 1, 0)).next().is_some()
    }

    /// What the lines of a text lose from its first one on, `y` below the
    /// head of the column. Those after the last entry have the whole width.
    pub fn insets(&self, seats: &Seats<'_>, column: u32, y: f64, leading: f64) -> Insets {
        let mut out = Insets::new();
        let column = column as usize;
        let Some(c) = self.sheet.columns.get(column).filter(|_| leading > 0.) else { return out };
        let y = self.sheet.top + c.head + y;
        let width = self.measure(seats, column);
        let open =
            |b: &&Beside| b.column == column && matches!(b.state, State::OpenHead | State::OpenFoot(_) | State::Hole);
        for b in self.sheet.beside.iter().filter(open) {
            let bottom = b.y + b.depth;
            if bottom <= y + 0.01 {
                continue;
            }
            let from = ((b.y - y + 0.01) / leading).floor().max(0.) as usize;
            let end = ((bottom - y - 0.01) / leading).ceil().max(0.) as usize;
            for line in from..end {
                let inset = b.bands.as_ref().map_or(b.wrap.width, |bands| {
                    let top = y + line as f64 * leading;
                    b.wrap.inset(bands, (top, top + leading), width)
                });
                if inset <= 0. {
                    continue;
                }
                if out.len() <= line {
                    out.resize(line + 1, [0.; 2]);
                }
                // Each counts from the side of the column, so of two at one
                // side the wider one tells where the line starts or ends.
                let side = &mut out[line][usize::from(b.wrap.end)];
                *side = side.max(inset);
            }
        }
        out
    }
}
