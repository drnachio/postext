//! What the paginator asks while it places a run of text: the depth of the
//! next column, once the objects named so far took their room, and a new
//! measure for the lines that go on in it.
use super::{Content, FlowCursor, Item, Role, floats, panels, turns};
use crate::Paragraph;
use postext_layout::paginate::{ColumnEvents, ColumnPart, ColumnTurn, FlowMargins, HeadingRewind};
use std::{cell::Cell, sync::Arc};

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
    /// Depth of a whole column, or none where titles stay.
    pub whole: f64,
    /// What follows the run.
    pub next: Option<&'e Item>,
    pub turns: Option<&'e mut turns::Turns<'t>>,
    pub rewinds: Option<&'e mut Vec<HeadingRewind>>,
    /// The column looked at last.
    pub column: &'e Cell<(u32, u32)>,
    pub lent: super::lists::Lent<'e>,
}

/// The paragraphs of the run, by their place among all the items.
fn lines<'l>(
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
fn begins(next: &Item) -> f64 {
    let (lines, first, last) = (next.lines(), next.style.orphans.max(1), next.style.widows.max(1));
    // A paragraph that cannot be divided needs room for all of it.
    let least = if lines < first + last { lines } else { first.max(last) };
    next.height() * least as f64
}

impl Events<'_, '_, '_> {
    /// An object at the measure of its column, if that is not its first one.
    fn shown(&self, block: usize, at: (u32, u32)) -> Option<Arc<Item>> {
        let turns = self.turns.as_deref().filter(|_| !self.wide)?;
        turns.others.at(self.offset + block, at).cloned()
    }

    /// The titles at the head of a column that objects made short go on
    /// together, or with their box, if only a longer one holds them.
    fn titles_leave(&self, turn: ColumnTurn, depth: f64) -> bool {
        if self.wide || depth >= self.whole - self.seats.grid() {
            return false;
        }
        let title = |i: &&Item| matches!(i.role, Role::Heading(_)) && i.style.keep_next && !i.style.span;
        let titles = self.items[turn.block..].iter().take_while(title).count();
        let at = turn.block + titles;
        let grid = self.seats.grid();
        let mut cursor = FlowCursor::default();
        let mut reached = 0.;
        for item in &self.items[turn.block..at] {
            reached =
                panels::origin(cursor, item.style.before, false, grid) + item.height() * item.lines().max(1) as f64;
            cursor = panels::after(cursor, item, reached, grid, self.whole).0;
        }
        // Titles that follow one another do not part either.
        if titles > 1 && reached > depth + 0.01 {
            return reached <= self.whole + 0.01;
        }
        let first = self.items.get(at).or(self.next.filter(|i| !i.style.span && i.floats().is_none()));
        let Some(first) = first.filter(|_| titles > 0) else { return false };
        let Content::Inset(frame) = &first.content else { return false };
        let other = self.shown(at, (turn.page, turn.column));
        let own = other.as_deref().unwrap_or(first).height();
        let top = panels::origin(cursor, first.style.before, frame.snap_top, grid);
        // A box that may break leaves its first lines here if they fit.
        let begins = || at == self.items.len() && panels::begins(frame, depth - top, self.whole);
        top + own <= self.whole + 0.01 && top + own > depth + 0.01 && !begins()
    }

    /// Where the blocks end that a column holds together from `block` on: the
    /// titles that follow one another, and what is not divided under them.
    fn together(&self, block: usize) -> usize {
        let title = |i: &&Item| matches!(i.role, Role::Heading(_)) && i.style.keep_next && !i.style.span;
        let titles = self.items[block..].iter().take_while(title).count();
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
        if !self.seats.active() {
            return if turn.page == self.section { self.first } else { f64::INFINITY };
        }
        let other = self.shown(turn.block, (turn.page, turn.column));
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
                self.live.clear_beside(self.seats, cursor, None);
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
            let other = |n: usize, at| self.shown(turn.block + n, at);
            if self.live.yields(self.seats, self.offset + turn.block, (run, least), cursor, other) {
                return 0.;
            }
        }
        if !self.wide && turn.first_line == 0 && self.live.unread(turn.column) {
            cursor.blocks_in_col = 0;
            return depth;
        }
        if turn.first_line == 0 && cursor.blocks_in_col == 0 && self.titles_leave(turn, depth) { 0. } else { depth }
    }
}

impl ColumnEvents for Events<'_, '_, '_> {
    fn rewind(&mut self, event: HeadingRewind) {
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
        self.turns.as_deref_mut()?.beside(self.items, self.offset, self.continuation, record, turn, &insets)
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
        let first = turn.first_line == 0 && skip == 0;
        let other = if first { turns.others.at(index, (turn.page, turn.column)) } else { turns.chosen(index) }?;
        let Content::Text { paragraph, .. } = &other.content else { return None };
        paragraph.lines.get(line as usize + skip).map(|l| l.joined)
    }

    fn room(&mut self, turn: ColumnTurn, cursor: &mut FlowCursor) -> f64 {
        let depth = self.offered(turn, cursor);
        self.lent.at.set((depth, cursor.used_height + cursor.owed(false)));
        depth
    }

    fn owed(&mut self, turn: ColumnTurn, (block, line): (usize, u32)) -> f64 {
        if self.wide {
            return 0.;
        }
        let skip = if block == 0 { self.continuation } else { 0 };
        let end = (self.offset + block, (line as usize).saturating_add(skip));
        let lines = lines(self.items, self.offset, self.turns.as_deref());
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
        self.live.placed(self.seats, index, item, part, skip, self.wide, &lines);
    }
}
