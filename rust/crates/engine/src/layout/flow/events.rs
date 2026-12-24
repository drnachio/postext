//! What the paginator asks while it places a run of text: the depth of the
//! next column, once the objects named so far took their room, and a new
//! measure for the lines that go on in it.
use super::{Content, FlowCursor, Item, floats, turns};
use postext_layout::paginate::{ColumnEvents, ColumnPart, ColumnTurn, HeadingRewind};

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
    pub turns: Option<&'e mut turns::Turns<'t>>,
    pub rewinds: Option<&'e mut Vec<HeadingRewind>>,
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

    fn room(&mut self, turn: ColumnTurn, cursor: &mut FlowCursor) -> f64 {
        if !self.seats.active() {
            return if turn.page == self.section { self.first } else { f64::INFINITY };
        }
        let item = &self.items[turn.block];
        let opens = matches!(&item.content, Content::Display(d) if d.floating.is_none()) && turn.first_line == 0;
        self.live.open(self.seats, turn.page, false, opens.then(|| item.height()));
        if !self.wide {
            self.live.follow(cursor);
            if turn.first_line == 0 {
                self.live.start(self.seats, self.offset + turn.block, Some(item), cursor);
            }
        }
        self.live.depth(self.seats, turn.column, self.wide)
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
        self.live.placed(self.seats, index, &self.items[part.block], part, skip, self.wide);
    }
}
