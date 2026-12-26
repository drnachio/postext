//! Text of the manuscript in the panels of a comic. Each panel is a box that
//! holds its blocks, in its frame or, without one, in the columns.
use crate::tree::value::{Value, json};
use crate::{
    BlockId, BlockKind, Point, Snapshot, Transform,
    tree::{Record, Sheet, block, composed, rect},
    vdt::{Comic, ComposedFrame, Fragment, Page},
};

/// The first number of the boxes that are text panels.
const PANELS: usize = 1_900_000_000;

/// The blocks of a text panel.
#[derive(Clone, Copy, PartialEq)]
pub(in crate::tree) struct Story {
    pub first: BlockId,
    pub last: BlockId,
    /// Its place among those of the book.
    pub number: usize,
}

/// The text panels of the book. A comic in a container has none: its text is
/// part of what the container holds.
pub(in crate::tree) fn stories(book: &Snapshot) -> Vec<Story> {
    let mut out: Vec<Story> = vec![];
    for (number, chapter) in (0..).map_while(|n| Some((n, book.chapter(n)?))) {
        let (mut depth, mut read) = (0usize, 0);
        for (at, script) in chapter.comics() {
            for block in (read..at).filter_map(|i| chapter.block(i)) {
                match block.kind {
                    BlockKind::Begin(_) => depth += 1,
                    BlockKind::End(_) => depth = depth.saturating_sub(1),
                    _ => (),
                }
            }
            read = at;
            let Some(fence) = chapter.range(at).filter(|_| depth == 0) else { continue };
            let mut next = at + 1;
            for range in script.panels.iter().filter_map(|p| p.text.as_ref()) {
                let from = next;
                let within = |i: usize| {
                    let place = chapter.range(i).map(|r| r.start.utf16);
                    place.is_some_and(|n| range.contains(&(n.saturating_sub(fence.start.utf16))))
                };
                while within(next) {
                    next += 1;
                }
                if from < next {
                    let id = |index| BlockId { chapter: number, index };
                    out.push(Story { first: id(from), last: id(next - 1), number: out.len() });
                }
            }
        }
    }
    out
}

/// The fragments of a frame, by their place in the text of the comic.
pub(super) fn shown(comic: &Comic, frame: &ComposedFrame) -> impl Iterator<Item = usize> {
    let all = comic.panel_text().map_or(&[][..], |t| &t.fragments);
    frame.fragments.clone().filter(move |&n| all.get(n).is_some_and(|f| !block::columns(f)))
}

/// The room of the lines of a text panel, on the axes of its own frame, for
/// a fragment of the page that stands in it.
pub(in crate::tree) fn room(page: &Page, at: usize) -> Option<crate::Rect> {
    let holds = |f: &&Fragment| f.comic().is_some_and(|c| c.panel_text().is_some());
    let from = page.fragments[..at].iter().rposition(|f| holds(&f))?;
    let text = page.fragments[from].comic()?.panel_text()?;
    let own = at - from - 1;
    let frame = text.frames.iter().find(|f| f.fragments.contains(&own) && !f.writing.vertical())?;
    if frame.style.is_none() {
        return Some(frame.exchange_surface(frame.rect));
    }
    // A box has its padding around the lines.
    let lines = text.fragments[frame.fragments.clone()].iter().filter(|f| f.parent.is_none()).map(|f| f.bounds);
    lines.reduce(crate::Rect::union)
}

fn source(book: &Snapshot, first: BlockId, last: BlockId) -> Option<(usize, usize)> {
    Some((book.source(first)?.start.utf16, book.source(last)?.end.utf16))
}

/// The boxes of the text panels of a comic with their blocks. `at` is the
/// place of the comic on its page: its text comes after it.
pub(in crate::tree) fn held(sheet: Sheet<'_>, at: usize, comic: &Comic, names: &block::Names) -> Vec<Value> {
    let Sheet { book, page, .. } = sheet;
    let Some(text) = comic.panel_text() else { return vec![] };
    let by = comic.strip().map_or(Point::ZERO, |s| s.offset);
    let mut out = vec![];
    for frame in text.frames.iter() {
        let first = shown(comic, frame).next().map(|n| text.fragments[n].block);
        let story = first.and_then(|id| names.story(id));
        let axes = Transform::translation(by).then(frame.exchange_content_on(&book.styles().page, page.trim));
        let inner = Sheet { axes, frame: Some(frame), ..sheet };
        // What the page did to the text: its size, and the place of a strip.
        let moved = frame.content_transform.then(Transform::translation(by));
        let holder = composed::Holder {
            name: frame.id.to_string(),
            number: PANELS + story.map_or(0, |s| s.number),
            index: None,
            source: story.and_then(|s| source(book, s.first, s.last)),
            first: at + 1,
            back: moved.inverse().filter(|_| moved != Transform::IDENTITY),
        };
        let overlay = composed::panel(inner, None, frame);
        let mut blocks = composed::filled(inner, frame, holder, overlay, names);
        // The box is counted just before the first of its blocks.
        let index = blocks.get(1).and_then(|b| b["contentIndex"].as_u64());
        if let Some(n) = index {
            blocks[0]["contentIndex"] = n.saturating_sub(1).into();
        }
        for block in &mut blocks {
            block["columnIndex"] = 0.into();
        }
        out.extend(blocks);
    }
    out
}

/// The box of a text panel without a cell, open in a column.
pub(in crate::tree) struct Loose {
    pub story: BlockId,
    pub number: usize,
    pub column: usize,
    /// The name of the box and how many blocks it holds.
    pub name: String,
    pub count: usize,
    /// Its place among the blocks of the column.
    at: usize,
    area: crate::Rect,
}

/// The columns that a panel without a cell fills, in order.
fn parts(book: &Snapshot, story: &Story) -> Vec<(usize, usize, BlockId, BlockId)> {
    let mut out: Vec<(usize, usize, BlockId, BlockId)> = vec![];
    for index in story.first.index..=story.last.index {
        let id = BlockId { index, ..story.first };
        for place in book.locations(id).iter() {
            let Some((page, f)) = book.page(place.page).zip(book.fragment(*place)) else { continue };
            if !page.in_columns(place.fragment) {
                continue;
            }
            match out.iter_mut().find(|p| (p.0, p.1) == (place.page, f.column)) {
                Some(part) => part.3 = id,
                None => out.push((place.page, f.column, id, id)),
            }
        }
    }
    out.sort_by_key(|p| (p.0, p.1));
    out
}

impl Loose {
    pub fn open(
        sheet: Sheet<'_>,
        f: &Fragment,
        story: &Story,
        name: String,
        index: usize,
        column: &mut Vec<Value>,
    ) -> Self {
        let Sheet { book, page, .. } = sheet;
        let parts = parts(book, story);
        let part = parts.iter().position(|p| (p.0, p.1) == (page.index, f.column));
        let (from, to) = part.map_or((story.first, story.last), |n| (parts[n].2, parts[n].3));
        let mut callout = json!({"styleId":composed::FRAME});
        if let Some(n) = part.filter(|_| parts.len() > 1) {
            callout["part"] = n.into();
            callout["continued"] = (n + 1 < parts.len()).into();
        }
        let number = PANELS + story.number;
        let mut out = Record::default();
        out.set("id", name.as_str()).set("type", "callout").set("lines", json!([])).set("pageIndex", page.index);
        out.set("columnIndex", f.column).set("containerId", number).set("callout", callout);
        out.set("contentIndex", index);
        if let Some((start, end)) = source(book, from, to) {
            out.set("sourceStart", start).set("sourceEnd", end);
        }
        let area = Self::room(page, f);
        column.push(out.into());
        Self { story: story.first, number, column: f.column, name, count: 0, at: column.len() - 1, area }
    }

    /// The room of a fragment, as wide as its column.
    fn room(page: &Page, f: &Fragment) -> crate::Rect {
        let own = f.transform.bounds(f.bounds);
        let Some(column) = page.columns.get(f.column).map(|c| c.flow_bounds) else { return own };
        if page.writing.vertical() {
            crate::Rect { y: column.y, height: column.height, ..own }
        } else {
            crate::Rect { x: column.x, width: column.width, ..own }
        }
    }

    /// Put a block in the box.
    pub fn add(&mut self, sheet: Sheet<'_>, f: &Fragment, block: Value, column: &mut Vec<Value>) {
        if f.parent.is_none() {
            self.area = self.area.union(Self::room(sheet.page, f));
        }
        let area = rect(sheet.place(self.area));
        let own = &mut column[self.at];
        own["designOverlay"] = json!({"bbox":&area,"blocks":[]});
        own["bbox"] = area;
        self.count += 1;
        column.push(block);
    }
}
