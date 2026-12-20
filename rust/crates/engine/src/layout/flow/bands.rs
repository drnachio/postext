//! Translate a solver's relative column numbers into the public sequence
//! of physical frames. A spanning item closes one band and opens another.
use super::{Column, Fragment, Geometry, Item, Pagination, Rect, Slice, append};
use crate::WritingMode;
use std::sync::Arc;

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
    used: Vec<f64>,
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
            used: vec![0.; n],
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

    fn emit(&mut self, end: Option<f64>) {
        let cap = self.layout.caps.get(&self.page).copied();
        for (c, &frame) in self.frames.iter().enumerate() {
            let depth = self.mode.depth(frame);
            let measure = self.mode.measure(frame);
            let (top, free) = self.layout.space.area(self.page as u32, c as u32, depth);
            let limit = end.unwrap_or(depth);
            let visible = end.or(cap.map(|h| h + top)).unwrap_or(limit).min(top + free);
            let begin = self.start.max(top);
            let bounds = self.mode.physical(frame, 0., self.start, measure, (limit - self.start).max(0.));
            let flow_bounds = self.mode.physical(frame, 0., begin, measure, (visible - begin).max(0.));
            self.columns.push(Column {
                index: self.columns.len(),
                band: self.band,
                spanning: false,
                bounds,
                flow_bounds,
                used: (self.used[c] - begin).max(0.),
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
            let top = self.used.iter().copied().fold(self.start, f64::max).min(s.y);
            self.emit(Some(top));
            let end = s.y + s.depth;
            let bounds = self.mode.physical(self.content, 0., top, self.mode.measure(self.content), end - top);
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
                used: end - top,
            });
            self.band += 1;
            self.start = end;
            self.used.fill(end);
        } else {
            if !s.floating {
                self.used[s.column] = self.used[s.column].max(s.y + s.depth)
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
