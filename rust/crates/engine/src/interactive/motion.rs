use super::{
    Affinity, Caret, LineId, Row,
    cells::{self, Edge},
};
use crate::{Error, Location, Result, Snapshot, WritingMode};
use unicode_segmentation::UnicodeSegmentation;

/// Logical word navigation can stop at either edge.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WordStop {
    /// Start of a word.
    Start,
    /// End of a word.
    End,
}

/// Movement independent of keyboard shortcuts or a particular editor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Motion {
    /// Physically left.
    Left,
    /// Physically right.
    Right,
    /// Physically up.
    Up,
    /// Physically down.
    Down,
    /// Next grapheme in reading order.
    Next,
    /// Previous grapheme in reading order.
    Previous,
    /// Next word boundary of the given kind.
    NextWord(WordStop),
    /// Previous word boundary of the given kind.
    PreviousWord(WordStop),
    /// First logical edge of the current line.
    LineStart,
    /// Last logical edge of the current line.
    LineEnd,
    /// Preceding line in reading order, retaining the inline goal.
    LineBefore,
    /// Following line in reading order, retaining the inline goal.
    LineAfter,
    /// First editable position of this block.
    BlockStart,
    /// Last editable position of this block.
    BlockEnd,
    /// First editable position of the publication.
    TextStart,
    /// Last editable position of the publication.
    TextEnd,
}

/// Preserve this value between successive motions across lines to retain
/// the desired inline displacement, including past short lines.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Navigation {
    /// Current position.
    pub caret: Caret,
    /// Target coordinate relative to the beginning of a column.
    pub goal: Option<f64>,
}
impl From<Caret> for Navigation {
    fn from(caret: Caret) -> Self {
        Self { caret, goal: None }
    }
}

fn directed(index: usize, count: usize, forward: bool) -> usize {
    if forward { index } else { count - 1 - index }
}

impl Snapshot {
    fn walk_rows(&self, from: Option<LineId>, forward: bool) -> Option<Row<'_>> {
        let start =
            from.map_or_else(|| if forward { 0 } else { self.page_count().saturating_sub(1) }, |r| r.location.page);
        let n = if forward { self.page_count().checked_sub(start)? } else { start + 1 };
        for offset in 0..n {
            let page = if forward { start + offset } else { start - offset };
            let p = self.page(page)?;
            let same = from.filter(|r| page == r.location.page);
            let f_count = p.fragments.len();
            let first = same.map_or(0, |r| directed(r.location.fragment, f_count, forward));
            for i in first..f_count {
                let fragment = directed(i, f_count, forward);
                let location = Location { page, fragment };
                let lines = p.fragments[fragment].line_count();
                let begin = same.filter(|r| r.location == location).map_or(0, |r| directed(r.line, lines, forward) + 1);
                for k in begin..lines {
                    let line = directed(k, lines, forward);
                    if let Some(row) = Row::new(self, LineId { location, line }) {
                        return Some(row);
                    }
                }
            }
        }
        None
    }

    /// Resolve a visual or logical motion. A boundary with no neighbour
    /// leaves the caret where it is. A caret from an older revision fails.
    pub fn move_caret(&self, from: impl Into<Navigation>, motion: Motion) -> Result<Navigation> {
        let nav = from.into();
        let caret = nav.caret;
        if caret.revision != self.revision() {
            return Err(Error::StaleRevision);
        }
        let row = Row::new(self, caret.line).filter(|r| r.owner == caret.block).ok_or(Error::InvalidPosition)?;
        let base = self.source(caret.block).ok_or(Error::InvalidPosition)?;
        let Some(unit) = caret.offset.utf16.checked_sub(base.start.utf16 + row.base) else {
            return Err(Error::InvalidPosition);
        };
        if caret.offset.utf16 > base.end.utf16 || self.offset(caret.position())? != caret.offset {
            return Err(Error::InvalidPosition);
        }
        // Tracking or curvature can bring two insertion strokes together.
        // Navigate from the original logical edge, even at a crossing.
        let at = if row.line.line.is_on_path() {
            row.edges()
                .into_iter()
                .find(|e| e.unit == unit && e.rtl == caret.rtl && e.side == caret.affinity)
                .map(|e| e.at)
        } else {
            row.axis(caret.center())
        }
        .filter(|x| x.is_finite())
        .ok_or(Error::InvalidPosition)?;
        let mut goal = None;
        let target = match motion {
            Motion::TextStart | Motion::TextEnd => {
                let end = motion == Motion::TextEnd;
                self.walk_rows(None, !end).and_then(|r| r.extreme(end).map(|p| (r, p)))
            }
            Motion::BlockStart | Motion::BlockEnd => {
                let end = motion == Motion::BlockEnd;
                let mut current = row;
                while let Some(next) = self.walk_rows(Some(current.id), end) {
                    if next.owner != row.owner {
                        break;
                    }
                    current = next;
                }
                current.extreme(end).map(|e| (current, e))
            }
            Motion::LineStart | Motion::LineEnd => row.extreme(motion == Motion::LineEnd).map(|e| (row, e)),
            Motion::Next | Motion::Previous | Motion::NextWord(_) | Motion::PreviousWord(_) => {
                let forward = matches!(motion, Motion::Next | Motion::NextWord(_));
                let stop = match motion {
                    Motion::NextWord(w) | Motion::PreviousWord(w) => Some(w),
                    _ => None,
                };
                self.along_text(row, unit, forward, stop)
            }
            _ => {
                let horizontal = matches!(motion, Motion::Left | Motion::Right);
                let vertical = matches!(motion, Motion::Up | Motion::Down);
                let positive = matches!(motion, Motion::Right | Motion::Down | Motion::LineAfter);
                if (horizontal && !caret.writing.vertical()) || (vertical && caret.writing.vertical()) {
                    let advance = positive != row.line.line.rtl;
                    row.visual(at, positive).map(|e| (row, e)).or_else(|| {
                        let next = self.walk_rows(Some(row.id), advance)?;
                        Some((next, next.extreme(!advance)?))
                    })
                } else {
                    let forward =
                        if horizontal && caret.writing == WritingMode::VerticalRl { !positive } else { positive };
                    let axis = nav.goal.filter(|n| n.is_finite()).unwrap_or_else(|| at + row.indent());
                    goal = Some(axis);
                    self.walk_rows(Some(row.id), forward).and_then(|r| r.nearest(axis - r.indent()).map(|e| (r, e)))
                }
            }
        };
        let next = target.and_then(|(r, e)| r.caret(self, e)).unwrap_or(caret);
        Ok(Navigation { caret: next, goal })
    }

    fn along_text<'a>(
        &'a self,
        mut row: Row<'a>,
        unit: usize,
        forward: bool,
        word: Option<WordStop>,
    ) -> Option<(Row<'a>, Edge)> {
        let origin = row.owner;
        let base = row.base;
        let place = row.id.location;
        let mut first = true;
        loop {
            let mut candidates = if let Some(stop) = word {
                row.words(stop)
            } else {
                cells::cells(&row.line.line).iter().map(|c| if forward { c.last() } else { c.first() }).collect()
            };
            if row.owner == origin && row.base == base {
                if !first
                    && word.is_none()
                    && let Some(mut edge) = row.extreme(!forward)
                    && (if forward { edge.unit > unit } else { edge.unit < unit }
                        || (row.id.location != place && edge.unit == unit && row.line.line.invisible.is_empty()))
                {
                    if forward && edge.unit - unit > 1 {
                        let source = &self.document().chapter(origin.chapter)?.source;
                        let start = self.source(origin)?.start.utf16 + base;
                        let a = source.at_utf16(start + unit).ok()?;
                        let z = source.at_utf16(start + edge.unit).ok()?;
                        if source.slice(a.utf8..z.utf8).ok()?.starts_with("  \n") {
                            edge.unit = unit + 1;
                        }
                    }
                    return Some((row, edge));
                }
                candidates.retain(|e| if forward { e.unit > unit } else { e.unit < unit });
            } else if word.is_none() {
                return Some((row, row.extreme(!forward)?));
            }
            let preference = if forward { Affinity::Upstream } else { Affinity::Downstream };
            let edge = candidates
                .into_iter()
                .min_by_key(|e| (if forward { e.unit } else { usize::MAX - e.unit }, e.side != preference));
            if let Some(e) = edge {
                return Some((row, e));
            }
            row = self.walk_rows(Some(row.id), forward)?;
            first = false;
        }
    }
}

impl Row<'_> {
    fn indent(self) -> f64 {
        let p = self.line.origin() - self.f.bounds.origin();
        if self.line.line.writing.vertical() { p.y } else { p.x }
    }
    pub(super) fn extreme(self, end: bool) -> Option<Edge> {
        let side = if end { Affinity::Upstream } else { Affinity::Downstream };
        self.edges().into_iter().min_by_key(|e| (if end { usize::MAX - e.unit } else { e.unit }, e.side != side))
    }
    fn visual(self, at: f64, positive: bool) -> Option<Edge> {
        self.edges().into_iter().filter(|e| if positive { e.at > at + 1e-6 } else { e.at < at - 1e-6 }).min_by(
            |a, b| {
                let prefer = |e: &Edge| (e.side == Affinity::Upstream) == (positive != e.rtl);
                (a.at - at).abs().total_cmp(&(b.at - at).abs()).then_with(|| prefer(b).cmp(&prefer(a)))
            },
        )
    }
    fn words(self, stop: WordStop) -> Vec<Edge> {
        let list = cells::cells(&self.line.line);
        self.line
            .text()
            .unicode_word_indices()
            .filter_map(|(start, word)| match stop {
                WordStop::Start => list.iter().find(|c| c.text.contains(&start)).map(|c| c.first()),
                WordStop::End => list.iter().find(|c| c.text.contains(&(start + word.len() - 1))).map(|c| c.last()),
            })
            .collect()
    }
}
