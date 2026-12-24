//! Cuts through mixed-height child rows. A continuation uses the same
//! measured paragraphs and can repeat a title of a different height.
use super::{
    Content, Error, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Result, Slice,
    cuts::Row, floats,
};
use crate::{
    BlockKind,
    layout::{
        inset::{Cursor, Span},
        measure::explained::numbers,
    },
    markup::ListKind,
    runtime::Job,
};

pub(super) fn can_split(item: &Item, config: FlowRunConfig) -> bool {
    matches!(&item.content, Content::Inset(frame) if frame.rows() > 1 &&
        (!frame.keep || item.height() > config.col_height + FIT_EPS))
}

/// Whether the end of a listing leaves room for the first three lines of
/// the list about its callouts.
fn explained(plan: &Geometry<'_>, item: &Item, next: &Item) -> bool {
    let block = |it: &Item| plan.chapters.get(it.id.chapter).and_then(|c| c.block(it.id.index));
    let v = &plan.styles.settings["codeStyle"]["callouts"];
    next.id.chapter == item.id.chapter
        && next.id.index == item.id.index + 1
        && block(next).is_some_and(|b| matches!(b.kind, BlockKind::ListItem(ListKind::Ordered, 1, _)))
        && block(item).is_some_and(|b| numbers(b).next().is_some())
        && v["show"] != "none"
        && v["list"]["keepWithListing"] != false
}

pub(super) fn snap(y: f64, grid: f64) -> f64 {
    if grid > 0. { ((y - 0.01) / grid).ceil() * grid } else { y }
}

fn after(cursor: FlowCursor, item: &Item, ink: f64, grid: f64, limit: f64) -> (FlowCursor, bool) {
    // Limit only the grid space and bottom margin, never the ink.
    let snapped = snap(ink + item.style.after, grid);
    let used_height = if item.style.snap { snapped.min(limit.max(ink)) } else { ink };
    (
        FlowCursor {
            page_index: cursor.page_index,
            col_index: cursor.col_index,
            used_height,
            blocks_in_col: cursor.blocks_in_col + 1,
            pending_spacing: if item.style.snap { 0. } else { item.style.after },
            ..FlowCursor::default()
        },
        item.style.snap && used_height == snapped,
    )
}

fn origin(cursor: FlowCursor, before: f64, snap_top: bool, grid: f64) -> f64 {
    if cursor.blocks_in_col == 0 {
        return cursor.used_height;
    }
    let y = cursor.used_height + cursor.owed(true).max(before);
    if snap_top || cursor.regains_under { snap(y, grid) } else { y }
}

impl Flow {
    /// Returns whether the whole box is placed. The band it stands in may
    /// have to be set again first.
    pub(super) fn split_panel(
        &mut self,
        plan: &Geometry<'_>,
        (items, index, start): (&[Item], usize, Cursor),
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
        job: &Job<'_>,
    ) -> Result<bool> {
        let item = &items[index];
        let Content::Inset(frame) = &item.content else { unreachable!() };
        let wide = item.style.span && plan.styles.page.banded();
        let cols = if wide { 1 } else { config.cols_per_page };
        if wide {
            let page = self.cursor.page_index;
            let head = self.group(page).offset(page, 0, true);
            let used = out
                .slices
                .iter()
                .rev()
                .take_while(|s| s.page == page as usize)
                .map(|s| s.y + s.depth + out.gap(s))
                .chain((0..config.cols_per_page).map(|c| self.top + self.group(page).top(page, c)))
                .chain(seats.side_foot(page, self.band))
                .fold(self.top, f64::max)
                - head;
            // The band closes on the grid of the page.
            let used = if used > 0. { snap(head + used, config.baseline_grid) - head } else { used };
            self.top = 0.;
            self.cursor = FlowCursor {
                page_index: page,
                used_height: used,
                blocks_in_col: u32::from(used > 0.),
                pending_spacing: self.cursor.pending_spacing,
                exact_spacing: self.cursor.exact_spacing,
                ..FlowCursor::default()
            };
        }
        let grid = config.baseline_grid;
        self.deferred_cap = false;
        let mut start = start;
        let mut attempts = 0;
        let explained = items.get(index + 1).is_some_and(|next| explained(plan, item, next));
        while start.row < frame.rows() {
            job.cancel.check()?;
            if self.escaped() {
                return Ok(false);
            }
            self.open_band(plan, seats, (index, Row::Part(start)), out);
            if self.cursor.page_index as usize >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            self.live.open(seats, self.cursor.page_index, false, None);
            self.live.enter(seats, self.cursor.page_index, self.band, self.top, false);
            if wide {
                self.live.cut_at(None, false);
            } else {
                self.live.follow(&self.cursor);
            }
            let cursor = self.cursor;
            let group = self.group(cursor.page_index);
            let top = group.offset(cursor.page_index, cursor.col_index, wide);
            let height = group.available(cursor.page_index, cursor.col_index, wide, config.col_height);
            let occupied = cursor.blocks_in_col > 0;
            let mut y = origin(cursor, item.style.before, frame.snap_top, grid);
            if occupied {
                if start.row == 0 {
                    y += plan.levers.above(index);
                }
            } else {
                y += plan.levers.head(cursor.page_index, cursor.col_index);
            }
            let height = self.cutting.cut.filter(|_| !wide).map_or(height, |cut| height.min(cut));
            let mut room = height - y - self.top;
            if explained && frame.depth(Span { start, end: Cursor::at(frame.rows()) }) <= room + 0.01 {
                let kept = 3. * grid;
                room -= if kept < room / 2. { kept } else { 0. };
            }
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
            let (next, grid_end) = after(cursor, item, y + natural, grid, height - self.top);
            let bottom = next.used_height;
            out.slices.push(Slice {
                item: index,
                page: cursor.page_index as usize,
                column: cursor.col_index as usize,
                y: top + self.top + y,
                depth: bottom - y,
                wide,
                before: y - cursor.used_height,
                grid_end,
                floating: false,
                lines: span.lines(),
            });
            self.cursor = next;
            self.live.boxed(seats, index, last);
            if !last {
                self.page(PageBreak::Column, false, cols, out)
            } else if wide {
                self.top += top + bottom;
                self.band += 1;
                self.opener_above = false;
                self.cursor = FlowCursor { page_index: cursor.page_index, ..FlowCursor::default() };
                self.live.enter(seats, cursor.page_index, self.band, self.top, false);
            }
            start = end;
        }
        Ok(true)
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
        s.depth = if items[s.item].style.snap {
            snap(s.y + height + items[s.item].style.after, grid).min(limit) - s.y
        } else {
            height
        };
        s.grid_end = false;
    }
}
