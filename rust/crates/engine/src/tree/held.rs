//! The document tree that a reader holds, brought up to date: after an edit
//! only the pages that it changed are written.
use super::{block::Names, frame::encode, page};
use crate::tree::value::{Value, json};
use crate::{
    Block, BlockId, BlockKind, Inline, Offset, Page, Result, Snapshot, SourceRange, Update,
    markup::Span,
    vdt::{Fragment, LineRole, Object},
};
use std::sync::Arc;

/// What an edit did to the source: the part that it replaced, and where the
/// replacement stands.
#[derive(Clone, Copy, Debug)]
struct Move {
    before: SourceRange,
    after: SourceRange,
}

impl Move {
    fn delta(&self) -> i64 {
        self.after.end.utf16 as i64 - self.before.end.utf16 as i64
    }

    /// A range of the text before the edit in the text after it. What the
    /// edit reached goes to the whole of its replacement.
    fn carry(&self, range: SourceRange) -> SourceRange {
        if range.end.utf8 < self.before.start.utf8 {
            return range;
        }
        let shifted = |at: Offset| Offset {
            utf8: at.utf8 - self.before.end.utf8 + self.after.end.utf8,
            utf16: at.utf16 - self.before.end.utf16 + self.after.end.utf16,
        };
        let start = if range.start.utf8 > self.before.end.utf8 {
            shifted(range.start)
        } else if range.start.utf8 < self.after.start.utf8 {
            range.start
        } else {
            self.after.start
        };
        let end = if range.end.utf8 > self.before.end.utf8 { shifted(range.end) } else { self.after.end };
        SourceRange { start, end, ..range }
    }
}

/// A document tree already written, with the edits made since. It shares
/// its pages with the snapshot of the session.
#[derive(Clone, Debug)]
pub struct HeldTree {
    shown: Snapshot,
    /// The document after the last edit.
    last: Snapshot,
    edits: Vec<Move>,
    /// An edit reached more than the text of one block.
    wide: bool,
}

/// Whether a range of the source is in the text of one block. The attributes
/// of a block, the fences around it and a mark that stands by itself are
/// outside.
fn inside(book: &Snapshot, range: SourceRange) -> bool {
    let Some(chapter) = book.chapter(range.chapter) else { return false };
    let (mut low, mut high) = (0, chapter.len());
    while low < high {
        let middle = (low + high) / 2;
        if chapter.range(middle).is_some_and(|r| r.start.utf8 <= range.start.utf8) {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    let Some(index) = low.checked_sub(1) else { return false };
    let words = chapter
        .block(index)
        .is_some_and(|b| !matches!(b.kind, BlockKind::Begin(_) | BlockKind::End(_) | BlockKind::Directive(_)));
    words && chapter.range(index).is_some_and(|r| range.end.utf8 <= r.end.utf8)
}

/// The number of the figure or table that a fragment is.
fn numbered<'a>(book: &'a Snapshot, f: &Fragment) -> Option<&'a str> {
    let id = match f.object.as_deref()? {
        Object::Image(image) => image.id.as_ref(),
        _ => f.anchor.as_deref()?,
    };
    Some(book.reference_target(id)?.number.as_ref())
}

/// The source that a block tells. The parts drawn for an exercise have the
/// words of all of it, and the lines of a poem count from its first stanza.
fn passage(book: &Snapshot, block: BlockId) -> Option<SourceRange> {
    let own = book.source(block)?;
    if let Some(e) = book.exercises().at(block) {
        let last = book.source(BlockId { index: e.end.checked_sub(1)?, ..e.start })?;
        return Some(SourceRange { end: last.end, ..book.source(e.start)? });
    }
    if !book.block(block)?.verse {
        return Some(own);
    }
    let first = |index: &usize| {
        let stanza = book.block(BlockId { index: *index, ..block }).filter(|b| b.verse);
        stanza.and_then(|b| b.model.as_ref()).is_some_and(|m| m["stanza"] == 0)
    };
    let index = (0..=block.index).rev().find(first).unwrap_or(0);
    Some(SourceRange { end: own.end, ..book.source(BlockId { index, ..block })? })
}

/// Whether each block is of the kind that it was, with its attributes. A
/// block tells the page break before it, and the text that stands before
/// that break. The lines of a poem count from another place when its stanzas
/// belong to another poem.
fn same_kinds(a: &Snapshot, b: &Snapshot) -> bool {
    let (Some(a), Some(b)) = (a.chapter(0), b.chapter(0)) else { return false };
    let stanza = |b: &Block| b.model.as_ref().filter(|_| b.verse).map(|m| (m["stanza"].clone(), m["last"].clone()));
    let same = |(a, b): (&Block, &Block)| {
        std::ptr::eq(a, b) || a.kind == b.kind && a.attrs == b.attrs && a.verse == b.verse && stanza(a) == stanza(b)
    };
    a.len() == b.len() && a.blocks().zip(b.blocks()).all(same)
}

/// Whether a link or a reference leads to another page than it did. It tells
/// that page, although it can print nothing of it.
fn leads_away(old: &Snapshot, now: &Snapshot) -> bool {
    let page = |book: &Snapshot, key: &str| match book.given_name(key) {
        Some((_, named)) => named.place.page,
        None => book.reference_location(key).map(|l| l.page),
    };
    let keys = now.reference_targets().map(|(key, _)| key);
    let moved: Vec<&str> = keys.filter(|key| page(old, key) != page(now, key)).collect();
    if moved.is_empty() {
        return false;
    }
    let named = |key: &str| {
        let key = key.trim_start_matches('#');
        moved.binary_search(&now.reference_key(key).unwrap_or(key)).is_ok()
    };
    let leads = |s: &Span| match &s.role {
        Inline::Reference(key) => named(key),
        _ => s.hyperlink().is_some_and(|link| link.starts_with('#') && named(link)),
    };
    let chapter = now.chapter(0);
    chapter.into_iter().flat_map(|c| c.blocks()).any(|b| b.text.spans.iter().any(leads))
        || now.document().resources().iter().any(|r| {
            let written = r.metadata().to_string();
            moved.iter().any(|key| written.contains(key))
        })
}

/// Whether the words of a fragment have another text or other marks, though
/// its lines are the same. The first use of a term, or its definition, can
/// change what a paragraph tells far away from it: the part of the paragraph
/// on this page tells the places of all its words.
fn reads_other(old: &Snapshot, now: &Snapshot, f: &Fragment) -> bool {
    fn other<T: PartialEq>(a: Option<&T>, b: Option<&T>) -> bool {
        !matches!((a, b), (Some(a), Some(b)) if std::ptr::eq(a, b)) && a != b
    }
    other(old.block(f.block), now.block(f.block))
        || other(old.line_text(f, LineRole::Body), now.line_text(f, LineRole::Body))
}

/// The page that a row of a list of contents leads to, and where its title
/// is written in another chapter.
fn listed(book: &Snapshot, f: &Fragment) -> Option<(usize, Option<i64>)> {
    let entry = f.contents_entry()?;
    if let Some(row) = &entry.book {
        let source = row.head.and_then(|at| book.document().context()?.source(at));
        return Some((row.page.unwrap_or(usize::MAX), source));
    }
    let place = match entry.resource {
        Some(_) => book.contents_destination(f),
        None => book.locations(entry.destination.unwrap_or(entry.target)).first().copied(),
    };
    place.map(|l| (l.page, None))
}

/// The edits kept between two readings. After more of them the reader has
/// the whole tree, so one that never comes back costs no memory.
const EDITS: usize = 1024;

impl HeldTree {
    /// The tree that a reader took from this snapshot.
    pub fn new(shown: &Snapshot) -> Self {
        Self { shown: shown.clone(), last: shown.clone(), edits: vec![], wide: false }
    }

    /// The revision of the tree that the reader has.
    pub fn revision(&self) -> u64 {
        self.shown.revision()
    }

    /// Take note of an edit. Every edit between two readings is needed, in
    /// order.
    pub fn edited(&mut self, update: &Update) {
        if update.reflow != crate::Reflow::Unchanged {
            self.wide |= self.edits.len() == EDITS
                || !inside(&self.last, update.before)
                || !inside(&update.snapshot, update.after);
            if self.wide {
                self.edits.clear();
            } else {
                self.edits.push(Move { before: update.before, after: update.after });
            }
        }
        self.last = update.snapshot.clone();
    }

    /// Take note of another place of the document in its book. `composed` tells
    /// that its pages are others, so the reader has to take all of them.
    pub fn replaced(&mut self, now: &Snapshot, composed: bool) {
        if composed {
            self.wide = true;
            self.edits.clear();
        }
        self.last = now.clone();
    }

    /// [Snapshot::document_tree] of a later snapshot, where each page that
    /// is as the reader has it is only its number. `moves` has the places
    /// in the source that changed since, in UTF-16 units: a place of those
    /// pages from `at` on is now `delta` further, for each move in order.
    /// The reader has this tree from now on.
    ///
    /// The whole tree, without `moves`, is for a book of several chapters
    /// for an edit of a fence, of attributes, or of the number or the kind of
    /// the blocks, when a reference leads to another page, and after more than
    /// 1,024 edits.
    pub fn update(&mut self, now: &Snapshot) -> serde_json::Value {
        self.changes(now).unwrap_or_else(|| now.tree()).into()
    }

    fn changes(&mut self, now: &Snapshot) -> Option<Value> {
        let edits = std::mem::take(&mut self.edits);
        let old = std::mem::replace(&mut self.shown, now.clone());
        let wide = std::mem::take(&mut self.wide);
        self.last = now.clone();
        let names = Names::of(now);
        // A place in the source does not name its chapter.
        let single = now.document().chapter_count() == 1 && old.document().chapter_count() == 1;
        // The numbers of the blocks follow from where the figures are named.
        let numbers = |book: &Snapshot| book.chapters.get(0).and_then(|c| c.exchange.clone());
        if wide
            || !single
            || numbers(&old) != numbers(now)
            || Names::of(&old) != names
            || !same_kinds(&old, now)
            || leads_away(&old, now)
        {
            return None;
        }
        let mut touched: Vec<SourceRange> = vec![];
        for edit in &edits {
            touched.iter_mut().for_each(|range| *range = edit.carry(*range));
            touched.push(edit.after);
        }
        // The rows of the contents count from the end of the front matter.
        let front = now.chapter(0).is_some_and(|c| c.front.body.utf16 > 0);
        let counted = |f: &Fragment| front && f.contents_entry().is_some_and(|e| e.book.is_none());
        let alone = |page: &Arc<Page>| {
            let reached = |range: SourceRange| {
                touched.iter().any(|t| range.start.utf8 <= t.end.utf8 && t.start.utf8 <= range.end.utf8)
            };
            old.pages.get(page.index).is_some_and(|before| Arc::ptr_eq(before, page))
                && !page.fragments.iter().any(|f| {
                    counted(f)
                        || passage(now, f.block).is_none_or(reached)
                        || numbered(now, f) != numbered(&old, f)
                        || listed(now, f) != listed(&old, f)
                        || reads_other(&old, now, f)
                        // The parts of a block are numbered, and a listing tells its words in each.
                        || now.locations(f.block) != old.locations(f.block)
                })
        };
        // The half of a spread that shows a frame of the other one tells its text.
        let same = |page: &Arc<Page>| {
            let half = page.composed.as_deref().filter(|c| c.frames.iter().any(|f| f.facing.is_some()));
            let owner = half.and_then(|_| page.facing_page()).and_then(|n| now.pages.get(n));
            alone(page) && owner.is_none_or(alone)
        };
        let mut out = now.around(super::notices::marked(now, &names), &names);
        let pages: Vec<Value> =
            now.pages.iter().map(|p| if same(p) { p.index.into() } else { page::write(now, p, &names) }).collect();
        let moves: Vec<_> = edits.iter().map(|e| json!({"at":e.before.end.utf16,"delta":e.delta()})).collect();
        out.set("pages", pages).set("moves", moves);
        Some(out.into())
    }

    /// [Self::update] as a PVDT v1 frame.
    pub fn frame(&mut self, now: &Snapshot) -> Result<Vec<u8>> {
        self.changes(now).map_or_else(|| now.document_frame(), |tree| encode(&tree))
    }
}
