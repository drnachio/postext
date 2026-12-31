//! Cuts through mixed-height child rows. A continuation uses the same
//! measured paragraphs and can repeat a title of a different height.
use super::{
    Content, Error, FIT_EPS, Flow, FlowCursor, FlowRunConfig, FlowRunOutput, Geometry, Item, PageBreak, Pagination,
    Result, SLICE_U32_STRIDE, Slice, cuts::Row, floats, heading, lists, others::Others, turns::Turns,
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
use postext_layout::paginate::HeadingRewind;
use std::sync::Arc;

/// A column when a box goes from it to the next one, with the
/// headings over that box still in it.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Exit {
    /// Index of the box.
    pub item: usize,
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

/// The box that the headings at the start of `items` stand over, or the box
/// that comes first. On a page of one column none stands across it.
fn headed(items: &[Item], columns: u32) -> Option<usize> {
    let at = items.iter().position(|i| !matches!(i.role, Role::Heading(_)))?;
    let item = &items[at];
    let free = items[1..=at].iter().all(|i| i.style.break_before == PageBreak::Auto);
    (free && !(item.style.span && columns > 1) && matches!(&item.content, Content::Inset(f) if f.floating.is_none()))
        .then_some(at)
}

/// Whether `items` start with headings over a box that breaks. The box is
/// not set in one run with them.
pub(super) fn titled(items: &[Item], config: FlowRunConfig) -> bool {
    headed(items, config.cols_per_page).is_some_and(|at| at > 0 && can_split(&items[at], config))
}

/// Where the headings over a box that breaks begin, `end` being the box.
pub(super) fn titles(items: &[Item], start: usize, end: usize, config: FlowRunConfig) -> usize {
    if !items.get(end).is_some_and(|i| can_split(i, config) && !(i.style.span && config.cols_per_page > 1)) {
        return end;
    }
    let titles = items[start..end].iter().rev().take_while(|i| matches!(i.role, Role::Heading(_))).count();
    if start + titles < end { end - titles } else { end }
}

/// The first box after the first item that left the last column of a page,
/// or the first heading over it. Headings that begin the run stay behind.
pub(super) fn left(items: &[Item], out: &FlowRunOutput, columns: u32) -> Option<usize> {
    let places = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
    places.windows(2).find_map(|pair| {
        let (before, at) = (&pair[0], &pair[1]);
        let index = at[0] as usize;
        (at[2] > before[2] && before[3] + 1 == columns && at[4] == 0 && index > 0).then_some(())?;
        headed(&items[index..], columns)?;
        // The kernel cannot take back a title of an earlier run.
        let title = |i: &&Item| matches!(i.role, Role::Heading(_)) && i.style.keep_next;
        let first = index - items[..index].iter().rev().take_while(title).count();
        Some(if first > 0 { first } else { index })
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

/// The cursor under an item whose last line ends at `ink`. The space below it
/// ends on the grid if `snaps` is set.
pub(super) fn after(
    cursor: FlowCursor,
    (item, snaps): (&Item, bool),
    ink: f64,
    grid: f64,
    limit: f64,
) -> (FlowCursor, bool) {
    // Limit only the grid space and bottom margin, never the ink.
    let snapped = snap(ink + item.style.after, grid);
    let used_height = if snaps { snapped.min(limit.max(ink)) } else { ink };
    (
        FlowCursor {
            page_index: cursor.page_index,
            col_index: cursor.col_index,
            used_height,
            blocks_in_col: cursor.blocks_in_col + 1,
            pending_spacing: if snaps { 0. } else { item.style.after },
            balanced: cursor.balanced,
            ..FlowCursor::default()
        },
        snaps && used_height == snapped,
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

/// A column under some titles.
pub(super) struct Under {
    cursor: FlowCursor,
    ink: f64,
    space: f64,
}

/// The space above an item in the middle of a run, once the first one stands.
fn skip(cursor: &mut FlowCursor, items: &[Item], item: usize, height: f64) -> f64 {
    let skip = if item > 0 { items[item].skip } else { 0. };
    let taken = skip.min(height - cursor.used_height).max(0.);
    cursor.used_height += taken;
    taken
}

/// Whether `room` under the first `count` titles of `items` is enough for
/// text. Without it they go on by themselves.
fn holds_text(plan: &Geometry<'_>, items: &[Item], count: usize, room: f64) -> bool {
    let least = plan.styles.body.widows.max(1) as f64 * plan.styles.body.text.leading;
    room >= least + heading::space_after(plan, &items[count - 1], Some(&items[count])) - FIT_EPS
}

/// The lines of some titles in a column of a page.
fn title_rows(titles: &[Item], first: usize, at: (u32, u32), mut turns: Option<&mut Turns<'_>>) -> Vec<usize> {
    let rows = |(i, t): (usize, &Item)| turns.as_mut().map_or_else(|| t.lines(), |s| s.title(t, first + i, at));
    titles.iter().enumerate().map(rows).collect()
}

impl Flow {
    /// The depth of a column down to the cut of its band.
    pub(super) fn above_cut(&self, depth: f64, page: u32, column: u32) -> f64 {
        self.group(page).above(self.cutting.cut, depth, page, column)
    }

    /// Where the text of the column starts.
    fn head(&self) -> f64 {
        let (page, column) = (self.cursor.page_index, self.cursor.col_index);
        self.group(page).offset(page, column, false) + self.top
    }

    /// The column under the first titles of `items`, with the lines of each.
    /// None if one of them ends below `height`.
    pub(super) fn under<'i>(
        &self,
        plan: &Geometry<'_>,
        (items, rows): (&'i [Item], &[usize]),
        shown: impl Fn(usize) -> &'i Item,
        height: f64,
        grid: f64,
    ) -> Option<Under> {
        let mut cursor = self.cursor;
        let (mut ink, mut space) = (0., 0.);
        for (i, &lines) in rows.iter().enumerate() {
            let title = shown(i);
            space += skip(&mut cursor, items, i, height);
            let above = cursor.used_height;
            let y = origin(cursor, title.style.before, false, grid);
            let foot = y + title.height() * lines.max(1) as f64;
            ink = self.head() + foot;
            space += y - above;
            let next = &items[i + 1];
            let snaps =
                title.style.snap && !heading::runs(plan, &items[i], Some(next), heading::meets(plan, title, next));
            cursor = after(cursor, (title, snaps), foot, grid, height).0;
            if foot > height + FIT_EPS {
                return None;
            }
        }
        Some(Under { cursor, ink, space })
    }

    /// What the column holds when the box at the start of `items`, or under
    /// the headings there, finds no room in it and goes to the next one.
    pub(super) fn exit(
        &mut self,
        plan: &Geometry<'_>,
        (all, index): (&[Item], usize),
        config: FlowRunConfig,
        (seats, mut turns): (&floats::Seats<'_>, Option<&mut Turns<'_>>),
    ) -> Option<Exit> {
        let cursor = self.cursor;
        let items = &all[index..];
        // A title across the page looks for its room by itself.
        let at = headed(items, config.cols_per_page).filter(|&at| !items[..at].iter().any(heading::opens_band))?;
        // Under a title across the page they are all that the column holds.
        if at > 0 && (self.opener_above && cursor.trailing_headings > 0 || !items[0].style.keep_next) {
            return None;
        }
        // As the column measures it.
        let place = (cursor.page_index, cursor.col_index);
        let rows = title_rows(&items[..at], index, place, turns.as_deref_mut());
        if at > 1 && !self.between_fits(plan, (all, index, &rows), config, (seats, turns.as_deref_mut())) {
            return None;
        }
        let others = turns.map(|t| t.others);
        let shown = |i: usize| others.and_then(|o| o.at(index + i, place)).map_or(&items[i], |o| o);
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
        let height = self.above_cut(height, cursor.page_index, cursor.col_index) - self.top;
        let grid = config.baseline_grid;
        let head = self.head();
        let Under { mut cursor, ink, mut space } = self.under(plan, (items, &rows), shown, height, grid)?;
        if at > 0 && !holds_text(plan, items, at, height - snap(cursor.used_height + cursor.pending_spacing, grid)) {
            return None;
        }
        let item = shown(at);
        let Content::Inset(frame) = &item.content else { return None };
        space += skip(&mut cursor, items, at, height);
        let room = height - origin(cursor, item.style.before, frame.snap_top, grid);
        let stays = if can_split(item, config) {
            let cuts = |room: f64| frame.cut(Cursor::default(), room, full(frame, config)).is_some();
            cuts(room) && (at == 0 || self.live.begins(seats, item, &cursor, cuts))
        } else {
            frame.depth(0..frame.rows()) <= room + FIT_EPS
        };
        let last = config.cols_per_page > 1 && cursor.col_index + 1 == config.cols_per_page;
        // Nothing is won if the whole column does not hold them either.
        let stays = stays || heads && cursor.used_height + frame.depth(0..frame.rows()) > config.col_height + FIT_EPS;
        (!stays).then_some(Exit { item: index + at, foot: head + cursor.used_height, ink, space, last })
    }

    /// What stands between the titles from `i` on and their box finds its
    /// place while the titles are still in the column that they leave. Returns
    /// the space above them that stays there.
    pub(super) fn leave_titles(
        &mut self,
        plan: &Geometry<'_>,
        (items, i): (&[Item], usize),
        exit: &Exit,
        config: FlowRunConfig,
        (seats, mut turns): (&floats::Seats<'_>, Option<&mut Turns<'_>>),
    ) -> f64 {
        let (page, column) = (self.cursor.page_index, self.cursor.col_index);
        let rows = title_rows(&items[i..exit.item], i, (page, column), turns.as_deref_mut());
        let others = turns.map(|t| t.others);
        let grid = config.baseline_grid;
        let mut space = exit.space;
        for at in 1..=exit.item - i {
            // What found its place under one title leaves less for the next.
            let height = self.group(page).available(page, column, false, config.col_height);
            let height = self.above_cut(height, page, column) - self.top;
            let shown = |n: usize| others.and_then(|o| o.at(i + n, (page, column))).map_or(&items[i + n], |o| o);
            let Some(mut set) = self.under(plan, (&items[i..], &rows[..at]), shown, height, grid) else { return space };
            let room = height - snap(set.cursor.used_height + set.cursor.pending_spacing, grid);
            if i + at == exit.item && at > 1 && !holds_text(plan, &items[i..], at, room) {
                return space;
            }
            let titles = at as u32;
            let mut under = FlowCursor {
                used_height: set.cursor.used_height,
                blocks_in_col: self.cursor.blocks_in_col + titles,
                trailing_headings: self.cursor.trailing_headings + titles,
                ..self.cursor
            };
            self.live.start(seats, i + at, items.get(i + at), &mut under);
            space = set.space + skip(&mut set.cursor, &items[i..], at, height);
        }
        exit.space
    }

    /// Take the titles that close the column back, where a box that they stand
    /// over goes on whole. Titles that are all it holds go with the box only
    /// from a column that something made short, or the next one would open in
    /// the same way. Returns the first of them.
    fn take_back(
        &mut self,
        items: &[Item],
        index: usize,
        (whole, grid, foot, depth): (f64, f64, f64, f64),
        out: &mut Pagination,
    ) -> Option<usize> {
        let c = self.cursor;
        let run = c.trailing_headings as usize;
        let at = out.slices.len().checked_sub(run).filter(|_| run > 0)?;
        let first = out.slices[at].item;
        let kept = |s: &Slice| {
            let item = &items[s.item];
            matches!(item.role, Role::Heading(_)) && item.style.keep_next && !item.style.span && !s.floating
        };
        // One that text runs beside takes no titles along.
        if first + run != index || items[index].wrap().is_some() || !out.slices[at..].iter().all(kept) {
            return None;
        }
        if c.blocks_in_col as usize == run {
            let moves = if self.left_short.0 == index { self.left_short.1 } else { 0 };
            let short = foot < whole - grid && depth <= whole + 0.01 && moves < 4;
            if !short || self.cutting.cut.is_some() {
                return None;
            }
            self.left_short = (index, moves + 1);
        }
        let mut spacing = 0.;
        for s in out.slices.drain(at..) {
            spacing += s.before + out.gaps.remove(&(s.page, s.column, s.item)).unwrap_or(0.);
        }
        let event = HeadingRewind { page: c.page_index, column: c.col_index, spacing };
        self.live.rewound(event);
        *out.heading_space.entry((c.page_index as usize, self.band, c.col_index as usize)).or_default() += spacing;
        Some(first)
    }

    /// A box that is not divided finds no room under titles that an earlier
    /// run set, and they are all that its short column holds. They leave with
    /// it. Returns the first of them.
    pub(super) fn follow_whole(
        &mut self,
        (items, index): (&[Item], usize),
        config: FlowRunConfig,
        others: Option<&Others>,
        out: &mut Pagination,
    ) -> Option<usize> {
        let c = self.cursor;
        let own = &items[index];
        let across = own.style.span && config.cols_per_page > 1;
        if c.trailing_headings == 0 || c.trailing_headings != c.blocks_in_col || across || can_split(own, config) {
            return None;
        }
        let shown = others.and_then(|o| o.at(index, (c.page_index, c.col_index))).map_or(own, |o| o);
        let Content::Inset(frame) = &shown.content else { return None };
        let foot = self.group(c.page_index).available(c.page_index, c.col_index, false, config.col_height) - self.top;
        let depth = frame.depth(0..frame.rows());
        if origin(c, own.style.before, frame.snap_top, config.baseline_grid) + depth <= foot + FIT_EPS {
            return None;
        }
        self.take_back(items, index, (config.col_height, config.baseline_grid, foot, depth), out)
    }

    /// Returns the item to go on with: the next one once the whole box is
    /// placed, or an earlier one. The band it stands in may have to be set
    /// again first.
    pub(super) fn split_panel(
        &mut self,
        plan: &Geometry<'_>,
        (items, index, start): (&[Item], usize, Cursor),
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
        (job, mut turns): (&Job<'_>, Option<&mut Turns<'_>>),
    ) -> Result<usize> {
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
                return Ok(index);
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
                self.live.cut_at(self.cutting.cut, false);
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
            let height = if wide { height } else { self.above_cut(height, cursor.page_index, cursor.col_index) };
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
            let rows = |room: f64| frame.cut(start, room, full(frame, config)).filter(|_| divides);
            if let Some([from, foot]) = hole.flatten() {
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
                } else if attempts < 4
                    && self.live.room_for_rows(seats, (index, item), cursor.col_index, |space| {
                        rest <= space + FIT_EPS || rows(space).is_some()
                    })
                {
                    attempts += 1;
                    self.page(PageBreak::Column, false, cols, out);
                    continue;
                }
            }
            // Objects can take the columns of many pages whole.
            let taken = height - self.top < 0.5;
            let tries = if taken { 64 } else { 8 };
            let cut = frame.cut(start, room, full(frame, config)).filter(|end| divides || end.row == frame.rows());
            let end = if let Some(end) = cut {
                end
            } else if occupied
                || (self.top + config.col_height - height > grid
                    && (attempts < 4 && rest <= full(frame, config) + FIT_EPS
                        || attempts < tries && rows(full(frame, config)).is_some()))
            {
                attempts += 1;
                let titles = if start.row == 0 && !wide {
                    self.take_back(items, index, (config.col_height, grid, height - self.top, rest), out)
                } else {
                    None
                };
                self.page(PageBreak::Column, false, cols, out);
                if let Some(first) = titles {
                    return Ok(first);
                }
                continue;
            } else if taken && attempts < tries {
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
            let (mut next, grid_end) = after(cursor, (item, item.style.snap), y + natural, grid, height - self.top);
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
                return Ok(index + 1);
            }
            start = end;
        }
    }
}
