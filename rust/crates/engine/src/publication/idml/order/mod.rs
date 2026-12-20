//! Reading order across page frames, notes, tables, masters and the
//! pasteboard. Anchored threads remain directly addressable.
mod anchors;
mod frames;
mod model;
use super::{
    Document,
    geometry::{Bounds, ItemIndex},
    story::Direction,
};
use indexmap::IndexMap;
pub use model::*;
use std::cmp::Ordering;
use std::collections::HashMap;

/// Borrowed placement graph. Top-level stories and anchored stories
/// have one shared table. A lookup never needs to scan the graph.
#[derive(Debug)]
pub struct ReadingOrder<'a> {
    entries: IndexMap<&'a str, OrderedStory<'a>>,
    top: Vec<usize>,
}
impl<'a> ReadingOrder<'a> {
    /// Find a placed, anchored or unplaced story by its InDesign ID.
    pub fn get(&self, key: &str) -> Option<&OrderedStory<'a>> {
        self.entries.get(key)
    }
    /// Visit every story once, in source order.
    pub fn all(&self) -> impl ExactSizeIterator<Item = &OrderedStory<'a>> {
        self.entries.values()
    }
    /// Visit top-level stories in the resolved reading order.
    pub fn iter(&self) -> impl ExactSizeIterator<Item = &OrderedStory<'a>> {
        self.top.iter().map(|&i| &self.entries[i])
    }
}
impl Document {
    /// Resolve logical order using a new index. Use
    /// [ItemIndex::reading_order] when also querying geometry.
    pub fn reading_order(&self) -> ReadingOrder<'_> {
        self.item_index().reading_order()
    }
}
impl<'a> ItemIndex<'a> {
    /// Reuse this index to classify all story placements and resolve
    /// thread order, nested anchors and columns.
    pub fn reading_order(&self) -> ReadingOrder<'a> {
        let doc = self.document();
        let mut places = frames::placements(doc, self);
        let mut entries = IndexMap::with_capacity(doc.stories.len());
        for story in doc.stories.values() {
            let frames = frames::threaded(places.remove(story.id.as_str()).unwrap_or_default());
            let flags = StoryFlags::classify(&frames, story.endnotes);
            entries.insert(story.id.as_str(), OrderedStory { story, frames, flags, anchored: Vec::new() });
        }
        anchors::attach(&mut entries);
        let top = sequence(doc, &entries);
        ReadingOrder { entries, top }
    }
}
#[derive(Clone, Copy)]
struct Position {
    index: usize,
    rtl: bool,
    b: Bounds,
}
fn compare(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}
fn sort_band(band: &mut [Position], rtl: bool) {
    let reverse = rtl || band.iter().all(|v| v.rtl);
    band.sort_by(|a, b| {
        let column = if reverse { compare(b.b.right, a.b.right) } else { compare(a.b.left, b.b.left) };
        column.then_with(|| compare(a.b.top, b.b.top))
    });
}
#[derive(Default)]
struct Region {
    placed: Vec<Position>,
    other: Vec<usize>,
}
impl Region {
    fn add(&mut self, entry: &OrderedStory<'_>, index: usize) {
        if let Some(b) = entry.first().and_then(|f| f.bounds) {
            self.placed.push(Position { index, rtl: entry.story.direction == Direction::Rtl, b })
        } else {
            self.other.push(index)
        }
    }
    fn append(mut self, rtl: bool, output: &mut Vec<usize>) {
        let places = &mut self.placed;
        places.sort_by(|a, b| compare(a.b.top, b.b.top).then_with(|| compare(a.b.left, b.b.left)));
        let mut start = 0;
        let (mut top, mut bottom) = (0_f64, 0_f64);
        for i in 0..places.len() {
            let b = places[i].b;
            let shared = bottom.min(b.bottom) - top.max(b.top);
            let least = (bottom - top).min(b.height());
            if i > start && shared > 0. && shared >= least / 2. {
                bottom = bottom.max(b.bottom)
            } else {
                sort_band(&mut places[start..i], rtl);
                start = i;
                top = b.top;
                bottom = b.bottom;
            }
        }
        sort_band(&mut places[start..], rtl);
        output.extend(places.iter().map(|p| p.index));
        output.extend(self.other);
    }
}
fn sequence(doc: &Document, entries: &IndexMap<&str, OrderedStory<'_>>) -> Vec<usize> {
    let mut pages = HashMap::<isize, Region>::new();
    let mut boards = HashMap::<&str, Region>::new();
    let mut templates = HashMap::<(&str, Option<&str>), Region>::new();
    let mut unplaced = Vec::new();
    for (i, entry) in entries.values().enumerate() {
        if entry.flags.anchored {
            continue;
        }
        let Some(first) = entry.first() else {
            unplaced.push(i);
            continue;
        };
        let region = if first.spread.master {
            let frame = &entry.frames[0];
            templates.entry((frame.spread.id.as_str(), frame.page.map(|p| p.id.as_str()))).or_default()
        } else if first.pasteboard {
            boards.entry(&first.spread.id).or_default()
        } else {
            pages.entry(first.page_index).or_default()
        };
        region.add(entry, i)
    }
    let mut output = Vec::with_capacity(entries.len());
    let rtl = doc.resources.preferences.right_to_left;
    for s in &doc.layout.spreads {
        for p in &s.pages {
            if let Some(r) = pages.remove(&p.index) {
                r.append(rtl, &mut output)
            }
        }
        if let Some(r) = boards.remove(s.id.as_str()) {
            r.append(rtl, &mut output)
        }
    }
    for m in &doc.layout.master_spreads {
        for page in m.pages.iter().map(|p| Some(p.id.as_str())).chain(std::iter::once(None)) {
            if let Some(r) = templates.remove(&(m.id.as_str(), page)) {
                r.append(rtl, &mut output)
            }
        }
    }
    output.extend(unplaced);
    output
}
