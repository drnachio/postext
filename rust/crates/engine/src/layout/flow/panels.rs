//! Cuts through mixed-height child rows. A continuation uses the same
//! measured paragraphs and can repeat a title of a different height.
use super::{
    Content, Error, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Result, Slice,
    floats,
};
use crate::runtime::Job;

pub(super) fn can_split(item: &Item, config: FlowRunConfig) -> bool {
    matches!(&item.content, Content::Inset(frame) if frame.rows() > 1 &&
        (!frame.keep || item.height() > config.col_height + FIT_EPS))
}

impl Flow {
    pub(super) fn split_panel(
        &mut self,
        plan: &Geometry<'_>,
        source: (&Item, usize),
        config: FlowRunConfig,
        space: &floats::Space,
        out: &mut Pagination,
        job: &Job<'_>,
    ) -> Result<()> {
        let (item, index) = source;
        let Content::Inset(frame) = &item.content else { unreachable!() };
        let wide = item.style.span && config.cols_per_page > 1;
        let cols = if wide { 1 } else { config.cols_per_page };
        if wide {
            let page = self.cursor.page_index;
            let used = out
                .slices
                .iter()
                .rev()
                .take_while(|s| s.page == page as usize)
                .map(|s| s.y + s.depth - space.top(page, s.column as u32))
                .fold(self.top, f64::max);
            self.top = 0.;
            self.cursor = FlowCursor {
                page_index: page,
                used_height: used,
                blocks_in_col: u32::from(used > 0.),
                pending_spacing: self.cursor.pending_spacing,
                ..FlowCursor::default()
            };
        }
        let grid = config.baseline_grid;
        let snap = |y: f64| if grid > 0. { ((y - 0.01) / grid).ceil() * grid } else { y };
        let mut start = 0;
        let mut attempts = 0;
        while start < frame.rows() {
            job.cancel.check()?;
            let cursor = self.cursor;
            if cursor.page_index as usize >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            let top = space.offset(cursor.page_index, cursor.col_index, wide);
            let height = space.available(cursor.page_index, cursor.col_index, wide, config.col_height);
            let occupied = cursor.blocks_in_col > 0;
            let mut y = cursor.used_height;
            if occupied {
                y += cursor.pending_spacing.max(item.style.before);
                if frame.snap_top || cursor.regains_under {
                    y = snap(y);
                }
            }
            let room = height - y - self.top;
            let mut end = frame.fit(start, room);
            if end < frame.rows() {
                let min = frame.minimum.min(frame.rows() - start);
                end = end.min(frame.rows() - min).max(start);
                if end - start < min {
                    if occupied || (self.top + config.col_height - height > FIT_EPS && attempts < 4) {
                        attempts += 1;
                        self.page(PageBreak::Column, false, cols, out);
                        continue;
                    }
                    // If the minimum itself cannot fit in a full column,
                    // consume at least one indivisible child and report
                    // its overflow. This also guarantees forward progress.
                    end = frame.fit(start, room).max(start + 1);
                }
            }
            attempts = 0;
            let last = end == frame.rows();
            let natural = frame.depth(start..end);
            let bottom = if last && item.style.snap { snap(y + natural + item.style.after) } else { y + natural };
            out.slices.push(Slice {
                item: index,
                page: cursor.page_index as usize,
                column: cursor.col_index as usize,
                y: top + self.top + y,
                depth: bottom - y,
                wide,
                before: y - cursor.used_height,
                grid_end: last && item.style.snap,
                floating: false,
                lines: start..end,
            });
            self.cursor = FlowCursor {
                page_index: cursor.page_index,
                col_index: cursor.col_index,
                used_height: bottom,
                blocks_in_col: cursor.blocks_in_col + 1,
                pending_spacing: if item.style.snap { 0. } else { item.style.after },
                ..FlowCursor::default()
            };
            if !last {
                self.page(PageBreak::Column, false, cols, out)
            } else if wide {
                self.top += bottom;
                self.band += 1;
                self.cursor = FlowCursor { page_index: cursor.page_index, ..FlowCursor::default() };
            }
            start = end;
        }
        Ok(())
    }
}

/// A closing box can absorb the fraction of a baseline remaining
/// below it. Moving it a whole line would open a hole above the frame.
pub(super) fn balance_tails(plan: &Geometry<'_>, items: &[Item], out: &mut Pagination, config: FlowRunConfig) {
    let policy = &plan.styles.settings["headings"]["balancing"];
    let grid = config.baseline_grid;
    if config.cols_per_page < 2 || grid <= 0. || policy["enabled"] == false || policy["closingBox"] == "off" {
        return;
    }
    for i in 0..out.slices.len() {
        let s = &out.slices[i];
        let Content::Inset(frame) = &items[s.item].content else { continue };
        if s.wide
            || !out.slices.get(i + 1).is_some_and(|next| !next.wide && (next.page, next.column) != (s.page, s.column))
        {
            continue;
        }
        let bottom = out.last_cut(s.page).unwrap_or_else(|| (config.col_height / grid).floor() * grid);
        let height = frame.depth(s.lines.clone());
        let delta = bottom - s.y - height;
        if delta < -FIT_EPS {
            continue;
        }
        let shift = delta - ((delta + FIT_EPS) / grid).floor() * grid;
        let s = &mut out.slices[i];
        if shift > grid * 0.1 {
            s.y += shift;
            s.before += shift;
        }
        s.depth = height;
        s.grid_end = false;
    }
}
