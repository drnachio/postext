//! Translate a solver's relative column numbers into the public sequence
//! of physical frames. A spanning item closes one band and opens another.
use super::{Column, Fragment, Geometry, Item, Pagination, Rect, Slice, append};
use crate::WritingMode;
use std::sync::Arc;

// Report the depth consumed from the available column space. Use the
// identical subtraction order during a single-page retained reflow.
pub(super) fn occupied(depth: f64, spent: f64) -> f64 {
    depth - (depth - spent)
}

#[derive(Clone, Copy, Default)]
pub(super) struct Position {
    bottom: f64,
    /// The last block is a box, which leaves at least no room under it.
    boxed: bool,
    remaining: Option<f64>,
    previous_depth: f64,
    // Grid snapping assigns the remaining depth from scratch.
    snapped: bool,
}

impl Position {
    // Cap the unspent space at the instant a new foot or balanced
    // cut takes effect. Do not round a balance by adding to used.
    fn trim(&self, depth: f64) -> f64 {
        match self.remaining {
            // Under a cut the last block may take more than there is.
            Some(free) if free < 0. && (self.previous_depth - depth).abs() < 1e-6 => free,
            Some(free) if self.previous_depth != depth => (free - (self.previous_depth - depth)).max(0.),
            Some(free) => free,
            None => depth,
        }
    }

    /// The kernel works in consumed height. The physical column debits
    /// leading space and block height separately. Keep both origins so a
    /// sequence of fractional line heights does not lose a rounding step.
    /// Text can end below the cut of its column. A box ends at it.
    pub(super) fn place(&mut self, depth: f64, top: f64, grid: f64, s: &Slice, boxed: bool) -> Slice {
        let available = self.trim(depth) - s.before;
        self.previous_depth = depth;
        let y = depth - available;
        self.bottom = s.y + s.depth;
        // A snapped block owns the space up to the grid line. Reuse
        // the break decision but charge from the physical cursor.
        let block = if s.grid_end && grid > 0. {
            let ticks = (((s.y - top) + s.depth) / grid).round();
            (ticks * grid - y).max(0.)
        } else {
            s.depth
        };
        let free = available - block;
        self.remaining = Some(if boxed { free.max(0.) } else { free });
        Slice { y, depth: block, ..s.clone() }
    }

    /// The text went back up beside an object, or on under it: the next
    /// block starts at `at` whatever stands above it.
    fn resume(&mut self, at: f64, top: f64, depth: f64) {
        if (at - self.bottom.max(top)).abs() > 0.01 {
            (self.remaining, self.previous_depth) = (Some(depth - (at - top)), depth);
            self.bottom = at;
        }
    }

    pub(super) fn used(self, depth: f64) -> f64 {
        if self.remaining.is_some() { depth - self.trim(depth) } else { occupied(depth, self.bottom) }
    }
}

/// A box and the band of a heading in whole lines end with their column.
fn held(item: &super::Item) -> bool {
    item.boxed() || item.style.band.is_some()
}

pub(super) struct Bands<'a> {
    layout: &'a Pagination,
    frames: Vec<Rect>,
    content: Rect,
    mode: WritingMode,
    axes: crate::Transform,
    float_side: bool,
    page: usize,
    band: usize,
    start: f64,
    // The title belongs to column zero even though all columns start
    // their body below it. Keep the public frame of that column intact.
    opener: Option<[f64; 2]>,
    columns: Vec<Column>,
    slots: Vec<Vec<usize>>,
    used: Vec<Position>,
    // Spanning items close groups in source order. Only pages with
    // earlier floats need to revisit the fragment list of a closed group.
    closed: Vec<usize>,
    extra: std::collections::BTreeMap<usize, Vec<usize>>,
    exclusions: std::collections::BTreeMap<usize, Vec<crate::TextExclusion>>,
}

impl<'a> Bands<'a> {
    pub fn new(
        layout: &'a Pagination,
        page: usize,
        content: Rect,
        style: &crate::PageStyle,
        frames: Vec<Rect>,
    ) -> Self {
        let n = frames.len();
        Self {
            layout,
            page,
            frames,
            content,
            mode: style.writing,
            axes: style.page_to_flow(style.trim()),
            float_side: style.has_float_side(),
            band: 0,
            start: 0.,
            opener: None,
            columns: Vec::with_capacity(n),
            slots: vec![Vec::new(); n],
            used: vec![Position::default(); n],
            closed: vec![],
            extra: Default::default(),
            exclusions: Default::default(),
        }
    }

    pub fn rect(&self, s: &Slice, item: &Item) -> Rect {
        if s.wide {
            if matches!(item.content, super::Content::Designed(_)) {
                return self.frames[0];
            }
            return self.content;
        }
        if let Some(&(x, width)) = self.layout.space.pinned.get(&s.item) {
            let axes = self.axes;
            let area = axes.bounds(self.content);
            let frame = Rect::new(area.x + x, area.y, width, area.height);
            return axes.inverse().map_or(frame, |back| back.bounds(frame));
        }
        super::floats::widths::frame(&self.frames, s, item)
    }

    fn cap(&self) -> Option<super::Cut> {
        self.layout.caps.get(&(self.page, self.band)).copied()
    }

    // Resolve the flow cursor once in the physical band. Keep the
    // solver's logical heights intact for remaining space and trials.
    pub fn fragment(&mut self, geometry: &Geometry<'_>, item: &Item, s: &Slice, frame: Rect) -> Fragment {
        self.enter(item, s);
        let selected = self.layout.stream(s);
        let place = |slice: &Slice, area: Rect| super::placed_fragment(geometry, item, slice, area, None, selected);
        if s.wide || s.floating {
            let foot = self.layout.space.lifted.get(&s.key()).map(|&y| frame.y + y);
            return super::placed_fragment(geometry, item, s, frame, foot, selected);
        }
        let cap = self.cap().filter(|cut| !cut.after_layout).map(|cut| cut.depth);
        let top = self.head(s.column);
        if let Some(heads) = self.opener
            && s.column == 0
            && matches!(item.role, super::Role::Heading(_))
            && !self.used[0].snapped
            && top == self.start
        {
            // The first column holds the design. Reconstruct the
            // remaining space by debiting the design and each leading
            // gap separately, as on a sheet with a single column.
            let origin = heads[0];
            let full = self.mode.depth(frame) - origin;
            let position = &mut self.used[0];
            if position.remaining.is_none() {
                position.remaining = Some(full - (position.bottom - origin));
                position.previous_depth = full;
            }
            let mut placed = position.place(
                cap.map_or(full, |h| h - origin),
                origin,
                geometry.styles.body.text.leading,
                s,
                held(item),
            );
            placed.y += origin;
            return place(&placed, frame);
        }
        if self.start == 0. {
            let position = &mut self.used[s.column];
            let depth = self.mode.depth(frame);
            if !position.snapped && !item.is_strip() {
                let free = self.layout.space.depth_for(s, depth);
                let height = if let Some(limit) = cap.filter(|limit| *limit <= top + free) {
                    if position.remaining.is_none() {
                        position.remaining = Some(free);
                        position.previous_depth = free;
                    }
                    let area = if self.mode.vertical() { limit } else { (frame.y + limit) - frame.y };
                    (area - top).max(0.)
                } else {
                    free
                };
                if self.layout.space.shaped.contains(&(s.page as u32, self.band, s.column as u32)) {
                    position.resume(s.y - s.before, top, height);
                }
                let placed = position.place(height, top, geometry.styles.body.text.leading, s, held(item));
                let column = if top == 0. {
                    frame
                } else {
                    self.mode.physical(frame, 0., top, self.mode.measure(frame), depth - top)
                };
                return place(&placed, column);
            }
            if top == 0. && cap.is_none() {
                return place(s, frame);
            }
        }
        let page = &geometry.styles.page;
        let base = page.page_to_flow(page.trim()).bounds(self.content).y;
        // The column spends a cut by subtracting the trimmed depth
        // from available space. This can round differently from a
        // single subtraction on a shallow band.
        let cut = cap.map_or(0., |limit| {
            let h = (base + limit) - (base + self.start);
            let full = self.mode.depth(frame) - self.start;
            h - (full - (full - h))
        });
        let row = (s.y - top) + cut;
        let y = if top == 0. { row } else { (base + top + row) - base };
        place(&Slice { y, ..s.clone() }, frame)
    }

    /// A hidden title across the page closes the columns above it.
    fn enter(&mut self, item: &Item, s: &Slice) {
        if item.style.opens_band.is_none() {
            return;
        }
        let Some(&cut) = self.layout.boundaries.get(&(self.page, self.band)) else { return };
        if s.y < cut.top - 0.01 {
            return;
        }
        if !self.layout.space.owners.is_empty() {
            self.closed.push(self.columns.len());
        }
        self.emit(Some(cut.bottom));
        self.band += 1;
        self.start = cut.top;
        self.opener = None;
        self.used.fill(Position { bottom: self.start, ..Position::default() });
    }

    fn head(&self, column: usize) -> f64 {
        let page = self.page as u32;
        self.start + self.layout.space.group(page, self.band).top(page, column as u32)
    }

    fn emit(&mut self, end: Option<f64>) {
        let band = self.columns.last().map_or(0, |col| col.band + 1);
        let late = self.cap().is_some_and(|cut| cut.after_layout);
        let cap = self.cap().map(|cut| cut.depth);
        for (c, &frame) in self.frames.iter().enumerate() {
            let depth = self.mode.depth(frame);
            let measure = self.mode.measure(frame);
            let aside = self.float_side && c == 1;
            // The text column of a page that only holds side objects is
            // closed to the flow and still stands empty at its full size.
            let unread = self.layout.space.unread(self.page as u32, depth).filter(|_| !aside);
            let (physical, free) = if aside {
                self.layout.space.side_area(self.page as u32, self.band, depth)
            } else if let Some(area) = unread {
                area
            } else {
                self.layout.space.area(self.page as u32, c as u32, depth)
            };
            let limit = end.unwrap_or(depth);
            let start = self.opener.map_or(self.start, |heads| heads[usize::from(c != 0)]);
            // The first receiver owns the title itself. Adjacent
            // receivers start below it and their own head pictures.
            // The side column resumes where the band above ends.
            let start = if aside { self.start } else { start };
            let begin = if aside {
                start.max(if self.start == 0. { physical } else { 0. })
            } else if let Some((head, _)) = unread {
                start.max(head)
            } else if c == 0 && self.opener.is_some() {
                start
            } else {
                start.max(self.head(c))
            };
            let visible = end.or(cap).unwrap_or(limit).min(physical + free);
            // A cap is measured from the band origin across all columns.
            // A head float consumes part of that cut in its own column.
            let mut position = self.used[c];
            let under = self.layout.space.under.get(&(self.page as u32, self.band, c as u32)).copied();
            // A picture under a title fills its column even if the text
            // goes on in the next one.
            let own = (c == 0 && self.opener.is_some()).then(|| self.head(c));
            if let Some(foot) = under.or(own).map(|foot| foot.min(physical + free))
                && foot > position.bottom
            {
                position.remaining = position.remaining.map(|left| left - (foot - position.bottom));
                position.bottom = foot;
            }
            let left = self.layout.heading_space.get(&(self.page, self.band, c)).copied().unwrap_or(0.);
            let spent = (position.bottom - begin).max(0.) + left;
            let full = depth - begin;
            let occupied = occupied(full, spent);
            let mut height = if self.opener.is_some() && end.is_none() && cap.is_none() {
                visible - begin
            } else if !self.mode.vertical() && (end.is_some() || cap.is_some() || start > 0.) {
                ((frame.y + visible) - (frame.y + start)) - (begin - start)
            } else {
                visible - begin
            }
            .max(0.);
            if late && end.is_none() {
                height = height.max(occupied);
            }
            let bounds = self.mode.physical(frame, 0., start, measure, (limit - start).max(0.));
            // An object at the foot that the text went beside is part of the
            // column, and used.
            let beside = self.layout.space.ends.get(&(self.page as u32, self.band, c as u32)).copied().unwrap_or(0.);
            let flow_bounds = self.mode.physical(frame, 0., begin, measure, height + beside);
            self.columns.push(Column {
                index: self.columns.len(),
                band,
                spanning: false,
                reserved_for_floats: aside,
                exclusions: Default::default(),
                bounds,
                flow_bounds,
                used: {
                    if aside {
                        self.layout.space.beside(self.page, self.band).min(height)
                    } else if self.layout.space.full(self.page as u32, c as u32) {
                        height
                    } else if end.is_none() && start == 0. && !position.snapped && position.remaining.is_some() {
                        position.used(if cap.is_none() { free } else { height }) + left
                    } else if late && end.is_none() {
                        height - ((full - spent) - (full - height)).max(0.)
                    } else if !position.snapped && end.is_none() && cap == Some(visible) && spent < height {
                        // Trim the unspent space by the cut, then consume
                        // the laid out blocks. This is the same arithmetic
                        // that establishes the cursor within the band.
                        height - ((full - (full - height)) - spent).max(0.)
                    } else {
                        // What a box takes ends with the column.
                        if position.boxed { spent.min(height) } else { spent }
                    }
                }
                .min(if beside > 0. { height } else { f64::INFINITY })
                    + beside,
                fragments: std::mem::take(&mut self.slots[c]).into(),
            });
        }
    }

    pub fn push(
        &mut self,
        geometry: &Geometry<'_>,
        item: &Item,
        s: &Slice,
        mut piece: Fragment,
        fragments: &mut Vec<Fragment>,
    ) {
        if s.wide && !s.floating && !self.layout.space.owners.is_empty() {
            self.closed.push(self.columns.len());
        }
        if s.wide && !s.floating && matches!(item.content, super::Content::Designed(_)) {
            if let Some(break_at) = self.layout.boundaries.get(&(self.page, self.band)) {
                self.emit(Some(break_at.bottom));
            } else if self.slots.iter().any(|ids| !ids.is_empty())
                || self.start > 0. && self.columns.last().is_none_or(|c| !c.spanning)
            {
                self.emit(Some(s.y));
            }
            // The remaining frames start on the page grid. Body rows
            // keep their own origin at the foot of the design, including
            // an unsnapped title whose first line extends above a frame.
            let pitch = geometry.styles.body.text.leading;
            let head = ((s.y + s.depth - 0.01) / pitch).ceil() * pitch;
            let full = self.mode.depth(self.frames[0]);
            self.opener = Some([s.y, head.min(full).max(s.y)]);
            piece.column = self.columns.len();
            append(geometry, item, s, piece, &mut self.slots[0], fragments, self.layout.stream(s));
            self.band += 1;
            self.start = s.y + s.depth;
            self.used.fill(Position { bottom: self.start, ..Position::default() });
        } else if s.wide && !s.floating {
            let beside = self.layout.space.side_foot(self.page as u32, self.band).unwrap_or(self.start);
            // A column without text is as deep as the figures at its head.
            let bare = self.slots.iter().enumerate().filter(|(_, ids)| ids.is_empty());
            let head = bare.map(|(c, _)| self.head(c)).fold(self.start, f64::max);
            let top = self.used.iter().map(|pos| pos.bottom).fold(head.max(beside), f64::max);
            // A float at the cut takes whole lines, as the box after it.
            let float = matches!(&item.content, super::Content::Display(d) if d.floating.is_some());
            let boxed = float || matches!(item.content, super::Content::Inset(_));
            let pitch = geometry.styles.body.text.leading;
            let top = if boxed { super::panels::snap(top, pitch) } else { top }.min(s.y);
            self.emit(Some(top));
            self.opener = None;
            let gap = super::embed_gap(geometry, item);
            let full = if float {
                super::panels::snap((s.y - top) + s.depth + pitch, pitch)
            } else {
                let full = (s.y - top) + s.depth + gap;
                // A box takes whole lines, also over a page that ends in a
                // part of one.
                let deep = boxed && top + full >= self.mode.depth(self.frames[0]) - 0.01;
                if deep { super::panels::snap(full, pitch) } else { full }
            };
            let end = top + full;
            // Keep the consumed extent in flow axes. Transform the
            // corners only when resolving the published rectangle.
            let page = &geometry.styles.page;
            let flow = page.page_to_flow(page.trim()).bounds(self.content);
            let bounds = page.flow_to_page(page.trim()).bounds(Rect::new(flow.x, flow.y + top, flow.width, full));
            let mut ids = Vec::new();
            piece.column = self.columns.len();
            append(geometry, item, s, piece, &mut ids, fragments, self.layout.stream(s));
            self.columns.push(Column {
                index: self.columns.len(),
                band: self.columns.last().map_or(0, |c| c.band),
                spanning: true,
                reserved_for_floats: false,
                exclusions: Default::default(),
                bounds,
                flow_bounds: bounds,
                fragments: ids.into(),
                used: full,
            });
            self.band += 1;
            self.start = end;
            self.used.fill(Position { bottom: end, ..Position::default() });
        } else {
            if !s.floating {
                let bottom = if item.is_strip() {
                    let pitch = geometry.styles.body.text.leading;
                    let head = self.head(s.column);
                    let snapped = head + ((s.y - head + s.depth - 0.01) / pitch).ceil() * pitch;
                    snapped.min(self.mode.depth(self.frames[s.column]))
                } else {
                    s.y + s.depth
                };
                let pos = &mut self.used[s.column];
                if self.opener.is_some() && !matches!(item.role, super::Role::Heading(_)) {
                    pos.remaining = None;
                }
                pos.bottom = pos.bottom.max(bottom);
                pos.boxed = matches!(item.content, super::Content::Inset(_));
                pos.snapped |= item.is_strip();
            }
            let current = self.columns.len();
            let base = if s.floating {
                self.layout
                    .space
                    .owners
                    .get(&s.key())
                    .and_then(|&band| self.closed.get(band))
                    .copied()
                    .unwrap_or(current)
            } else {
                current
            };
            piece.column = base + s.column;
            if let Some(wrap) = item.wrap() {
                let width = self.mode.measure(self.frames[s.column]);
                let exclusion = wrap.exclusion(item, fragments.len(), width, geometry.styles.page.mirrored_flow);
                self.exclusions.entry(piece.column).or_default().push(exclusion);
            }
            let ids = if base == current {
                &mut self.slots[s.column]
            } else {
                // Add every member, including children, to the owner's
                // original list once. Keep the page fragment order intact.
                self.extra.entry(piece.column).or_insert_with(|| self.columns[piece.column].fragments.to_vec())
            };
            append(geometry, item, s, piece, ids, fragments, self.layout.stream(s));
        }
        let gap = self.layout.gap(s);
        if gap != 0. {
            let pos = &mut self.used[s.column];
            pos.bottom += gap;
            if let Some(free) = &mut pos.remaining {
                // One below zero ends the column at its foot.
                *free = if gap < 0. { 0. } else { (*free - gap).max(0.) };
            }
        }
    }
    pub fn finish(mut self) -> Arc<[Column]> {
        // A keep-with-next rollback may leave the last band empty.
        if let Some(&cut) = self.layout.boundaries.get(&(self.page, self.band)) {
            // A title that left the head of its page had no band over it.
            if cut.bottom > self.start || cut.top > self.start {
                self.emit(Some(cut.bottom));
            }
            self.band += 1;
            self.start = cut.top;
            self.opener = cut.reservation.map(|v| [cut.top, v]);
            self.used.fill(Position { bottom: self.start, ..Position::default() });
        }
        // No columns open under a box that leaves no room.
        let spent = self.columns.last().is_some_and(|c| c.spanning)
            && self.slots.iter().all(Vec::is_empty)
            && self.frames.iter().all(|&f| self.mode.depth(f) - self.start < 0.5);
        if !spent {
            self.emit(None);
        }
        for (index, ids) in self.extra {
            self.columns[index].fragments = ids.into();
        }
        for (index, exclusions) in self.exclusions {
            self.columns[index].exclusions = exclusions.into();
        }
        self.columns.into()
    }
}
