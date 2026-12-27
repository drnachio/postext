//! The words of an exercise that the page sets apart from their paragraph:
//! the two sides of a match, and the options that share a row. Each leads
//! once to the place where it is written. Keys and answers lead nowhere.
use super::{Authored, PageWriter};
use crate::{BlockId, BlockKind, Fragment, markup::Text};
use std::{collections::BTreeMap, ops::Range};

/// The place of some words that stand once in a text, as whole words.
fn once(text: &str, words: &str) -> Option<usize> {
    let whole = |at: &usize| {
        let letter = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        !letter(text[..*at].chars().next_back()) && !letter(text[*at + words.len()..].chars().next())
    };
    let mut found = text.match_indices(words).map(|m| m.0).filter(whole);
    found.next().filter(|_| found.next().is_none())
}

fn units(text: &str) -> usize {
    text.encode_utf16().count()
}

/// The sides of an item, or all of it.
fn sides(text: &str) -> impl Iterator<Item = Range<usize>> {
    let mark = ["->", "→", "⟶"].iter().find_map(|s| Some((text.find(s)?, s.len())));
    let (end, next) = mark.map_or((text.len(), text.len()), |(at, len)| (at, at + len));
    [0..end, next..text.len()].into_iter().filter_map(move |r| {
        let part = &text[r.clone()];
        let start = r.start + part.len() - part.trim_start().len();
        (units(part.trim()) > 1).then(|| start..start + part.trim().len())
    })
}

/// Words of an exercise, and where the chapter has them.
struct Item {
    block: BlockId,
    words: String,
    source: usize,
    /// Its paragraph is on a page of its own.
    set: bool,
}

/// The items of the exercise that was read last.
pub(in crate::publication::word) struct Items {
    /// The first chapter of its volume in the file.
    base: usize,
    exercise: BlockId,
    end: usize,
    list: Vec<Item>,
    /// How many of those without a paragraph have the same words.
    same: BTreeMap<String, usize>,
}

impl Items {
    fn holds(&self, base: usize, id: BlockId) -> bool {
        self.base == base && self.exercise.chapter == id.chapter && (self.exercise.index..self.end).contains(&id.index)
    }

    /// Whether no other item that the fragment can print has these words.
    fn alone(&self, item: &Item, id: BlockId) -> bool {
        let own = self.list.iter().filter(|i| i.set && i.block == id && i.words == item.words).count();
        self.same.get(&item.words).copied().unwrap_or(0) + own == 1
    }
}

impl PageWriter<'_, '_> {
    /// The items of the exercise of a fragment that have no paragraph of
    /// their own, with their places in the chapter.
    fn items(&self, f: &Fragment) -> Option<Items> {
        let holds = |e: &&crate::exercises::Exercise| {
            e.start.chapter == f.block.chapter && (e.start.index..e.end).contains(&f.block.index)
        };
        let ex = self.view.exercises.all().iter().find(holds)?;
        let mut out =
            Items { base: self.chapter_base, exercise: ex.start, end: ex.end, list: vec![], same: BTreeMap::new() };
        for id in (ex.start.index + 1..ex.end).map(|index| BlockId { index, ..ex.start }) {
            let Some(block) = self.view.block(id).filter(|b| matches!(b.kind, BlockKind::ListItem(..))) else {
                continue;
            };
            let Some(source) = self.view.source(id) else { continue };
            let set = !self.view.locations(id).is_empty();
            for side in sides(&block.text.value) {
                let words = &block.text.value[side.clone()];
                let (first, len) = (units(&block.text.value[..side.start]), units(words));
                // Words with marks inside are not written as they are printed.
                if let (Some(from), Some(to)) = (block.text.original(first), block.text.original(first + len - 1))
                    && to + 1 - from == len
                {
                    if !set {
                        *out.same.entry(words.to_owned()).or_default() += 1;
                    }
                    out.list.push(Item { block: id, words: words.to_owned(), source: source.start.utf16 + from, set });
                }
            }
        }
        Some(out)
    }

    /// Where each unit of these printed words is written.
    pub(super) fn written(&mut self, f: &Fragment, printed: &str) -> Option<Vec<Option<usize>>> {
        let known = self.writer.items.take().filter(|i| i.holds(self.chapter_base, f.block));
        let items = known.or_else(|| self.items(f))?;
        let places = self.places(f, printed, &items);
        self.writer.items = Some(items);
        places
    }

    fn places(&mut self, f: &Fragment, printed: &str, items: &Items) -> Option<Vec<Option<usize>>> {
        let line = printed.replace('\n', " ");
        let own = line.trim();
        let mut out = vec![None; units(&line)];
        let chapter = f.block.chapter + self.chapter_base;
        let mut put = |at: usize, len: usize, source: usize| {
            if !self.writer.placed.insert((chapter, source)) {
                return false;
            }
            for i in 0..len {
                out[at + i] = Some(source + i);
            }
            true
        };
        let mut found = false;
        // The items that are longer than the line cannot be in it.
        for item in items.list.iter().filter(|i| (!i.set || i.block == f.block) && i.words.len() <= line.len()) {
            if let Some(at) = once(&line, &item.words)
                && items.alone(item, f.block)
            {
                found |= put(units(&line[..at]), units(&item.words), item.source);
            }
        }
        // One line of a side that takes several.
        if !found && units(own) > 1 {
            let of = items.list.iter().filter(|i| !i.set || i.block == f.block);
            let mut within = of.filter_map(|i| Some(i.source + units(&i.words[..once(&i.words, own)?])));
            if let (Some(source), None) = (within.next(), within.next()) {
                let start = line.len() - line.trim_start().len();
                found = put(units(&line[..start]), units(own), source);
            }
        }
        (found && out.iter().flatten().is_sorted()).then_some(out)
    }

    /// The words of a drawn part that stand in the Markdown.
    pub(super) fn drawn_words(&mut self, f: &Fragment, printed: &str) -> Option<Authored> {
        let places = self.written(f, printed)?;
        let offset = places.first().copied().flatten()?;
        if places.last().copied().flatten()? + 1 - offset != places.len() {
            return None;
        }
        let chapter = f.block.chapter + self.chapter_base;
        let block = format!("c{chapter}:w{offset}");
        Some(Authored { text: Text::plain(printed, 0), prefix: 0, offset, chapter, block, role: "body".into() })
    }
}
