//! Breaks are indexed once. A continuation borrows only the legal
//! interval of that index, with fresh minima at the two clipped ends.
use super::{Cursor, Frame, Group, MAX, Span};
use crate::{
    layout::galley::{Cut, EPS, Galley},
    vdt::Role,
};
use std::ops::Range;

#[derive(Default, Clone)]
pub(super) struct Breaks {
    whole: Vec<Cut<usize>>,
    partial: Option<Vec<Cut<usize>>>,
}

#[derive(Default, Clone, Copy)]
pub(in crate::layout::inset) struct Distribution {
    ranges: [(usize, usize); MAX],
    n: usize,
    pub height: f64,
}

impl Distribution {
    pub(in crate::layout::inset) fn one(rows: Range<usize>) -> Self {
        let mut d = Self { n: 1, ..Default::default() };
        d.ranges[0] = (rows.start, rows.end);
        d
    }
    pub(in crate::layout::inset) fn lanes(self) -> impl Iterator<Item = (usize, Range<usize>)> {
        (0..self.n).filter_map(move |i| {
            let (lo, hi) = self.ranges[i];
            (lo < hi).then_some((i, lo..hi))
        })
    }
}

fn candidates(frame: &Frame, keep_heading: bool, (before, after): (usize, usize)) -> Vec<Cut<usize>> {
    let mut out = Vec::with_capacity(frame.local_rows());
    let mut keep = false;
    for c in &frame.children {
        let item = &c.item;
        let start = c.rows.start;
        if start > 0 && !keep {
            let bottom = frame.prefix[start];
            out.push(Cut { at: start, bottom, resume: bottom + c.before });
        }
        keep = keep_heading && matches!(item.role, Role::Heading(_));
        if !item.splittable() || matches!(item.role, Role::Formula | Role::Score) {
            continue;
        }
        for at in start + before..=c.rows.end.saturating_sub(after) {
            let y = frame.prefix[at];
            out.push(Cut { at, bottom: y, resume: y });
        }
    }
    out
}

impl Group {
    pub(super) fn prepare(&mut self, frame: &Frame) {
        let mut prev = 0.;
        let mut starts = Vec::with_capacity(self.breaks.len());
        for &i in &self.breaks {
            if let Some(c) = frame.children.get(i) {
                let top = frame.prefix[c.rows.start] + c.before;
                if top > prev + EPS {
                    starts.push(c.rows.start);
                    prev = top;
                }
            }
        }
        self.breaks = starts;
        self.divide(frame);
    }

    /// Fill the columns, whose breaks are known.
    pub(super) fn divide(&mut self, frame: &Frame) {
        let min = frame.minimum.min(frame.child_minimum);
        self.cuts.whole = candidates(frame, self.keep_heading, self.first);
        if self.first != (min, min) {
            self.cuts.partial = Some(candidates(frame, self.keep_heading, (min, min)));
        }
        let forced = !self.breaks.is_empty();
        self.whole = self.distribute(frame, 0..frame.local_rows(), forced, false);
    }

    fn galley<'a>(&'a self, frame: &Frame, rows: Range<usize>, partial: bool) -> Galley<'a, usize> {
        let mut allowed =
            if partial { self.cuts.partial.as_deref().unwrap_or(&self.cuts.whole) } else { &self.cuts.whole };
        let lo = allowed.partition_point(|c| c.at <= rows.start);
        let hi = allowed.partition_point(|c| c.at < rows.end);
        allowed = &allowed[lo..hi.max(lo)];
        // The least lines of a paragraph are those of its part in this
        // fragment, also when the group began in an earlier one.
        if !rows.is_empty() {
            let min = frame.minimum.min(frame.child_minimum);
            let (before, after) = if partial { (min, min) } else { self.first };
            let first = frame.children.partition_point(|c| c.rows.end <= rows.start);
            let last = frame.children.partition_point(|c| c.rows.end < rows.end);
            let left = frame.children[first].rows.end.min(rows.start.saturating_add(before));
            let right = frame.children[last].rows.start.max(rows.end.saturating_sub(after));
            let lo = allowed.partition_point(|c| c.at < left);
            let hi = allowed.partition_point(|c| c.at <= right);
            allowed = &allowed[lo..hi.max(lo)];
        }
        let top = frame.prefix[rows.start] + frame.skipped(rows.start);
        Galley { allowed, extent: top..frame.prefix[rows.end] }
    }

    fn distribute(&self, frame: &Frame, rows: Range<usize>, forced: bool, partial: bool) -> Distribution {
        let mut d = Distribution::one(rows.clone());
        if rows.is_empty() {
            return d;
        }
        let mut balanced = Vec::new();
        let cuts = if forced {
            &self.breaks
        } else {
            self.galley(frame, rows.clone(), partial).balanced(self.count, &mut balanced);
            &balanced
        };
        d.n = cuts.len() + 1;
        let mut from = rows.start;
        for (i, to) in cuts.iter().copied().chain([rows.end]).enumerate() {
            d.ranges[i] = (from, to);
            from = to;
        }
        d.height = d.lanes().map(|(_, r)| frame.local_body(r)).fold(0., f64::max);
        d
    }

    pub(in crate::layout::inset) fn layout(&self, frame: &Frame, span: Span) -> Distribution {
        let rows = span.lines();
        if rows.start == 0 && rows.end == frame.local_rows() {
            return self.whole;
        }
        if self.parallel && span.parallel() {
            let mut d = Distribution { n: self.whole.n, ..Default::default() };
            for (i, stream) in self.whole.lanes() {
                let from = stream.start + span.start.positions[i];
                let to = if rows.end == frame.local_rows() { stream.end } else { stream.start + span.end.positions[i] };
                debug_assert!(from <= to && to <= stream.end);
                d.ranges[i] = (from, to);
                if from < to {
                    d.height = d.height.max(frame.local_body(from..to));
                }
            }
            return d;
        }
        let trailing = rows.end == frame.local_rows();
        self.distribute(frame, rows, false, !trailing)
    }

    fn parallel_cut(&self, frame: &Frame, start: Cursor, room: f64) -> Option<Cursor> {
        let mut next = start;
        let mut cuts = Vec::with_capacity(1);
        for (i, stream) in self.whole.lanes() {
            let from = stream.start + start.positions[i];
            if from == stream.end {
                continue;
            }
            let galley = self.galley(frame, from..stream.end, true);
            let end = if galley.fill(1, room, &mut cuts).is_some() {
                stream.end
            } else {
                cuts.last().copied().unwrap_or(from)
            };
            next.positions[i] = end - stream.start;
            next.row += end - from;
        }
        // Every offered cut advances at least one stream and leaves at
        // least one open. A finished group is a cut in its parent.
        (next.row > start.row && next.row < frame.local_rows()).then_some(next)
    }

    pub(in crate::layout::inset) fn partial_cut(&self, frame: &Frame, start: Cursor, room: f64) -> Option<Cursor> {
        if !self.split || room <= 0.5 || start.row >= frame.local_rows() {
            return None;
        }
        if self.parallel {
            return self.parallel_cut(frame, start, room);
        }
        let start = start.row;
        let mut cuts = Vec::with_capacity(self.count);
        let galley = self.galley(frame, start..frame.local_rows(), true);
        galley.fill(self.count, room, &mut cuts);
        let end = cuts.last().copied()?;
        (self.layout(frame, (start..end).into()).height <= room + EPS).then_some(Cursor::at(end))
    }
}
