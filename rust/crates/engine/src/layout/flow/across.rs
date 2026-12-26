//! Figures across the page that wait when the text reaches a box as wide.
//! They stand at the cut above the box, where the text that names them ends.
use super::{Flow, FlowCursor, Geometry, Item, Pagination, Slice, cuts, floats, panels};

impl Pagination {
    /// How many slices stand up to the text of `item`, itself with
    /// `through`. A figure at a cut stands between two texts under a number
    /// past `regular`, the count of texts, and goes with the one before it.
    pub(super) fn reach(&self, regular: usize, item: usize, through: bool) -> usize {
        let (mut low, mut high) = (0, self.slices.len());
        while low < high {
            let middle = low.midpoint(high);
            let text = (middle..high).find(|&i| self.slices[i].item < regular);
            match text.filter(|&i| self.slices[i].item < item + usize::from(through)) {
                Some(i) => low = i + 1,
                None => high = middle,
            }
        }
        low
    }

    /// The first slice of text from `at` on.
    pub(super) fn text_from(&self, regular: usize, at: usize) -> Option<&Slice> {
        self.slices.get(at..)?.iter().find(|s| s.item < regular)
    }
}

impl Flow {
    /// Set at the foot of the open band every figure across the page that
    /// waits, while the band is level. `cut` tells that the band was cut for
    /// the box, and the first figure takes that cut.
    pub(super) fn figures_at_cut(
        &mut self,
        plan: &Geometry<'_>,
        seats: &floats::Seats<'_>,
        items: &[Item],
        index: usize,
        mut cut: bool,
        out: &mut Pagination,
    ) {
        let grid = plan.styles.body.text.leading;
        let mut at = 0;
        while let Some((queued, item)) = self.live.next_across(seats, at) {
            let page = self.cursor.page_index;
            let Some(edge) = self.foot_of_band(plan, seats, items, index, cut, out) else { return };
            let top = panels::snap(edge.foot, grid);
            let before = if edge.text { grid } else { 0. };
            let end = top + panels::snap(before + item.height() + grid, grid);
            if end > edge.floor + 0.01 {
                at = queued + 1;
                continue;
            }
            let item = self.live.take_across(seats, queued);
            out.slices.push(Slice {
                item,
                page: page as usize,
                column: 0,
                lines: 0..1,
                y: top + before,
                depth: seats.item(item).height(),
                wide: true,
                before,
                grid_end: false,
                floating: false,
            });
            cut = false;
            at = queued;
            self.band += 1;
            self.top = end;
            self.cursor = FlowCursor { page_index: page, ..FlowCursor::default() };
            (self.under_opener, self.opener_above) = (None, false);
            self.live.enter(seats, page, self.band, self.top, false);
            self.cutting = cuts::Cutting::unknown((page as usize, self.band));
        }
    }
}
