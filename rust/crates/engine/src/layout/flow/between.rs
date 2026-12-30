//! Objects written between titles, which take their places while the titles
//! still stand in the column that they leave.
use super::{
    Content, Flow, FlowCursor, FlowRunConfig, Geometry, Item, Role, floats, heading::opens_band, panels::Exit,
    turns::Turns,
};
use postext_layout::paginate::SLICE_F64_STRIDE;

impl Flow {
    /// The title `first` leaves this page with the titles after it, as
    /// [`Self::keep_headings`] found. Those that stood under it at `top` have
    /// passed what is written between them, which then looks for its place.
    pub(super) fn pass_titles(&mut self, seats: &floats::Seats<'_>, items: &[Item], first: usize, top: f64) {
        let count = items[1..].iter().take_while(|n| matches!(n.role, Role::Heading(_)) && !opens_band(n)).count();
        let boxed = items.get(1 + count).is_some_and(|n| matches!(n.content, Content::Inset(_)));
        let mut under = self.output.cursor;
        (under.page_index, under.col_index) = (self.cursor.page_index, 0);
        self.live.cut_at(None, false);
        self.live.enter(seats, under.page_index, self.band + 1, top, false);
        let reached = under;
        for at in 0..=count.saturating_sub(usize::from(!boxed)) {
            if at < count {
                // Only the titles before an object stand over it.
                let set =
                    at.checked_sub(1).and_then(|n| self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.get(n));
                under.used_height = set.map_or(0., |[y, _, _, depth]| y + depth);
            } else {
                under.used_height = reached.used_height;
            }
            self.live.start(seats, first + 1 + at, items.get(1 + at), &mut under);
        }
    }

    /// The room left to a page-wide title at `top` and the titles after it by
    /// the objects written between them. None if one of these stands at the
    /// head of the first column, which then keeps the title.
    pub(super) fn room_for_titles(
        &mut self,
        seats: &floats::Seats<'_>,
        items: &[Item],
        first: usize,
        (top, room): (f64, f64),
    ) -> Option<f64> {
        let count = items[1..].iter().take_while(|n| matches!(n.role, Role::Heading(_)) && !opens_band(n)).count();
        if count == 0 || !seats.active() {
            return Some(room);
        }
        let mark = self.live.mark(seats);
        self.live.cut_at(None, false);
        let title = super::panels::snap(items[0].height() + items[0].style.after, seats.grid());
        self.live.enter(seats, self.cursor.page_index, self.band + 1, top + title, true);
        let mut under = FlowCursor {
            page_index: self.cursor.page_index,
            blocks_in_col: 1,
            trailing_headings: 1,
            ..FlowCursor::default()
        };
        for at in 1..=count {
            self.live.start(seats, first + at, items.get(at), &mut under);
        }
        let left = room.min(title + self.live.depth(seats, 0, false));
        self.live.back(&mark);
        (under.trailing_headings > 0).then_some(left)
    }

    /// Whether the titles from `index` on, with the lines of each, still stand
    /// in the column once what is written between them has its place there.
    pub(super) fn between_fits(
        &mut self,
        plan: &Geometry<'_>,
        (items, index, rows): (&[Item], usize, &[usize]),
        config: FlowRunConfig,
        (seats, mut turns): (&floats::Seats<'_>, Option<&mut Turns<'_>>),
    ) -> bool {
        if self.cursor.blocks_in_col == 0 || !seats.active() {
            return true;
        }
        let (page, column) = (self.cursor.page_index, self.cursor.col_index);
        let room = |flow: &Self| flow.group(page).available(page, column, false, config.col_height);
        let (before, mark) = (room(self), self.live.mark(seats));
        let last = Exit { item: index + rows.len() - 1, foot: 0., ink: 0., space: 0., last: false };
        self.leave_titles(plan, (items, index), &last, config, (seats, turns.as_deref_mut()));
        let left = room(self);
        self.live.back(&mark);
        let others = turns.map(|t| t.others);
        let shown = |i: usize| others.and_then(|o| o.at(index + i, (page, column))).map_or(&items[index + i], |o| o);
        left == before
            || self.under(plan, (&items[index..], rows), shown, left - self.top, config.baseline_grid).is_some()
    }
}
