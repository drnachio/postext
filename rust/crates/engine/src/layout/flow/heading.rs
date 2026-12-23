//! Mid-page page-wide headings close the preceding band above their
//! top margin. Keep the two edges distinct through physical placement.
use super::{
    Content, Control, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Role, floats,
};

#[derive(Clone, Copy)]
pub(super) struct Boundary {
    pub bottom: f64,
    pub top: f64,
}

impl Flow {
    pub(super) fn heading_band(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        cfg: FlowRunConfig,
        space: &floats::Space,
        out: &mut Pagination,
    ) {
        let item = &items[0];
        let Content::Designed(head) = &item.content else { return };
        let page = self.cursor.page_index;
        if !item.style.span || head.start_page || out.parts.contains_key(&(page as usize)) {
            return;
        }
        let mut last = None::<f64>;
        for s in out.slices.iter().rev().take_while(|s| s.page == page as usize) {
            if s.wide && !s.floating && last.is_none() && self.cursor.blocks_in_col == 0 {
                // A fresh band after a spanning figure has no text to close.
                return;
            }
            last = Some(last.unwrap_or(0.).max(s.y + s.depth));
            if s.wide && !s.floating {
                break;
            }
        }
        let Some(last) = last else { return };
        let grid = cfg.baseline_grid;
        let snap = |y: f64| ((y - 0.01) / grid).ceil() * grid;
        let offset = space.offset(page, 0, true);
        let bottom = snap(last.max(offset));
        let top = snap(bottom + self.cursor.pending_spacing.max(item.style.before));
        let limit = offset + space.available(page, 0, true, cfg.col_height);
        let body = &plan.styles.body;
        let title = head.depth + item.style.after;
        let min_lines = body.widows.max(1);
        if top + title + min_lines as f64 * grid > limit + FIT_EPS {
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            return;
        }
        // A later keep can remove the heading from the band it just
        // opened. The closed columns and empty receivers remain visible.
        out.boundaries.insert((page as usize, self.band), Boundary { bottom, top });
        if item.style.keep_next
            && let Some(next) = items.get(1)
            && !matches!(next.role, Role::Heading(_))
        {
            let below = if item.style.snap || plan.styles.settings["bodyText"]["snapTopToGrid"] == true {
                snap(title)
            } else {
                title
            };
            let min_lines = min_lines.max(next.initial().map_or(1, |cap| cap.sink));
            let gap = if let Content::Control(Control::Skip(amount)) = &next.content { *amount } else { 0. };
            if top + below + min_lines as f64 * grid + gap > limit + FIT_EPS {
                self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                return;
            }
        }
        self.top = top - offset;
        self.cursor = FlowCursor { page_index: page, ..FlowCursor::default() };
    }
}
