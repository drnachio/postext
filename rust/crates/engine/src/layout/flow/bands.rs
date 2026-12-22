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
struct Position {
    bottom: f64,
    // Grid snapping assigns the remaining depth from scratch.
    snapped: bool,
}

pub(super) struct Bands<'a> {
    layout: &'a Pagination,
    frames: Vec<Rect>,
    content: Rect,
    mode: WritingMode,
    page: usize,
    band: usize,
    start: f64,
    columns: Vec<Column>,
    slots: Vec<Vec<usize>>,
    used: Vec<Position>,
}

impl<'a> Bands<'a> {
    pub fn new(layout: &'a Pagination, page: usize, content: Rect, mode: WritingMode, frames: Vec<Rect>) -> Self {
        let n = frames.len();
        Self {
            layout,
            page,
            frames,
            content,
            mode,
            band: 0,
            start: 0.,
            columns: Vec::with_capacity(n),
            slots: vec![Vec::new(); n],
            used: vec![Position::default(); n],
        }
    }

    pub fn rect(&self, s: &Slice, item: &Item) -> Rect {
        if s.wide {
            return self.content;
        }
        let first = self.frames[s.column];
        if s.floating
            && let super::Content::Display(d) = &item.content
            && d.columns > 1
        {
            // Text frames are in reading order, including for RTL.
            first.union(self.frames[s.column + d.columns - 1])
        } else {
            first
        }
    }

    fn cap(&self) -> Option<super::Cut> {
        self.layout.caps.get(&(self.page, self.band)).copied()
    }

    // Resolve the flow cursor once in the physical band. Keep the
    // solver's logical heights intact for remaining space and trials.
    pub fn fragment(&self, geometry: &Geometry<'_>, item: &Item, s: &Slice, frame: Rect) -> Fragment {
        if s.wide || s.floating {
            return super::fragment(geometry, item, s, frame);
        }
        let cap = self.cap().filter(|cut| !cut.after_layout).map(|cut| cut.depth);
        let top = self.start + self.layout.space.top(self.page as u32, s.column as u32);
        if cap.is_none() && top == 0. {
            return super::fragment(geometry, item, s, frame);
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
        super::fragment(geometry, item, &Slice { y, ..s.clone() }, frame)
    }

    fn emit(&mut self, end: Option<f64>) {
        let late = self.cap().is_some_and(|cut| cut.after_layout);
        let cap = self.cap().map(|cut| cut.depth);
        for (c, &frame) in self.frames.iter().enumerate() {
            let depth = self.mode.depth(frame);
            let measure = self.mode.measure(frame);
            let (top, free) = self.layout.space.area(self.page as u32, c as u32, depth);
            let limit = end.unwrap_or(depth);
            let begin = self.start.max(top);
            let visible = end.or(cap).unwrap_or(limit).min(top + free);
            // A cap is measured from the band origin across all columns.
            // A head float consumes part of that cut in its own column.
            let position = self.used[c];
            let left = self.layout.heading_space.get(&(self.page, self.band, c)).copied().unwrap_or(0.);
            let spent = (position.bottom - begin).max(0.) + left;
            let full = depth - begin;
            let occupied = occupied(full, spent);
            let mut height = if !self.mode.vertical() && (end.is_some() || cap.is_some() || self.start > 0.) {
                ((frame.y + visible) - (frame.y + self.start)) - (begin - self.start)
            } else {
                visible - begin
            }
            .max(0.);
            if late && end.is_none() {
                height = height.max(occupied);
            }
            let bounds = self.mode.physical(frame, 0., self.start, measure, (limit - self.start).max(0.));
            let flow_bounds = self.mode.physical(frame, 0., begin, measure, height);
            self.columns.push(Column {
                index: self.columns.len(),
                band: self.band,
                spanning: false,
                bounds,
                flow_bounds,
                used: {
                    if late && end.is_none() {
                        height - ((full - spent) - (full - height)).max(0.)
                    } else if !position.snapped && end.is_none() && cap == Some(visible) && spent < height {
                        // Trim the unspent space by the cut, then consume
                        // the laid out blocks. This is the same arithmetic
                        // that establishes the cursor within the band.
                        height - ((full - (full - height)) - spent).max(0.)
                    } else if end.is_none() && cap.is_none() && begin == 0. && free == depth && !position.snapped {
                        occupied
                    } else {
                        spent
                    }
                },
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
        if s.wide && !s.floating {
            let top = self.used.iter().map(|pos| pos.bottom).fold(self.start, f64::max).min(s.y);
            self.emit(Some(top));
            let gap = if matches!(&item.content, super::Content::Display(d) if d.floating.is_none())
                && geometry.styles.settings["layout"]["inlineResourceGap"] != "above"
            {
                geometry.styles.body.text.leading
            } else {
                0.
            };
            let full = (s.y - top) + s.depth + gap;
            let end = top + full;
            // Keep the consumed extent in flow axes. Transform the
            // corners only when resolving the published rectangle.
            let page = &geometry.styles.page;
            let flow = page.page_to_flow(page.trim()).bounds(self.content);
            let bounds = page.flow_to_page(page.trim()).bounds(Rect::new(flow.x, flow.y + top, flow.width, full));
            let mut ids = Vec::new();
            piece.column = self.columns.len();
            append(geometry, item, s, piece, &mut ids, fragments);
            self.columns.push(Column {
                index: self.columns.len(),
                band: self.band,
                spanning: true,
                bounds,
                flow_bounds: bounds,
                fragments: ids.into(),
                used: full,
            });
            self.band += 1;
            self.start = end;
            self.used.fill(Position { bottom: end, snapped: false });
        } else {
            if !s.floating {
                let bottom = if item.is_strip() {
                    let pitch = geometry.styles.body.text.leading;
                    let head = self.start.max(self.layout.space.top(s.page as u32, s.column as u32));
                    let snapped = head + ((s.y - head + s.depth - 0.01) / pitch).ceil() * pitch;
                    snapped.min(self.mode.depth(self.frames[s.column]))
                } else {
                    s.y + s.depth
                };
                let pos = &mut self.used[s.column];
                pos.bottom = pos.bottom.max(bottom);
                pos.snapped |= item.is_strip();
            }
            piece.column = self.columns.len() + s.column;
            append(geometry, item, s, piece, &mut self.slots[s.column], fragments);
        }
    }
    pub fn finish(mut self) -> Arc<[Column]> {
        self.emit(None);
        self.columns.into()
    }
}
