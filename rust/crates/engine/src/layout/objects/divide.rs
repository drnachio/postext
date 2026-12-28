//! A table cut between its rows. Its cells, its description and its note
//! are set once. A part takes the rows that its place holds and repeats
//! those of the header, and only the last one carries the note.
pub(in crate::layout) use super::table::Part;
use super::{
    Content, Display, Frame, Item, Plan,
    legend::{Legend, Measured, Parts, Slot},
    paragraph_lines,
    table::{self, Grid, Rows},
};
use crate::{
    Composer, Result,
    vdt::{LineRole, Object, Table, TablePart},
};
use serde_json::Value;
use std::sync::Arc;

/// Rows of the last part, when the one before can spare them.
const TAIL: usize = 3;
/// Rows under the header that a table in the text leaves behind.
const HEAD: usize = 2;

/// What becomes of the rows that find no room.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::layout) enum Excess {
    Continue,
    Drop,
    /// The whole table is left out.
    Hide,
}

pub(in crate::layout) struct Divided {
    grid: Grid,
    rows: Rows,
    legend: Legend,
    words: Parts,
    whole: Arc<Table>,
    pub excess: Excess,
    /// Whether a table in the text is cut too.
    pub inline: bool,
}

/// The words of a whole table, as they were set.
pub(super) struct Words<'a> {
    pub legend: Legend,
    pub measured: Measured,
    pub kind: Option<&'a Value>,
    pub style: &'a crate::ParagraphStyle,
}

/// How a cut is looked for.
pub(in crate::layout) struct Search {
    pub start: usize,
    /// Depth of the place, without the gap of a floating table.
    pub room: f64,
    /// The first row a part may end before.
    pub least: usize,
    /// The place has to take something.
    pub force: bool,
}

impl Divided {
    pub(super) fn new(
        plan: &Plan<'_>,
        worker: &mut Composer,
        (grid, whole): (Grid, Table),
        words: Words<'_>,
        spec: &Value,
    ) -> Result<Option<Self>> {
        let settings = table::settings(plan.styles, spec);
        let excess = match settings["overflow"].as_str() {
            Some("hide") => Excess::Hide,
            Some("clip") => Excess::Drop,
            _ => Excess::Continue,
        };
        let rows = grid.rows();
        if rows.heights.len() < grid.headers + 2 && excess != Excess::Hide {
            return Ok(None);
        }
        let Words { legend, measured, kind, style } = words;
        let words = legend.parts(plan, worker, measured, (kind, style, settings), whole.bounds.width)?;
        let inline = settings["splitInline"] != false;
        Ok(Some(Self { grid, rows, legend, words, whole: Arc::new(whole), excess, inline }))
    }

    pub fn len(&self) -> usize {
        self.rows.heights.len()
    }

    /// Where the rows that follow the header start again.
    pub fn first(&self, start: usize) -> usize {
        start.max(self.grid.headers)
    }

    /// The first row before which a table in the text may end.
    pub fn least(&self, start: usize) -> usize {
        if start > 0 {
            self.first(start) + 1
        } else {
            (self.grid.headers + if self.excess == Excess::Continue { HEAD } else { 1 }).min(self.len())
        }
    }

    /// Whether a table in the text has rows for a first and a last part.
    pub fn worth(&self) -> bool {
        self.excess != Excess::Continue || self.len() - self.grid.headers >= HEAD + TAIL
    }

    /// The rows of a part, as an item of its own.
    pub fn piece(&self, item: &Item, part: Part) -> Item {
        let Content::Display(whole) = &item.content else { unreachable!("a table") };
        let mut lines = vec![];
        let (mut table, mut depth) = self.grid.set(Some(part), &mut lines);
        let first = part.start == 0;
        table.part = Some(Arc::new(TablePart {
            start: part.start,
            end: part.end,
            continues: part.continues,
            whole: self.whole.clone(),
        }));
        let mut object = Object::Table(table);
        let words = if part.continues {
            if first { &self.words.first } else { &self.words.middle }
        } else if first {
            &self.words.whole
        } else {
            &self.words.last
        };
        let width = self.whole.bounds.width;
        let background = self.legend.place(words, Slot::full(width), Some(&mut object), &mut depth, &mut lines);
        if part.continues
            && let Some((p, gap)) = &self.words.marker
        {
            let from = lines.len();
            paragraph_lines(p, 0., depth + gap, LineRole::Generated, &mut lines);
            for line in &mut lines[from..] {
                line.bounds.x = width - line.bounds.width;
            }
            depth += gap + p.depth;
        }
        let frame = match whole.frame {
            Some(Frame::Turn { clockwise, full_slot, offset, extent, .. }) => {
                Some(Frame::Turn { clockwise, full_slot, offset, extent, height: depth })
            }
            Some(Frame::Upright { offset, width, extent, share, ignored, .. }) => {
                Some(Frame::Upright { offset, width, height: depth, extent, share, ignored })
            }
            other => other,
        };
        let turned = matches!(frame, Some(Frame::Turn { .. } | Frame::Upright { .. }));
        let display = Display {
            columns: whole.columns,
            frame,
            caption: if first { whole.caption.clone() } else { self.words.continued.clone() },
            caption_background: background,
            resource_note: whole.resource_note.clone(),
            picture_fit: None,
            adjust: Default::default(),
            margin: None,
            floating: whole.floating,
            wrap: whole.wrap.clone(),
            refused: whole.refused,
            aside: whole.aside,
            object: Some(Arc::new(object)),
            lines: lines.into(),
            depth: if turned { whole.depth } else { depth.max(0.01) },
            divided: whole.divided.clone(),
        };
        Item { content: Content::Display(display), ..item.clone() }
    }

    /// Every row from `start` on, as the last part.
    pub fn rest(&self, item: &Item, start: usize) -> Item {
        self.piece(item, Part { start, end: self.len(), continues: false })
    }

    /// The parts of an upright table that is taller than the column of its
    /// box, one after the other. None if it fits or is not cut.
    pub(super) fn stacked(&self, item: &Item) -> Option<Vec<Item>> {
        let fits = |part: &Item| across(part).is_none_or(|(height, extent)| height <= extent + 0.01);
        if fits(item) || !self.inline || self.excess == Excess::Hide {
            return None;
        }
        let (_, room) = across(item)?;
        let mut parts: Vec<Item> = vec![];
        let mut start = 0;
        while self.first(start) < self.len() {
            let search = Search { start, room, least: self.first(start) + 1, force: true };
            let (part, piece) = self.cut(item, &search, fits)?;
            let anchor = item.anchor.clone().filter(|_| parts.is_empty());
            parts.push(Item { anchor, ..piece });
            if !part.continues {
                break;
            }
            start = part.end;
        }
        (parts.len() > 1 || self.excess == Excess::Drop).then_some(parts)
    }

    /// The furthest row before which the part can end in `budget`, off a row
    /// that names the ones left for the next part.
    fn plan(&self, start: usize, budget: f64) -> usize {
        let Rows { heights, free, heads } = &self.rows;
        let headers = self.grid.headers;
        let from = if start > 0 { self.first(start) } else { 0 };
        let mut taken = if start > 0 { heights[..headers].iter().sum::<f64>() } else { 0. };
        let mut best = start;
        for row in from..heights.len() {
            taken += heights[row];
            if taken > budget + 0.01 {
                break;
            }
            if free[row] {
                best = row + 1;
            }
        }
        let floor = self.first(start) + 1;
        let mut cut = best;
        while cut > floor && heads[cut - 1] {
            cut -= 1;
        }
        if cut > floor || best <= floor { cut } else { best }
    }

    /// The part from row `search.start` that a place holds, by `fits`.
    pub fn cut(&self, item: &Item, search: &Search, fits: impl Fn(&Item) -> bool) -> Option<(Part, Item)> {
        let Search { start, room, least, force } = *search;
        let rows = self.len();
        let Rows { free, heads, .. } = &self.rows;
        let split = self.excess == Excess::Continue;
        let set = |end: usize| {
            let part = Part { start, end, continues: end < rows && split };
            (part, self.piece(item, part))
        };
        // What stands around the rows, from a part with the least of them.
        let one = self.piece(item, Part { start, end: self.first(start) + 1, continues: true });
        let mut end = self.plan(start, room - around(&one));
        if end < least {
            if !force {
                return None;
            }
            end = least;
        }
        let tail = rows - end;
        if split && tail > 0 && tail < TAIL {
            let mut e = rows.saturating_sub(TAIL);
            while e > least && (!free[e - 1] || heads[e - 1]) {
                e -= 1;
            }
            if e >= least && e + TAIL >= end {
                end = e;
            }
        }
        let mut found = set(end);
        for _ in 0..8 {
            if end <= least || fits(&found.1) {
                break;
            }
            end -= 1;
            while end > least && !free[end - 1] {
                end -= 1;
            }
            found = set(end);
        }
        (force || fits(&found.1)).then_some(found)
    }
}

/// How far the rows of a turned or an upright table run across the page, and
/// the room they have there.
pub(in crate::layout) fn across(item: &Item) -> Option<(f64, f64)> {
    match &item.content {
        Content::Display(Display {
            frame: Some(Frame::Turn { height, extent, .. } | Frame::Upright { height, extent, .. }),
            ..
        }) => Some((*height, *extent)),
        _ => None,
    }
}

/// The depth of a table without its rows.
fn around(item: &Item) -> f64 {
    let Content::Display(d) = &item.content else { return 0. };
    let depth = across(item).map_or(d.depth, |(height, _)| height);
    let Some(Object::Table(table)) = d.object.as_deref() else { return depth };
    depth - table.bounds.height
}

impl Item {
    /// The measured rows of a table that can be cut between them.
    pub(in crate::layout) fn divided(&self) -> Option<&Arc<Divided>> {
        if let Content::Display(d) = &self.content { d.divided.as_ref() } else { None }
    }

    /// The rows of this item, when it is a part of a table.
    pub(in crate::layout) fn table_part(&self) -> Option<&Arc<TablePart>> {
        let Content::Display(d) = &self.content else { return None };
        let Some(Object::Table(table)) = d.object.as_deref() else { return None };
        table.part.as_ref()
    }
}
