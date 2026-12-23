//! A nested box contributes one row to its parent's minima. Only
//! the slice cursor needs to address the cuts within that row.
use super::{Child, Content, Frame, Item, Range};

pub(super) struct Branch {
    child: usize,
    row: usize,
    start: usize,
    end: usize,
}

#[derive(Clone, Copy)]
struct Mark {
    row: usize,
    inner: usize,
    child: usize,
}

/// The first partial child replaces its original whole row.
/// Subsequent siblings still use differences of the original prefix.
struct Origin {
    base: f64,
    lead: f64,
}

impl Origin {
    fn offset(&self, top: f64) -> f64 {
        self.lead + (top - self.base)
    }
}

impl Child {
    fn frame(&self) -> &Frame {
        let Content::Inset(frame) = &self.item.content else { unreachable!() };
        frame
    }
}

impl Frame {
    pub(super) fn index_child(&mut self, row: usize, count: usize) {
        if count > 1 {
            let start = self.expanded(row);
            self.branches.push(Branch { child: self.children.len(), row, start, end: start + count });
        }
    }

    pub fn rows(&self) -> usize {
        let rows = self.local_rows();
        self.branches.last().map_or(rows, |b| b.end + (rows - b.row - 1))
    }

    fn expanded(&self, row: usize) -> usize {
        let i = self.branches.partition_point(|b| b.row < row);
        if i == 0 {
            return row;
        }
        let b = &self.branches[i - 1];
        b.end + (row - b.row - 1)
    }

    fn mark(&self, at: usize) -> Mark {
        let i = self.branches.partition_point(|b| b.start <= at);
        if i == 0 {
            return Mark { row: at, inner: 0, child: 0 };
        }
        let b = &self.branches[i - 1];
        if at < b.end {
            Mark { row: b.row, inner: at - b.start, child: b.child }
        } else {
            Mark { row: b.row + 1 + (at - b.end), inner: 0, child: 0 }
        }
    }

    fn local_origin(&self, row: usize) -> Origin {
        let mut base = self.prefix[row];
        if row > 0 {
            let at = self.children.partition_point(|c| c.rows.end <= row);
            if let Some(first) = self.children.get(at).filter(|c| c.rows.start == row) {
                // A continuation loses the margin before its first item.
                // Keep its measured depth. Subtracting two large prefixes
                // can discard fractional pixels from a scaled picture.
                if matches!(first.item.content, Content::Inset(_) | Content::Display(_)) {
                    return Origin { base: self.prefix[row + 1], lead: first.item.height() };
                }
                base += first.before;
            }
        }
        Origin { base, lead: 0. }
    }

    pub(super) fn local_body(&self, rows: Range<usize>) -> f64 {
        let tail = if rows.end == self.local_rows() { self.trailing } else { 0. };
        let depth = if rows.is_empty() { 0. } else { self.local_origin(rows.start).offset(self.prefix[rows.end]) };
        (depth + tail).max(0.)
    }

    fn origin(&self, a: Mark) -> Origin {
        if a.inner == 0 {
            return self.local_origin(a.row);
        }
        let frame = self.children[a.child].frame();
        Origin { base: self.prefix[a.row + 1], lead: frame.depth(a.inner..frame.rows()) }
    }

    pub(super) fn body_depth(&self, rows: Range<usize>) -> f64 {
        if self.branches.is_empty() {
            return self.local_body(rows);
        }
        if rows.start == 0 && rows.end == self.rows() {
            return self.local_body(0..self.local_rows());
        }
        let (a, b) = (self.mark(rows.start), self.mark(rows.end));
        if a.inner == 0 && b.inner == 0 {
            return self.local_body(a.row..b.row);
        }
        if rows.start > 0 && a.row == b.row {
            return self.children[b.child].frame().depth(a.inner..b.inner);
        }
        let origin = self.origin(a);
        if b.inner > 0 {
            let child = &self.children[b.child];
            let y = origin.offset(self.prefix[b.row] + child.before);
            (y + child.frame().depth(0..b.inner)).max(0.)
        } else {
            let tail = if b.row == self.local_rows() { self.trailing } else { 0. };
            (origin.offset(self.prefix[b.row]) + tail).max(0.)
        }
    }

    pub fn cut(&self, start: usize, room: f64, full: f64) -> Option<usize> {
        if self.depth(start..self.rows()) <= room + 0.01 {
            return Some(self.rows());
        }
        self.partial_cut(start, room, full)
    }

    /// Strictly inside the current frame. The boundary just after an
    /// entire child belongs to its parent, even if that child fits.
    fn partial_cut(&self, start: usize, room: f64, full: f64) -> Option<usize> {
        if self.branches.is_empty() {
            return self.local_cut(start, room, self.fit(start, room));
        }
        let a = self.mark(start);
        let origin = self.origin(a);
        // Price the consumed portion back into the original whole-row
        // prefix, including the first-only title or tab at local row 0.
        let local_room = if a.inner == 0 {
            room
        } else {
            let whole = self.prefix[a.row + 1] - self.prefix[a.row] - self.skipped(a.row);
            room + (whole - origin.lead) + (self.decorated(a.row, 0.) - self.decorated(start, 0.))
        };
        let fit = self.fit(a.row, local_room);
        let direct = self.local_cut(a.row, local_room, fit);
        let first = self.branches.partition_point(|b| b.row < direct.unwrap_or(a.row));
        let last = self.branches.partition_point(|b| b.row <= fit);
        for b in self.branches[first..last].iter().rev() {
            let child = &self.children[b.child];
            let frame = child.frame();
            let from = if b.row == a.row { a.inner } else { 0 };
            if frame.keep && frame.depth(from..frame.rows()) <= full + 0.01 {
                continue;
            }
            let y = if start > 0 && b.row == a.row { 0. } else { origin.offset(self.prefix[b.row] + child.before) };
            let left = room - self.decorated(start, y);
            if let Some(end) = frame.partial_cut(from, left, full) {
                return Some(b.start + end);
            }
        }
        direct.map(|row| self.expanded(row))
    }

    pub fn pieces(&self, rows: Range<usize>) -> impl Iterator<Item = (&Item, Range<usize>, f64, f64)> {
        let (a, b) = (self.mark(rows.start), self.mark(rows.end));
        let first = self.children.partition_point(|c| c.rows.end <= a.row);
        let stop = b.row + usize::from(b.inner > 0);
        let origin = self.origin(a);
        self.children[first..].iter().take_while(move |c| c.rows.start < stop).map(move |c| {
            let from = a.row.max(c.rows.start);
            let to = stop.min(c.rows.end);
            let top = self.prefix[from] + if from == c.rows.start { c.before } else { 0. };
            let y = if rows.start > 0 && from == a.row { 0. } else { origin.offset(top) };
            if let Content::Inset(frame) = &c.item.content {
                let start = if from == a.row { a.inner } else { 0 };
                let end = if from == b.row { b.inner } else { frame.rows() };
                let depth = frame.depth(start..end);
                (&c.item, start..end, y, depth)
            } else {
                let depth =
                    if matches!(c.item.content, Content::Display(_)) { c.item.height() } else { self.prefix[to] - top };
                (&c.item, from - c.rows.start..to - c.rows.start, y, depth)
            }
        })
    }
}
