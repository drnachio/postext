//! A nested box contributes one row to its parent's minima. Only
//! the slice cursor needs to address the cuts within that row.
use super::{Arc, Child, Content, Cursor, Frame, Item, Range, Span};

#[derive(Clone)]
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

    /// The row of a child that holds a row, and the row inside it.
    pub(super) fn place(&self, at: usize) -> (usize, usize) {
        let mark = self.mark(at);
        (mark.row, mark.inner)
    }

    /// The block that a row belongs to, in the innermost box.
    pub(in crate::layout) fn opens(&self, at: usize) -> crate::BlockId {
        let (row, inner) = self.place(at);
        let child = &self.children[self.children.partition_point(|c| c.rows.end <= row).min(self.children.len() - 1)];
        match &child.item.content {
            Content::Inset(frame) if inner > 0 => frame.opens(inner),
            _ => child.item.id,
        }
    }

    /// Whether the lines of a text in some of its rows are as `test` asks.
    pub(in crate::layout) fn breaks(&self, rows: Range<usize>, test: &dyn Fn(&[Arc<crate::Line>]) -> bool) -> bool {
        self.pieces(rows.into()).any(|piece| {
            let rows = piece.rows.lines();
            match &piece.item.content {
                Content::Inset(frame) => frame.breaks(rows, test),
                Content::Text { paragraph, .. } => paragraph.lines.get(rows).is_some_and(test),
                Content::Designed(title) => test(&title.paragraph.lines),
                _ => false,
            }
        })
    }

    /// The last block before a row. A box that ends there gives its fence.
    pub(in crate::layout) fn closes(&self, at: usize) -> usize {
        let (row, inner) = self.place(at);
        if inner > 0
            && let Some(Content::Inset(frame)) =
                self.children.iter().find(|c| c.rows.end > row).map(|c| &c.item.content)
        {
            return frame.closes(inner);
        }
        let last = self.children.partition_point(|c| c.rows.start < row).checked_sub(1).map(|i| &self.children[i]);
        last.map_or(self.end, |c| match &c.item.content {
            Content::Inset(frame) => frame.end,
            _ => c.item.id.index,
        })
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

    fn origin(&self, a: Mark, start: Cursor) -> Origin {
        if a.inner == 0 {
            return self.local_origin(a.row);
        }
        let frame = self.children[a.child].frame();
        Origin {
            base: self.prefix[a.row + 1],
            lead: frame.depth(Span { start: start.shifted(a.inner), end: Cursor::at(frame.rows()) }),
        }
    }

    pub(super) fn body_depth(&self, span: Span) -> f64 {
        if let Some(group) = &self.group {
            return group.layout(self, span).height;
        }
        let rows = span.lines();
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
            return self.children[b.child]
                .frame()
                .depth(Span { start: span.start.shifted(a.inner), end: span.end.shifted(b.inner) });
        }
        let origin = self.origin(a, span.start);
        if b.inner > 0 {
            let child = &self.children[b.child];
            let y = origin.offset(self.prefix[b.row] + child.before);
            (y + child.frame().depth(Span { start: Cursor::default(), end: span.end.shifted(b.inner) })).max(0.)
        } else {
            let tail = if b.row == self.local_rows() { self.trailing } else { 0. };
            (origin.offset(self.prefix[b.row]) + tail).max(0.)
        }
    }

    pub fn cut(&self, start: Cursor, room: f64, full: f64) -> Option<Cursor> {
        let end = Cursor::at(self.rows());
        if self.depth(Span { start, end }) <= room + 0.01 {
            return Some(end);
        }
        self.partial_cut(start, room, full)
    }

    /// Strictly inside the current frame. The boundary just after an
    /// entire child belongs to its parent, even if that child fits.
    fn partial_cut(&self, start: Cursor, room: f64, full: f64) -> Option<Cursor> {
        if let Some(group) = &self.group {
            return group.partial_cut(self, start, room);
        }
        if self.branches.is_empty() {
            return self.local_cut(start.row, room, self.fit(start.row, room)).map(Cursor::at);
        }
        let a = self.mark(start.row);
        let origin = self.origin(a, start);
        // Price the consumed portion back into the original whole-row
        // prefix, including the first-only title or tab at local row 0.
        let local_room = if a.inner == 0 {
            room
        } else {
            let whole = self.prefix[a.row + 1] - self.prefix[a.row] - self.skipped(a.row);
            room + (whole - origin.lead) + (self.decorated(a.row, 0.) - self.decorated(start.row, 0.))
        };
        let fit = self.fit(a.row, local_room);
        let direct = self.local_cut(a.row, local_room, fit);
        let first = self.branches.partition_point(|b| b.row < direct.unwrap_or(a.row));
        let last = self.branches.partition_point(|b| b.row <= fit);
        // A cut that parts a line of code stands behind every other one.
        let mut poor = None;
        for b in self.branches[first..last].iter().rev() {
            let child = &self.children[b.child];
            let frame = child.frame();
            let from = if b.row == a.row { start.shifted(a.inner) } else { Cursor::default() };
            if frame.keep && frame.depth(Span { start: from, end: Cursor::at(frame.rows()) }) <= full + 0.01 {
                continue;
            }
            let y = if start.row > 0 && b.row == a.row { 0. } else { origin.offset(self.prefix[b.row] + child.before) };
            let left = room - self.decorated(start.row, y + self.onward.height);
            if let Some(end) = frame.partial_cut(from, left, full) {
                let end = end.shifted(b.start + end.row);
                if !self.poor(end.row) {
                    return Some(end);
                }
                poor.get_or_insert(end);
            }
        }
        let direct = direct.map(|row| Cursor::at(self.expanded(row)));
        direct.filter(|at| poor.is_none() || !self.poor(at.row)).or(poor)
    }

    pub fn pieces(&self, span: Span) -> impl Iterator<Item = super::Piece<'_>> {
        let distribution = if let Some(g) = &self.group {
            g.layout(self, span)
        } else {
            super::columns::Distribution::one(span.lines())
        };
        // Continued parallel streams are independently restacked from zero.
        let group = self.group.as_deref().filter(|_| !span.parallel());
        let base = group.map_or(0., |_| self.prefix[span.start.row] + self.skipped(span.start.row));
        distribution.lanes().flat_map(move |(column, range)| {
            let start = if group.is_some() { self.prefix[range.start] + self.skipped(range.start) - base } else { 0. };
            let clipped = if self.group.is_some() { range.into() } else { span };
            self.stack(clipped).map(move |(item, rows, y, depth)| super::Piece { item, rows, y, depth, column, start })
        })
    }

    fn stack(&self, span: Span) -> impl Iterator<Item = (&Item, Span, f64, f64)> {
        let rows = span.lines();
        let (a, b) = (self.mark(rows.start), self.mark(rows.end));
        let first = self.children.partition_point(|c| c.rows.end <= a.row);
        let stop = b.row + usize::from(b.inner > 0);
        let origin = self.origin(a, span.start);
        self.children[first..].iter().take_while(move |c| c.rows.start < stop).map(move |c| {
            let from = a.row.max(c.rows.start);
            let to = stop.min(c.rows.end);
            let top = self.prefix[from] + if from == c.rows.start { c.before } else { 0. };
            let y = if rows.start > 0 && from == a.row { 0. } else { origin.offset(top) };
            if let Content::Inset(frame) = &c.item.content {
                let start = if from == a.row { span.start.shifted(a.inner) } else { Cursor::default() };
                let end = if from == b.row { span.end.shifted(b.inner) } else { Cursor::at(frame.rows()) };
                let inner = Span { start, end };
                (&c.item, inner, y, frame.depth(inner))
            } else {
                let depth =
                    if matches!(c.item.content, Content::Display(_)) { c.item.height() } else { self.prefix[to] - top };
                (&c.item, (from - c.rows.start..to - c.rows.start).into(), y, depth)
            }
        })
    }
}
