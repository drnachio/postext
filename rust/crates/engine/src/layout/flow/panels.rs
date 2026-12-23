//! Cuts through mixed-height child rows. A continuation uses the same
//! measured paragraphs and can repeat a title of a different height.
use super::{
    Content, Error, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Result, Slice,
    floats,
};
use crate::{
    layout::inset::{Cursor, Span},
    runtime::Job,
};

pub(super) fn can_split(item: &Item, config: FlowRunConfig) -> bool {
    matches!(&item.content, Content::Inset(frame) if frame.rows() > 1 &&
        (!frame.keep || item.height() > config.col_height + FIT_EPS))
}

fn snap(y: f64, grid: f64) -> f64 {
    if grid > 0. { ((y - 0.01) / grid).ceil() * grid } else { y }
}

/// The first, unbalanced visit to a band may have a different depth.
/// Advance with each sheet so a cap offered for continuation N cannot
/// be applied to a different continuation after an earlier cut moves.
pub(super) struct Offer {
    cursor: Cursor,
    room: f64,
}
impl Offer {
    pub fn first(room: f64) -> Self {
        Self { cursor: Cursor::default(), room }
    }
}

struct Fit {
    cursor: Cursor,
    mean: f64,
    tallest: f64,
    slack: f64,
}

// A box is one item in the body solver. For its closing band consult
// the source rows, including the continuation's own header. Each trial
// is bounded by the columns of one sheet and uses no layout buffers.
fn closing_cut(
    item: &Item,
    start: Cursor,
    y: f64,
    room: f64,
    cfg: FlowRunConfig,
    earlier: &mut Option<Offer>,
    deferred: bool,
) -> Option<super::Cut> {
    let Content::Inset(frame) = &item.content else { return None };
    let grid = cfg.baseline_grid;
    let columns = f64::from(cfg.cols_per_page);
    let try_columns = |mut row: Cursor, limit: f64| -> Option<Fit> {
        let mut total = 0.;
        let mut tallest = 0_f64;
        let mut spare = 0.;
        for c in 0..cfg.cols_per_page {
            let at = if c == 0 { y } else { 0. };
            let end = frame.cut(row, limit - at, cfg.col_height)?;
            let natural = at + frame.depth(Span { start: row, end });
            let spent = if item.style.snap { snap(natural + item.style.after, grid).min(limit) } else { natural };
            total += spent;
            tallest = tallest.max(spent);
            spare += ((limit - natural + FIT_EPS) / grid).floor().max(0.);
            row = end;
            if end.row == frame.rows() {
                spare += f64::from(cfg.cols_per_page - c - 1) * ((limit + FIT_EPS) / grid).floor();
                break;
            }
        }
        Some(Fit {
            cursor: row,
            mean: snap(total / columns, grid).max(grid),
            tallest,
            slack: (spare / columns).floor() * grid,
        })
    };
    let previous = earlier.take().and_then(|b| try_columns(b.cursor, b.room));
    let current = try_columns(start, room)?;
    if current.cursor.row != frame.rows() {
        if let Some(old) = previous
            && old.cursor.row < frame.rows()
        {
            *earlier = Some(Offer { cursor: old.cursor, room: cfg.col_height });
        }
        return None;
    }
    let prior = previous.as_ref().filter(|v| !deferred && v.cursor.row == frame.rows() && v.mean < room - FIT_EPS);
    let lo = prior.map_or(current.mean, |v| v.mean);
    let delayed = deferred || previous.is_some() && prior.is_none();
    for step in 0..=3 - u32::from(delayed) {
        let mut depth = lo + f64::from(step) * grid;
        if depth >= room - FIT_EPS {
            break;
        }
        if let Some(fit) = try_columns(start, depth)
            && fit.cursor.row == frame.rows()
        {
            // A delivered first proposal can reclaim spare lines once.
            // If that fails, restore the actual delivered cut.
            if step == 0
                && fit.slack > 0.
                && fit.slack < depth
                && try_columns(start, depth - fit.slack).is_some_and(|t| t.cursor.row == frame.rows())
            {
                depth -= fit.slack;
            }
            return Some(super::Cut { depth, natural: current.tallest, after_layout: false });
        }
    }
    None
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
                .map(|s| s.y + s.depth + out.gap(s) - space.group(page, self.band).top(page, s.column as u32))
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
        let snap = |y| snap(y, grid);
        let deferred = std::mem::take(&mut self.deferred_cap);
        let mut earlier = self.earlier_panel.take();
        let mut start = Cursor::default();
        let mut attempts = 0;
        while start.row < frame.rows() {
            job.cancel.check()?;
            let cursor = self.cursor;
            if cursor.page_index as usize >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            let group = space.group(cursor.page_index, self.band);
            let top = group.offset(cursor.page_index, cursor.col_index, wide);
            let height = group.available(cursor.page_index, cursor.col_index, wide, config.col_height);
            let occupied = cursor.blocks_in_col > 0;
            let mut y = cursor.used_height;
            if occupied {
                y += cursor.pending_spacing.max(item.style.before);
                if frame.snap_top || cursor.regains_under {
                    y = snap(y);
                }
            }
            let key = (cursor.page_index as usize, self.band);
            if cols > 1
                && self.closing
                && plan.styles.page.balance
                && grid > 0.
                && cursor.col_index == 0
                && cursor.used_height <= 0.
                && (!occupied || cursor.blocks_in_col == 1 && self.top > 0.)
                && space.can_balance(cursor.page_index, self.band)
                && group.occupancy(cursor.page_index, cols).extra == 0.
                && let Some(mut cut) =
                    closing_cut(item, start, y, height - self.top, config, &mut earlier, deferred && start.row == 0)
            {
                cut.depth += self.top;
                cut.natural += self.top;
                out.caps.insert(key, cut);
            }
            let height = out.caps.get(&key).map_or(height, |cut| height.min(cut.depth));
            let room = height - y - self.top;
            let end = if let Some(end) = frame.cut(start, room, config.col_height) {
                end
            } else if occupied
                || (self.top + config.col_height - height > grid
                    && attempts < 4
                    && frame.depth(Span { start, end: Cursor::at(frame.rows()) }) <= config.col_height + FIT_EPS)
            {
                attempts += 1;
                self.page(PageBreak::Column, false, cols, out);
                continue;
            } else {
                // An arbitrary cut here could leave a single text line
                // on either side or detach a child from its own frame.
                // Keep all the remaining rows and warn on the final pass.
                Cursor::at(frame.rows())
            };
            attempts = 0;
            let last = end.row == frame.rows();
            let span = Span { start, end };
            let natural = frame.depth(span);
            if span.parallel() {
                out.streams.insert((index, start.row), span);
            }
            if last && natural > room + FIT_EPS {
                out.callout_excess.insert(index, natural - room);
            }
            // Each fragment pays the bottom margin. Grid space may
            // consume the last fraction of a line, never the ink.
            let snapped = snap(y + natural + item.style.after);
            let bottom = if item.style.snap { snapped.min((height - self.top).max(y + natural)) } else { y + natural };
            out.slices.push(Slice {
                item: index,
                page: cursor.page_index as usize,
                column: cursor.col_index as usize,
                y: top + self.top + y,
                depth: bottom - y,
                wide,
                before: y - cursor.used_height,
                grid_end: item.style.snap && snapped == bottom,
                floating: false,
                lines: span.lines(),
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
                self.top += top + bottom;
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
    let mut page = 0;
    let mut band = 0;
    for i in 0..out.slices.len() {
        let s = &out.slices[i];
        if page != s.page {
            page = s.page;
            band = 0;
        }
        if s.wide && !s.floating {
            band += 1;
        }
        let Content::Inset(frame) = &items[s.item].content else { continue };
        if s.wide
            || !out.slices.get(i + 1).is_some_and(|next| !next.wide && (next.page, next.column) != (s.page, s.column))
        {
            continue;
        }
        // A continuation at the head has no space above it to
        // stretch. A decorative opening on a new sheet is hidden
        // in text flow. The same heading mid-page is visible.
        if s.lines.start != 0 || i == 0 {
            continue;
        }
        let prev = &out.slices[i - 1];
        if (prev.page, prev.column) != (s.page, s.column)
            || prev.wide && (prev.y <= FIT_EPS || !matches!(items[prev.item].content, Content::Designed(_)))
        {
            continue;
        }
        let limit = out.caps.get(&(page, band)).map_or(config.col_height, |cut| cut.depth);
        let bottom = ((limit + FIT_EPS) / grid).floor() * grid;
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
        s.depth = if items[s.item].style.snap && s.lines.end < frame.rows() {
            snap(s.y + height + items[s.item].style.after, grid).min(limit) - s.y
        } else {
            height
        };
        s.grid_end = false;
    }
}
