//! The band whose columns end level without a cut.
use super::super::{Cut, Flow, Geometry, Item, Pagination};
use super::Edges;

impl Flow {
    /// The columns end level already. They only close under the last line.
    pub(super) fn close_level(&self, plan: &Geometry<'_>, e: &Edges, key: (usize, usize), out: &mut Pagination) {
        let grid = plan.styles.body.text.leading;
        let short = self.cutting.short;
        let depth = ((e.low() - 0.02) / grid).ceil().max(0.) * grid;
        let height = plan.styles.page.writing.depth(plan.styles.page.content_area(key.0));
        // A page with nothing but hidden titles closes at its head.
        if (depth > 0. || e.filled.contains(&true)) && (self.live.crowded() || depth < height - 0.01) {
            let natural = e.low();
            let opens = self.cutting.opens();
            let cut =
                Cut { depth, natural, after_layout: true, closing: true, for_box: false, exit: None, short, opens };
            out.caps.insert(key, cut);
        }
    }

    /// A title across the page that finds no room under the level columns
    /// of this band closes them as it leaves.
    pub(in crate::layout) fn left_level(&self, plan: &Geometry<'_>, items: &[Item], out: &Pagination) -> Option<Edges> {
        let style = &plan.styles.page;
        let key = (self.cursor.page_index as usize, self.band);
        let columns = style.frames(key.0, plan.styles.body.rtl).len();
        let grid = plan.styles.body.text.leading;
        if columns < 2
            || grid <= 0.
            || !style.balance
            || plan.levers.open
            || self.parted == Some(key)
            || out.parts.contains_key(&key.0)
            || out.fixed.contains_key(&key.0)
            || out.caps.contains_key(&key)
            || self.live.shaped(key.0 as u32, key.1)
        {
            return None;
        }
        let e = self.edges(plan, items, out, columns);
        let text = e.filled.contains(&true) || self.opener_above;
        (text && e.spread() <= grid + 0.5).then_some(e)
    }

    pub(in crate::layout) fn close_left(
        &self,
        plan: &Geometry<'_>,
        e: &Edges,
        key: (usize, usize),
        out: &mut Pagination,
    ) {
        if key.0 != self.cursor.page_index as usize && !out.boundaries.contains_key(&key) {
            self.close_level(plan, e, key, out);
        }
    }
}
