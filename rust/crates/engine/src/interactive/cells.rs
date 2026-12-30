//! A cell has two character edges. Several glyphs can form a single
//! grapheme, and a single glyph can contain several graphemes. Build
//! cells only for the line being queried.
use super::{Affinity, Row};
use crate::{Line, Offset};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug)]
pub(super) struct Edge {
    pub unit: usize,
    pub at: f64,
    pub side: Affinity,
    pub rtl: bool,
}

#[derive(Clone, Debug)]
pub(super) struct Cell {
    pub source: Range<usize>,
    pub text: Range<usize>,
    pub left: f64,
    pub right: f64,
    pub rtl: bool,
}

impl Cell {
    pub fn first(&self) -> Edge {
        Edge {
            unit: self.source.start,
            at: if self.rtl { self.right } else { self.left },
            side: Affinity::Downstream,
            rtl: self.rtl,
        }
    }
    pub fn last(&self) -> Edge {
        Edge {
            unit: self.source.end,
            at: if self.rtl { self.left } else { self.right },
            side: Affinity::Upstream,
            rtl: self.rtl,
        }
    }
    pub fn edges(&self) -> [Edge; 2] {
        [self.first(), self.last()]
    }
}

fn boundaries(line: &Line) -> Vec<Offset> {
    let mut list = Vec::with_capacity(line.glyphs.len() + 1);
    let mut end = Offset::ZERO;
    list.push(end);
    for text in line.text.graphemes(true) {
        end = end + Offset::len_of(text);
        list.push(end)
    }
    list
}

fn push(list: &mut Vec<Cell>, item: Cell) {
    // Variation selectors, attached marks, a fallback face inside an
    // emoji sequence, and generated labels cannot add a cursor stop.
    if let Some(previous) = list.last_mut()
        && (previous.text.start < item.text.end && item.text.start < previous.text.end
            || previous.source == item.source && !item.source.is_empty())
    {
        previous.source.start = previous.source.start.min(item.source.start);
        previous.source.end = previous.source.end.max(item.source.end);
        previous.text.start = previous.text.start.min(item.text.start);
        previous.text.end = previous.text.end.max(item.text.end);
        previous.left = previous.left.min(item.left);
        previous.right = previous.right.max(item.right);
    } else {
        list.push(item)
    }
}

pub(super) fn cells(line: &Line) -> Vec<Cell> {
    let stops = boundaries(line);
    let mut out: Vec<Cell> = Vec::with_capacity(line.glyphs.len());
    for run in line.runs.iter() {
        if run.is_leader() {
            continue;
        }
        let glyphs = &line.glyphs[run.glyphs.clone()];
        let mut i = 0;
        while i < glyphs.len() {
            let g = glyphs[i];
            let mut j = i + 1;
            while j < glyphs.len() && glyphs[j].cluster == g.cluster {
                j += 1;
            }
            let left = g.pen;
            let right = glyphs[j - 1].pen + glyphs[j - 1].advance;
            i = j;
            let a = g.cluster as usize;
            let b = g.cluster_end as usize;
            let first = stops.partition_point(|s| s.utf16 <= a).saturating_sub(1);
            let end = stops.partition_point(|s| s.utf16 < b).min(stops.len() - 1);
            if end <= first || g.source_start == g.source_end {
                // An inserted hyphen or kashida extends its neighbour.
                // Generated statement text has display units of its own.
                // Its gap and mark must stay out of an authored selection.
                if (b == a || (line.inserted_hyphen && b == stops.last().unwrap().utf16))
                    && let Some(prev) = out.last_mut()
                {
                    prev.right = prev.right.max(right);
                }
                continue;
            }
            let rtl = run.rtl();
            let x0 = left.min(right);
            let x1 = left.max(right);
            // Without a GDEF ligature caret list the distance between marks
            // is shared equally by the graphemes, never by scalar units.
            let count = end - first;
            if count > 1 && g.source().len() == b - a && stops[first].utf16 == a && stops[end].utf16 == b {
                for n in 0..count {
                    let k = if rtl { end - 1 - n } else { first + n };
                    let start = g.source_start as usize + (stops[k].utf16 - a);
                    let finish = g.source_start as usize + (stops[k + 1].utf16 - a);
                    let x = |part: usize| x0 + (x1 - x0) * (part as f64 / count as f64);
                    push(
                        &mut out,
                        Cell {
                            source: start..finish,
                            text: stops[k].utf8..stops[k + 1].utf8,
                            left: x(n),
                            right: x(n + 1),
                            rtl,
                        },
                    );
                }
            } else {
                push(
                    &mut out,
                    Cell { source: g.source(), text: stops[first].utf8..stops[end].utf8, left: x0, right: x1, rtl },
                );
            }
        }
    }
    if !line.letter_edges.is_empty() {
        let adjust = |byte: usize| {
            let at = stops.binary_search_by_key(&byte, |o| o.utf8).ok()?;
            let cluster = stops[at].utf16 as u32;
            let slot = line.letter_edges.binary_search_by_key(&cluster, |e| e.0).ok()?;
            Some(line.letter_edges[slot].1)
        };
        for cell in &mut out {
            if !cell.rtl {
                cell.left = adjust(cell.text.start).unwrap_or(cell.left);
                cell.right = adjust(cell.text.end).unwrap_or(cell.right).max(cell.left);
            }
        }
    }
    for span in line.invisible.iter() {
        let Some(previous) = out.iter().find(|c| c.source.end == span.start) else { continue };
        let at = previous.last().at;
        out.push(Cell { source: span.clone(), text: 0..0, left: at, right: at, rtl: previous.rtl });
    }
    if let Some(spaces) = &line.hanging_spaces {
        // Continue from the logical end. In mixed directions this need
        // not be the last glyph in paint order.
        let edge = out.iter().max_by_key(|c| c.source.end).map(Cell::last);
        let rtl = edge.map_or(line.rtl, |e| e.rtl);
        let mut at = edge.map_or(0., |e| e.at);
        let end = line.text.len();
        let step = if rtl { -spaces.advance } else { spaces.advance };
        for unit in spaces.source.clone() {
            let next = at + step;
            out.push(Cell { source: unit..unit + 1, text: end..end, left: at.min(next), right: at.max(next), rtl });
            at = next;
        }
    }
    out
}

impl Row<'_> {
    pub fn edges(self) -> Vec<Edge> {
        let clusters = cells(&self.line.line);
        let mut result = Vec::with_capacity(2 * clusters.len().max(1));
        for c in clusters {
            result.extend(c.edges());
        }
        if result.is_empty() && self.line.role.is_text() {
            let l = &self.line.line;
            result.push(Edge { unit: l.source.start, at: 0.0, side: Affinity::Downstream, rtl: l.rtl });
            result.push(Edge { unit: l.source.end, at: l.advance, side: Affinity::Upstream, rtl: l.rtl });
        }
        result
    }

    pub fn nearest(self, axis: f64) -> Option<Edge> {
        self.pick(axis, false)
    }

    pub fn pointed(self, axis: f64) -> Option<Edge> {
        self.pick(axis, true)
    }

    fn pick(self, axis: f64, pointer: bool) -> Option<Edge> {
        // Padding belongs to the label. An adjacent space can be nearer
        // in page coordinates but point outside the Markdown delimiters.
        let line = &self.line.line;
        let cluster = cells(line);
        let edges = |cell: &Cell| [(cell.first(), cell.text.start), (cell.last(), cell.text.end)];
        if let Some(label) = line.code_boxes().iter().find(|c| {
            let end = c.start + c.frame.width;
            let at_close = pointer && !line.rtl && (axis - end).abs() <= self.roundoff();
            axis > c.start && (axis < end || at_close)
        }) {
            let local = cluster
                .iter()
                .filter(|c| c.text.start < label.text.end && label.text.start < c.text.end)
                .flat_map(edges);
            if let Some(edge) = self.closest(axis, local, pointer) {
                return Some(edge);
            }
        }
        if cluster.is_empty() {
            return self.nearest_in(axis, self.edges());
        }
        self.closest(axis, cluster.iter().flat_map(edges), pointer)
    }

    pub fn nearest_in(self, axis: f64, edges: impl IntoIterator<Item = Edge>) -> Option<Edge> {
        self.closest(axis, edges.into_iter().map(|edge| (edge, 0)), false)
    }

    fn roundoff(self) -> f64 {
        8. * f64::EPSILON * self.line.line.advance.abs().max(self.line.line.measure.abs()).max(1.)
    }

    // At a shared start, retain the cursor after closing markup when
    // the final visible space follows a jump in the source map.
    fn final_gap(self, at: usize, edge: &Edge) -> bool {
        let l = &self.line.line;
        let s = &l.text[at..];
        at != 0
            && s.chars().next().is_some_and(|c| c.is_whitespace() && c.len_utf8() == s.len())
            && !l.glyphs.iter().any(|g| g.source_end as usize == edge.unit)
    }

    fn closest(self, axis: f64, edges: impl IntoIterator<Item = (Edge, usize)>, pointer: bool) -> Option<Edge> {
        let tolerance = self.roundoff();
        edges
            .into_iter()
            .min_by(|(a, from), (b, to)| {
                // At a shared bidi boundary, both edges remain possible. A
                // pointer inside a run belongs to it. Right on the seam the
                // logical first segment owns the hit, even on a mirrored page.
                if pointer && from != to && (a.at - b.at).abs() <= tolerance {
                    let delta = axis - a.at;
                    if delta.abs() <= tolerance {
                        if a.side == Affinity::Downstream && b.side == Affinity::Downstream {
                            return self.final_gap(*to, b).cmp(&self.final_gap(*from, a)).then_with(|| from.cmp(to));
                        }
                        return from.cmp(to);
                    }
                    let faces_pointer = |e: &Edge| ((e.side == Affinity::Downstream) != e.rtl) == (delta > 0.);
                    return faces_pointer(b).cmp(&faces_pointer(a));
                }
                (a.at - axis)
                    .abs()
                    .total_cmp(&(b.at - axis).abs())
                    .then_with(|| (a.rtl != self.line.line.rtl).cmp(&(b.rtl != self.line.line.rtl)))
                    .then_with(|| {
                        let hidden = |e: &Edge| self.line.line.invisible.iter().any(|r| r.start == e.unit);
                        hidden(b).cmp(&hidden(a))
                    })
                    .then_with(|| (a.side != Affinity::Downstream).cmp(&(b.side != Affinity::Downstream)))
            })
            .map(|(edge, _)| edge)
    }
}
