//! What the paginator asks while it places a run of text: the depth of the
//! next column, once the objects named so far took their room, and a new
//! measure for the lines that go on in it.
use super::{Content, FlowCursor, Item, Role, floats, panels, turns};
use crate::Paragraph;
use postext_layout::paginate::{
    BLK_FLAG_EXACT_GAP, BLK_FLAG_HAS_NEXT, BLK_FLAG_NEXT_IS_HEADING, BLK_FLAG_SNAP_TO_GRID, BLK_FLAG_SNAP_TOP_TO_GRID,
    BLOCK_U32_STRIDE, ColumnEvents, ColumnPart, ColumnTurn, FlowMargins, FlowSpace, HeadingRewind,
};
use std::{
    cell::{Cell, RefCell},
    ops::Range,
    sync::Arc,
};

pub(super) struct Events<'e, 's, 't> {
    pub live: &'e mut floats::Live,
    pub seats: &'e floats::Seats<'s>,
    pub items: &'e [Item],
    pub offset: usize,
    /// Lines of the first item that stand on an earlier page.
    pub continuation: usize,
    pub section: u32,
    pub wide: bool,
    /// Depth of the band where the run starts, without any object.
    pub first: f64,
    /// Depth of a whole column.
    pub whole: f64,
    /// Space above a group of endnotes aligned with the foot of the page.
    pub foot_rule: f64,
    /// The columns of the first page end at a cut, as short as they should be.
    pub level: bool,
    /// The first column there holds the title across the page.
    pub opener: bool,
    /// What the paginator knows of each block.
    pub blocks: &'e [u32],
    /// The room that balancing adds over some blocks, by their place here.
    pub spaces: &'e [FlowSpace],
    /// What follows the run.
    pub next: Option<&'e Item>,
    pub turns: Option<&'e mut turns::Turns<'t>>,
    pub rewinds: Option<&'e mut Vec<HeadingRewind>>,
    /// The column looked at last.
    pub column: &'e Cell<(u32, u32)>,
    pub lent: super::lists::Lent<'e>,
    /// The number of columns, where a title may end the page before the text
    /// under it opens the facing one.
    pub facing: Option<u32>,
    /// The space written above the block looked at last, as far as its column
    /// holds it. It stays there when the titles over it leave.
    pub written: f64,
    pub reached: &'e RefCell<Option<Reached>>,
}

/// Where the text stands on a page when it comes to a block last.
pub(super) struct Reached {
    pub block: usize,
    pub page: u32,
    pub found: Option<(FlowCursor, floats::Mark)>,
}

/// The paragraphs of the run, by their place among all the items.
pub(super) fn lines<'l>(
    items: &'l [Item],
    offset: usize,
    turns: Option<&'l turns::Turns<'_>>,
) -> impl Fn(usize) -> Option<&'l Paragraph> {
    move |index| {
        turns.and_then(|t| t.current(index)).or_else(|| match &items.get(index.checked_sub(offset)?)?.content {
            Content::Text { paragraph, .. } => Some(paragraph),
            _ => None,
        })
    }
}

/// The least room that a block takes under the title that stays with it.
pub(super) fn begins(next: &Item) -> f64 {
    let (lines, first, last) = (next.lines(), next.style.orphans.max(1), next.style.widows.max(1));
    // A paragraph that cannot be divided needs room for all of it.
    let least = if lines < first + last { lines } else { first.max(last) };
    next.height() * least as f64
}

/// A title that stays with the text under it.
fn kept_title(item: &&Item) -> bool {
    matches!(item.role, Role::Heading(_)) && item.style.keep_next && !item.style.span
}

impl Events<'_, '_, '_> {
    /// Where a block starts in its column, under the space written above it.
    fn top(&self, block: usize, item: &Item, mut at: FlowCursor) -> f64 {
        let flags = self.blocks[block * BLOCK_U32_STRIDE + 1];
        if at.blocks_in_col > 0 {
            at.used_height += item.skip;
        }
        if flags & BLK_FLAG_EXACT_GAP == 0 {
            at.exact_spacing = None;
        }
        panels::origin(at, item.style.before, flags & BLK_FLAG_SNAP_TOP_TO_GRID != 0, self.seats.grid())
    }

    /// The foot of the titles set from a point of a column on, the space over
    /// them and where the next block begins.
    fn reach(&self, titles: Range<usize>, from: FlowCursor, limit: f64) -> (f64, f64, FlowCursor) {
        titles.fold((0., 0., from), |(_, space, at), block| {
            let item = &self.items[block];
            let set = lines(self.items, self.offset, self.turns.as_deref())(self.offset + block);
            let rows = set.map_or(item.lines(), |p| p.lines.len()).max(1);
            let foot = self.top(block, item, at) + item.height() * rows as f64;
            let snap = self.blocks[block * BLOCK_U32_STRIDE + 1] & BLK_FLAG_SNAP_TO_GRID != 0;
            let next = panels::after(at, (item, snap), foot, self.seats.grid(), limit).0;
            (foot, space + self.top(block, item, at) - at.used_height, next)
        })
    }

    /// An object at the measure of its column, if that is not its first one.
    fn shown(&self, block: usize, at: (u32, u32)) -> Option<Arc<Item>> {
        let turns = self.turns.as_deref().filter(|_| !self.wide)?;
        turns.others.at(self.offset + block, at).cloned()
    }

    /// Depth of a whole column that a shorter one is measured against, or none
    /// where titles have no better column to go to.
    fn whole(&self, turn: ColumnTurn) -> f64 {
        let here = turn.page == self.section && (self.level || self.opener && turn.column == 0);
        // A column of the sheets before it is short for a section of deeper
        // ones. The first column of a page has the sheets of what opens it.
        let own = self.items[turn.block].style.column.filter(|_| turn.column > 0).unwrap_or(0.);
        if here { 0. } else { self.whole.max(own) }
    }

    /// Titles that are all a column holds, and that has less room than others,
    /// go on with the box or the title under them that does not fit there with
    /// the text it keeps.
    fn titles_follow(&self, turn: ColumnTurn, depth: f64, cursor: &FlowCursor) -> bool {
        let titles = cursor.trailing_headings;
        // Titles of an earlier run cannot be taken back.
        let run = turn.block.checked_sub(titles as usize).map(|first| &self.items[first..turn.block]);
        let whole = self.whole(turn);
        if self.wide
            || titles == 0 && !self.items.get(turn.block).as_ref().is_some_and(kept_title)
            || titles != cursor.blocks_in_col
            || depth >= whole - self.seats.grid()
            || run.is_none()
        {
            return false;
        }
        let item = &self.items[turn.block];
        // The paginator moves a title by itself, but does not count the space
        // written over its text.
        let below = self.spaces.iter().find(|s| s.block == turn.block).map_or(0., |s| s.below);
        let alone = titles == 0 && whole <= self.whole;
        let words = |i: &Item| matches!(i.content, Content::Text { .. }) && !matches!(i.role, Role::Heading(_));
        if alone && (below <= 0. || !self.items.get(turn.block + 1).is_some_and(words)) {
            return false;
        }
        let foot = match &item.content {
            _ if kept_title(&item) => {
                let (foot, _, under) = self.reach(turn.block..turn.block + 1, *cursor, depth);
                let facts = &self.blocks[turn.block * BLOCK_U32_STRIDE..][..BLOCK_U32_STRIDE];
                let boxed = self.items.get(turn.block + 1).is_none_or(|i| matches!(i.content, Content::Inset(_)));
                if boxed || facts[1] & BLK_FLAG_HAS_NEXT == 0 || facts[1] & BLK_FLAG_NEXT_IS_HEADING != 0 {
                    foot
                } else if alone && foot > depth + 0.01 {
                    return false;
                } else {
                    // The first lines of its text, and the space over them.
                    let rows = f64::from(facts[4] + facts[5]);
                    foot.max(under.used_height + under.pending_spacing + below + rows * self.seats.grid())
                }
            }
            Content::Inset(_) if item.wrap().is_none() => {
                let other = self.shown(turn.block, (turn.page, turn.column));
                let height = other.as_deref().unwrap_or(item).height();
                // A title across the page opens the next page just as it opens
                // this one, with the box or without it.
                if height > whole + 0.01 || run.is_some_and(|run| run.iter().any(|t| t.style.span)) {
                    return false;
                }
                self.top(turn.block, item, *cursor) + height
            }
            _ => return false,
        };
        let foot = foot + self.spaces.iter().find(|s| s.block == turn.block).map_or(0., |s| s.extra);
        foot > depth + 0.01
    }

    /// Whether the titles from this block on go to the next column with the
    /// box under them. A title may end a page that its text faces, but
    /// a box takes its titles along from there too.
    fn boxed(&mut self, turn: ColumnTurn, depth: f64, cursor: &FlowCursor) -> bool {
        let last = self.facing.is_some_and(|n| turn.column + 1 == n) && turn.page % 2 == 1;
        let whole = self.whole(turn);
        let short = depth < whole - self.seats.grid();
        if self.wide || !last || cursor.trailing_headings > 0 || cursor.blocks_in_col == 0 && !short {
            return false;
        }
        let run = &self.items[turn.block..];
        let titles = run.iter().take_while(kept_title).count();
        if titles == 0 || !run.get(titles).is_some_and(|i| matches!(i.content, Content::Inset(_)) && i.wrap().is_none())
        {
            return false;
        }
        let at = (turn.page, turn.column);
        let shown = self.shown(turn.block + titles, at);
        let item = shown.as_deref().unwrap_or(&run[titles]);
        let (foot, mut spacing, under) = self.reach(turn.block..turn.block + titles, *cursor, depth);
        let head = self.top(turn.block + titles, item, under);
        let leaves = foot <= depth + 0.01
            && head + item.height() > depth + 0.01
            && (cursor.blocks_in_col > 0 || item.height() <= whole + 0.01);
        if leaves {
            // The spaces over the titles and the box stay in the column.
            spacing += item.skip.min(depth - under.used_height).max(0.);
            self.written = 0.;
            if let Some(stays) = self.seats.stays {
                stays.came(&run[titles - 1], at);
            }
            self.rewind(HeadingRewind { page: turn.page, column: turn.column, spacing });
        }
        leaves
    }

    /// Where the blocks end that a column holds together from `block` on: the
    /// titles that follow one another, and what is not divided under them.
    fn together(&self, block: usize) -> usize {
        let titles = self.items[block..].iter().take_while(kept_title).count();
        let under = self.items.get(block + titles).filter(|i| !i.style.span && i.floats().is_none());
        let whole = under.is_some_and(|i| matches!(i.content, Content::Inset(_) | Content::Display(_)));
        block + titles + usize::from(titles == 0 || whole)
    }

    /// Whether the lines of a block may run beside an object.
    fn runs(&self, block: usize) -> bool {
        let set = |t: &turns::Turns<'_>| t.sets(&self.items[block], self.offset + block);
        self.seats.beside() && floats::runs(&self.items[block]) && self.turns.as_deref().is_some_and(set)
    }

    /// The depth of a column for the block that comes to it.
    fn offered(&mut self, turn: ColumnTurn, cursor: &mut FlowCursor) -> f64 {
        self.column.set((turn.page, turn.column));
        if let Some(reached) = &mut *self.reached.borrow_mut()
            && (turn.block, turn.first_line, turn.page) == (reached.block, 0, reached.page)
            && cursor.trailing_headings > 0
        {
            reached.found = Some((*cursor, self.live.mark_page(self.seats)));
        }
        if !self.seats.active() {
            return if turn.page == self.section { self.first } else { f64::INFINITY };
        }
        let here = (turn.page, turn.column);
        let measured = self
            .turns
            .as_deref_mut()
            .filter(|_| self.seats.pierced() && !self.wide && turn.first_line == 0)
            .and_then(|turns| turns.heading_at(&self.items[turn.block], self.offset + turn.block, here));
        let other = measured.or_else(|| self.shown(turn.block, here));
        let item = other.as_deref().unwrap_or(&self.items[turn.block]);
        if self.live.unread(turn.column) {
            // Counted for what comes before the text.
            cursor.blocks_in_col = 1;
        }
        let opens = matches!(&item.content, Content::Display(d) if d.floating.is_none()) && turn.first_line == 0;
        self.live.open(self.seats, turn.page, false, opens.then(|| item.height()));
        if !self.wide {
            let first = turn.first_line as usize + if turn.block == 0 { self.continuation } else { 0 };
            let under = self.turns.as_deref_mut().is_some_and(|t| t.under(self.offset + turn.block, first));
            if under {
                let crowded = self.turns.as_deref().and_then(turns::Turns::crowded);
                self.live.send_under(self.seats, cursor, crowded);
            }
            let text = self.runs(turn.block);
            self.live.leave_beside(Some(turn.column as usize));
            self.live.pierce(self.seats, self.offset + turn.block);
            self.live.reach(self.seats, turn.column);
            // What waits takes its place before the text goes back up beside
            // the object above it.
            let over = text && turn.first_line == 0 && self.items[turn.block].skip <= 0. && self.live.over(turn.column);
            if over {
                self.live.follow(cursor);
                self.live.start(self.seats, self.offset + turn.block, Some(item), cursor);
            }
            if turn.first_line == 0 {
                if !text {
                    self.live.pass(self.seats, self.offset + turn.block, item, cursor);
                }
                self.live.alongside(self.seats, (item, false), text, cursor);
            }
            self.live.follow(cursor);
            if turn.first_line == 0 {
                self.live.start(self.seats, self.offset + turn.block, Some(item), cursor);
            }
            if text {
                self.live.open_beside(self.seats, cursor);
            }
        }
        let depth = self.live.depth(self.seats, turn.column, self.wide);
        if !self.wide && turn.first_line == 0 && !floats::runs(item) && self.seats.pierced() {
            let run = &self.items[turn.block..self.together(turn.block)];
            let next = self.items.get(turn.block + run.len()).or(self.next);
            let titled = run.last().is_some_and(|i| matches!(i.role, Role::Heading(_)) && i.style.keep_next);
            let least = next.filter(|_| titled).map_or(0., begins);
            let other = |n: usize, at| {
                if n == 0 && at == here { other.clone() } else { self.shown(turn.block + n, at) }
            };
            if self.live.yields(self.seats, self.offset + turn.block, (run, least), cursor, other) {
                return 0.;
            }
        }
        if !self.wide && turn.first_line == 0 && self.live.unread(turn.column) {
            cursor.blocks_in_col = 0;
            return depth;
        }
        if turn.first_line == 0 && self.boxed(turn, depth, cursor) {
            return 0.;
        }
        if turn.first_line == 0 && self.titles_follow(turn, depth, cursor) {
            // The titles are not all that the column holds, so they can leave.
            cursor.blocks_in_col += 1;
        }
        depth
    }
}

impl ColumnEvents for Events<'_, '_, '_> {
    fn rewind(&mut self, mut event: HeadingRewind) {
        event.spacing += self.written;
        if let Some(stays) = self.seats.stays {
            stays.left((event.page, event.column));
        }
        self.live.rewound(event);
        if let Some(rewinds) = self.rewinds.as_deref_mut().filter(|_| event.spacing > 0.) {
            rewinds.push(event);
        }
    }

    fn lines(&mut self, turn: ColumnTurn) -> Option<u32> {
        let record = self.rewinds.is_some();
        self.turns.as_deref_mut()?.lines(self.items, self.offset, self.continuation, record, turn)
    }

    fn beside(&mut self, turn: ColumnTurn, y: f64) -> Option<u32> {
        if self.wide || !self.runs(turn.block) {
            return None;
        }
        let item = &self.items[turn.block];
        let insets = self.live.insets(self.seats, turn.column, y, item.style.text.leading);
        let record = self.rewinds.is_some();
        let top = self.seats.pierced().then_some(y);
        self.turns.as_deref_mut()?.beside(self.items, self.offset, self.continuation, record, (turn, top), &insets)
    }

    fn headed(&self, turn: ColumnTurn) -> bool {
        !self.wide && (self.live.headed(turn.column) || self.live.unread(turn.column))
    }

    fn gives(&self, turn: ColumnTurn) -> bool {
        (self.wide || !self.live.runs_beside(turn.column))
            && self.lent.gives(&self.items[turn.block], turn, self.section)
    }

    fn height(&mut self, turn: ColumnTurn) -> Option<f64> {
        if self.wide {
            return None;
        }
        self.turns.as_deref()?.height(self.items, self.offset, turn)
    }

    fn margins(&mut self, turn: ColumnTurn) -> Option<FlowMargins> {
        if self.wide {
            return None;
        }
        self.turns.as_deref()?.margins(self.items, self.offset, turn)
    }

    fn joins(&mut self, turn: ColumnTurn, line: u32) -> Option<bool> {
        let turns = self.turns.as_deref()?;
        let index = self.offset + turn.block;
        let skip = if turn.block == 0 { self.continuation } else { 0 };
        if let Some(set) = turns.current(index) {
            return set.lines.get(line as usize + skip).map(|l| l.joined);
        }
        let first = turn.first_line == 0 && skip == 0;
        let other = if first { turns.others.at(index, (turn.page, turn.column)) } else { turns.chosen(index) }?;
        let Content::Text { paragraph, .. } = &other.content else { return None };
        paragraph.lines.get(line as usize + skip).map(|l| l.joined)
    }

    fn room(&mut self, turn: ColumnTurn, cursor: &mut FlowCursor) -> f64 {
        let mut depth = self.offered(turn, cursor);
        // Notes that go down to the foot already leave room above them.
        // Count their rule against the full column, not against the cut
        // used to level the text. Do not spend that room a second time.
        if self.foot_rule > 0.
            && matches!(self.items[turn.block].role, Role::Note(_))
            && turn
                .block
                .checked_sub(cursor.blocks_in_col as usize)
                .is_some_and(|first| matches!(self.items[first].role, Role::Note(_)))
        {
            let full = if turn.page == self.section { self.first.min(self.whole) } else { self.whole };
            let (_, free) = self.live.space(turn.page).area(turn.page, turn.column, full);
            depth = depth.min((free - self.foot_rule).max(0.));
        }
        self.lent.at.set((depth, cursor.used_height + cursor.owed(false)));
        let above = turn.first_line == 0 && cursor.blocks_in_col > 0;
        let skip = if above { self.items[turn.block].skip } else { 0. };
        self.written = skip.min(depth - cursor.used_height).max(0.);
        depth
    }

    fn owed(&mut self, turn: ColumnTurn, (block, line): (usize, u32)) -> f64 {
        if self.wide {
            return 0.;
        }
        let skip = if block == 0 { self.continuation } else { 0 };
        let end = (self.offset + block, (line as usize).saturating_add(skip));
        let lines = lines(self.items, self.offset, self.turns.as_deref());
        let first =
            (self.offset + turn.block, turn.first_line as usize + if turn.block == 0 { self.continuation } else { 0 });
        if self.live.divides(self.seats, turn.column as usize, first, self.items[turn.block].height(), &lines) {
            return 0.;
        }
        self.live.owed(self.seats, turn.column as usize, self.offset + turn.block, end, &lines)
    }

    fn split(&mut self, turn: ColumnTurn, at: u32, remaining: u32) -> Option<u32> {
        let record = self.rewinds.is_some();
        let turns = self.turns.as_deref_mut()?;
        let leading = self.items[turn.block].height();
        let later = (turn.column + 1..turns.columns())
            .filter(|&c| !self.seats.active() || self.live.depth(self.seats, c, self.wide) >= leading - 0.01)
            .count();
        turns.split(self.items, self.offset, self.continuation, record, turn, turns::Ends { at, remaining, later })
    }

    fn placed(&mut self, part: ColumnPart) {
        let skip = if part.block == 0 { self.continuation } else { 0 };
        let index = self.offset + part.block;
        let lines = lines(self.items, self.offset, self.turns.as_deref());
        let other = self.shown(part.block, (part.page, part.column));
        let item = other.as_deref().unwrap_or(&self.items[part.block]);
        if let Some(stays) = self.seats.stays {
            stays.came(item, (part.page, part.column));
        }
        self.live.placed(self.seats, index, item, part, skip, self.wide, &lines);
    }
}
