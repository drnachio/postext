//! Cuts through mixed-height child rows. A continuation uses the same
//! measured paragraphs and can repeat a title of a different height.
use super::{
    Content, Error, FIT_EPS, Flow, FlowCursor, FlowRunConfig, FlowRunOutput, Geometry, Item, PageBreak, Pagination,
    Result, SLICE_U32_STRIDE, Slice, cuts::Row, floats, lists, turns::Turns,
};
use crate::{
    BlockKind,
    layout::{
        inset::{Cursor, Frame, Span},
        measure::explained::numbers,
    },
    markup::ListKind,
    runtime::Job,
    vdt::Role,
};
use std::sync::Arc;

/// A column when a box goes from it to the next one, with the
/// headings over that box still in it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Exit {
    pub foot: f64,
    /// The foot of the last heading.
    pub ink: f64,
    /// The space over the headings, which stays when they go.
    pub space: f64,
    /// It is the last of several columns.
    pub last: bool,
}

/// Whether no object may cross to the text after this box.
pub(super) fn barrier(item: &Item) -> bool {
    matches!(&item.content, Content::Inset(frame) if frame.barrier)
}

pub(super) fn can_split(item: &Item, config: FlowRunConfig) -> bool {
    matches!(&item.content, Content::Inset(frame) if frame.rows() > 1 &&
        (!frame.keep || item.height() > full(frame, config) + FIT_EPS))
}

/// The depth of a full column, as the box finds it further on.
fn full(frame: &Frame, config: FlowRunConfig) -> f64 {
    frame.column.unwrap_or(config.col_height)
}

/// Whether the first rows of a box fit in `room`.
pub(super) fn begins(frame: &Frame, room: f64, whole: f64) -> bool {
    frame.cut(Cursor::default(), room, frame.column.unwrap_or(whole)).is_some()
}

/// The box that the headings at the start of `items` stand over, or the box
/// that comes first.
fn headed(items: &[Item]) -> Option<usize> {
    let at = items.iter().position(|i| !matches!(i.role, Role::Heading(_)))?;
    let item = &items[at];
    let free = items[1..=at].iter().all(|i| i.style.break_before == PageBreak::Auto);
    (free && !item.style.span && matches!(&item.content, Content::Inset(f) if f.floating.is_none())).then_some(at)
}

/// Whether `items` start with headings over a box that breaks. The box is
/// not set in one run with them.
pub(super) fn titled(items: &[Item], config: FlowRunConfig) -> bool {
    headed(items).is_some_and(|at| at > 0 && can_split(&items[at], config))
}

/// Where the headings over a box that breaks begin, `end` being the box.
pub(super) fn titles(items: &[Item], start: usize, end: usize, config: FlowRunConfig) -> usize {
    if !items.get(end).is_some_and(|i| can_split(i, config) && !i.style.span) {
        return end;
    }
    let titles = items[start..end].iter().rev().take_while(|i| matches!(i.role, Role::Heading(_))).count();
    if start + titles < end { end - titles } else { end }
}

/// The first box after the first item that left the last column of a page,
/// or the first heading over it.
pub(super) fn left(items: &[Item], out: &FlowRunOutput, columns: u32) -> Option<usize> {
    let places = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
    places.windows(2).find_map(|pair| {
        let (before, at) = (&pair[0], &pair[1]);
        let index = at[0] as usize;
        (at[2] > before[2] && before[3] + 1 == columns && at[4] == 0 && index > 0).then_some(())?;
        headed(&items[index..])?;
        // The kernel cannot take back a title of an earlier run.
        let title = |i: &&Item| matches!(i.role, Role::Heading(_)) && i.style.keep_next;
        Some(index - items[..index].iter().rev().take_while(title).count()).filter(|at| *at > 0)
    })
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

pub(super) fn after(cursor: FlowCursor, item: &Item, ink: f64, grid: f64, limit: f64) -> (FlowCursor, bool) {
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
            balanced: cursor.balanced,
            ..FlowCursor::default()
        },
        item.style.snap && used_height == snapped,
    )
}

pub(super) fn origin(cursor: FlowCursor, before: f64, snap_top: bool, grid: f64) -> f64 {
    if cursor.blocks_in_col == 0 {
        return cursor.used_height;
    }
    let y = cursor.used_height + cursor.owed(true).max(before);
    if snap_top || cursor.regains_under { snap(y, grid) } else { y }
}

fn width(item: &Item) -> f64 {
    if let Content::Inset(frame) = &item.content { frame.width } else { 0. }
}

impl Flow {
    /// What the column holds when the box at the start of `items`, or under
    /// the headings there, finds no room in it and goes to the next one.
    pub(super) fn exit(
        &self,
        plan: &Geometry<'_>,
        items: &[Item],
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
    ) -> Option<Exit> {
        let mut cursor = self.cursor;
        let at = headed(items)?;
        let height =
            self.group(cursor.page_index).available(cursor.page_index, cursor.col_index, false, config.col_height);
        // Titles at the head of a column leave it if objects made it short.
        let heads = cursor.blocks_in_col == 0;
        if heads {
            let short = height - self.top < config.col_height - config.baseline_grid && self.cutting.cut.is_none();
            if at == 0 || !short || self.opener_above || !items[0].style.keep_next {
                return None;
            }
        }
        let height = self.cutting.cut.map_or(height, |cut| height.min(cut)) - self.top;
        let grid = config.baseline_grid;
        let (mut ink, mut space) = (0., 0.);
        for title in &items[..at] {
            let y = origin(cursor, title.style.before, false, grid);
            let foot = y + title.height() * title.lines().max(1) as f64;
            ink = self.top + foot;
            space += y - cursor.used_height;
            cursor = after(cursor, title, foot, grid, height).0;
            if foot > height + FIT_EPS {
                return None;
            }
        }
        // Without room for text under them the headings went on by themselves.
        let least = plan.styles.body.widows.max(1) as f64 * plan.styles.body.text.leading;
        if at > 0 && height - snap(cursor.used_height + cursor.pending_spacing, grid) < least - FIT_EPS {
            return None;
        }
        let Content::Inset(frame) = &items[at].content else { return None };
        let room = height - origin(cursor, items[at].style.before, frame.snap_top, grid);
        let stays = if can_split(&items[at], config) {
            let cuts = |room: f64| frame.cut(Cursor::default(), room, full(frame, config)).is_some();
            cuts(room) && (at == 0 || self.live.begins(seats, &items[at], &cursor, cuts))
        } else {
            frame.depth(0..frame.rows()) <= room + FIT_EPS
        };
        let last = config.cols_per_page > 1 && cursor.col_index + 1 == config.cols_per_page;
        // Nothing is won if the whole column does not hold them either.
        let stays = stays || heads && cursor.used_height + frame.depth(0..frame.rows()) > config.col_height + FIT_EPS;
        (!stays).then_some(Exit { foot: self.top + cursor.used_height, ink, space, last })
    }

    /// Returns whether the whole box is placed. The band it stands in may
    /// have to be set again first.
    pub(super) fn split_panel(
        &mut self,
        plan: &Geometry<'_>,
        (items, index, start): (&[Item], usize, Cursor),
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
        (job, mut turns): (&Job<'_>, Option<&mut Turns<'_>>),
    ) -> Result<bool> {
        let item = &items[index];
        let wide = item.style.span && plan.styles.page.banded();
        let cols = if wide { 1 } else { config.cols_per_page };
        // Right under another box across the page it stands on an empty band.
        let mut bare = wide && self.top > 0. && self.cursor.blocks_in_col == 0 && self.cursor.col_index == 0;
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
        let mut full_up = false;
        let explained = items.get(index + 1).is_some_and(|next| explained(plan, item, next));
        let turned = turns.as_ref().is_some_and(|t| !wide && t.others.wide(index).is_some());
        // The rows placed before, when the band is set again.
        let mut held = (turned && start.row > 0).then(|| {
            Arc::new(out.slices.iter().rfind(|s| s.item == index).map_or(item, |s| out.shown(items, s)).clone())
        });
        loop {
            job.cancel.check()?;
            if self.escaped() {
                return Ok(false);
            }
            self.open_band(plan, seats, (index, Row::Part(start)), items[index].id.chapter, out);
            if self.cursor.page_index as usize >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            // A page it needs whole opens without objects.
            self.live.open(seats, self.cursor.page_index, false, full_up.then_some(f64::INFINITY));
            self.live.enter(seats, self.cursor.page_index, self.band, self.top, false);
            if wide {
                self.live.cut_at(None, false);
            } else {
                self.live.follow(&self.cursor);
            }
            let cursor = self.cursor;
            if let Some(t) = turns.as_deref_mut().filter(|_| turned) {
                let part = out.parts.contains_key(&(cursor.page_index as usize)).then_some(cursor.page_index);
                t.others.part.set(part);
                let next = t
                    .others
                    .at(index, (cursor.page_index, cursor.col_index))
                    .cloned()
                    .unwrap_or_else(|| Arc::new(item.clone()));
                held = match held.take().filter(|_| start.row > 0) {
                    Some(prior) if width(&prior) != width(&next) => {
                        Some(t.resume(&prior, start.row, &next)?.map_or(prior, Arc::new))
                    }
                    Some(prior) => Some(prior),
                    None => Some(next),
                };
            }
            let item = held.as_deref().unwrap_or(item);
            let Content::Inset(frame) = &item.content else { unreachable!() };
            let group = self.group(cursor.page_index);
            let top = group.offset(cursor.page_index, cursor.col_index, wide);
            let height = group.available(cursor.page_index, cursor.col_index, wide, config.col_height);
            let occupied = cursor.blocks_in_col > 0;
            let mut y = if std::mem::take(&mut bare) && occupied || !wide && self.live.unread(cursor.col_index) {
                cursor.used_height
            } else {
                origin(cursor, item.style.before, frame.snap_top, grid)
            };
            let lever = if occupied || !wide && self.live.headed(cursor.col_index) {
                plan.levers.piece(index, out.standing(index))
            } else {
                0.
            };
            y += lever;
            let height = self.cutting.cut.filter(|_| !wide).map_or(height, |cut| height.min(cut));
            let mut room = height - y - self.top;
            let rest = frame.depth(Span { start, end: Cursor::at(frame.rows()) });
            if explained && rest <= room + 0.01 {
                let kept = 3. * grid;
                room -= if kept < room / 2. { kept } else { 0. };
            }
            // The rest of a box taller than a column stays together as soon
            // as a column can hold it.
            let divides = !frame.keep || rest > full(frame, config) + FIT_EPS;
            // A hole of the die parts the box: the rows above it stay there.
            let hole =
                (!wide).then(|| self.live.parting(seats, (index, item), cursor.col_index, (y, y + rest.min(room))));
            if let Some([from, foot]) = hole.flatten() {
                let rows = |room: f64| frame.cut(start, room, full(frame, config)).filter(|_| divides);
                let under = room - (foot - y);
                if rest <= under + 0.01 {
                    (self.cursor.used_height, self.cursor.pending_spacing) = (foot, 0.);
                    self.cursor.exact_spacing = None;
                    continue;
                }
                if rows(from - y).is_some() {
                    room = from - y;
                } else if occupied {
                    self.page(PageBreak::Column, false, cols, out);
                    continue;
                } else if rows(under).is_some() {
                    (self.cursor.used_height, self.cursor.pending_spacing) = (foot, 0.);
                    self.cursor.exact_spacing = None;
                    continue;
                }
            }
            let cut = frame.cut(start, room, full(frame, config)).filter(|end| divides || end.row == frame.rows());
            let end = if let Some(end) = cut {
                end
            } else if occupied
                || (self.top + config.col_height - height > grid
                    && attempts < 4
                    && rest <= full(frame, config) + FIT_EPS)
            {
                attempts += 1;
                self.page(PageBreak::Column, false, cols, out);
                continue;
            } else if height - self.top < 0.5 && attempts < 8 {
                // Objects take the whole column.
                (attempts, full_up) = (attempts + 1, true);
                self.page(PageBreak::Column, false, cols, out);
                continue;
            } else {
                // An arbitrary cut here could leave a single text line
                // on either side or detach a child from its own frame.
                // Keep all the remaining rows and warn on the final pass.
                Cursor::at(frame.rows())
            };
            (attempts, full_up) = (0, false);
            let last = end.row == frame.rows();
            let span = Span { start, end };
            let natural = frame.depth(span);
            if span.parallel() {
                out.streams.insert((index, start.row), span);
            }
            if last && natural > room + FIT_EPS {
                out.callout_excess.insert(index, natural - room);
            }
            let (mut next, grid_end) = after(cursor, item, y + natural, grid, height - self.top);
            next.balanced += lever;
            if wide {
                // Without room for text under its margin, or cut, a box
                // across the page ends with its own last line.
                let body = &plan.styles.body;
                let least = body.widows.max(1) as f64 * body.text.leading;
                let own = snap(y + natural, grid);
                let short = snap(y + natural + item.style.after, grid) + least > height - self.top + 0.01;
                if (!last || divides && short) && own <= height - self.top + 0.01 && item.style.snap {
                    next.used_height = own;
                }
            }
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
            if held.is_some() {
                out.pieces.insert((index, start.row), held.clone().unwrap());
            }
            if last && !wide {
                lists::under(plan, items.get(index + 1), y + natural, &mut next);
            }
            self.cursor = next;
            self.live.boxed(seats, (item, index), span, (!wide).then_some((cursor.col_index as usize, bottom)), last);
            if !last {
                self.page(PageBreak::Column, false, cols, out)
            } else if wide {
                self.top += top + bottom;
                self.band += 1;
                self.opener_above = false;
                self.cursor = FlowCursor { page_index: cursor.page_index, ..FlowCursor::default() };
                self.live.enter(seats, cursor.page_index, self.band, self.top, false);
            }
            if last {
                return Ok(true);
            }
            start = end;
        }
    }
}
