//! What holds no text of its own, at another width. The lines of a paragraph
//! come from its shaped text. A box, a picture or a table is made again from
//! the manuscript, with the styles that the page had in its place.
use super::{Content, Item, Prepared, Trials, fit::Cursor};
use crate::{
    BlockId, BlockKind, Result,
    layout::{measure, scopes::Local},
    runtime::Job,
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};

/// The state of the manuscript where a page opens.
#[derive(Clone)]
pub(in crate::layout) struct Opening {
    pub local: Local,
    /// The next number of what an exercise makes.
    pub ordinal: usize,
}

/// The page to go through again, and what is asked of it.
pub(in crate::layout) struct Again<'a> {
    pub page: &'a Prepared,
    pub opening: &'a Opening,
    wanted: BTreeSet<usize>,
    /// The pictures that an earlier page did not place.
    placed: BTreeSet<Arc<str>>,
}

impl Again<'_> {
    pub fn chapter(&self) -> usize {
        self.page.chapter
    }
    pub fn start(&self) -> usize {
        self.page.source.blocks.start + 1
    }
    /// A copy of the page that the text goes into.
    pub fn sheet(&self) -> Prepared {
        self.page.again(self.page.plan.template.clone(), self.page.formats.clone())
    }
    pub fn places(&self, key: &str) -> bool {
        self.placed.contains(key)
    }
    /// Passages give their style to what they hold.
    pub fn skips(&self, index: usize, kind: &BlockKind) -> bool {
        let passage = matches!(kind, BlockKind::Begin(name) | BlockKind::End(name)
            if !crate::layout::inset::boxed(name) && !matches!(name.as_ref(), "columns" | "part"));
        !passage && !self.wanted.contains(&index)
    }
}

/// Text takes another width by itself.
pub(super) fn supple(item: &Item) -> bool {
    matches!(item.content, Content::Text { .. } | Content::Control(_) | Content::HeadingAnchor(_))
}

fn placed(item: &Item, out: &mut BTreeSet<Arc<str>>) {
    match &item.content {
        Content::Display(_) => out.extend(item.anchor.clone()),
        Content::Inset(frame) => frame.items().for_each(|child| placed(child, out)),
        _ => (),
    }
}

impl Trials<'_, '_> {
    /// Whether everything from here on can take another width.
    pub(super) fn pliable(&self, items: &[Item]) -> bool {
        let own = |id: BlockId| {
            self.sheet.as_ref().is_some_and(|p| p.chapter == id.chapter && p.source.blocks.contains(&id.index))
        };
        items.iter().all(|item| supple(item) || own(item.id))
    }

    /// Whether a story has text to set smaller. A picture alone has none.
    pub(super) fn shrinks(&self, items: &[Item]) -> bool {
        let mut words = items.iter().filter(|item| !matches!(item.content, Content::Display(_)));
        words.next().is_some() && self.pliable(items)
    }

    /// Make again what is not text from the cursor on. Says whether all of it
    /// was found.
    pub(super) fn remake(&mut self, items: &mut [Item], at: Cursor, width: f64, job: &Job<'_>) -> Result<bool> {
        let from = at.item + usize::from(at.line > 0);
        let Some(items) = items.get_mut(from..).filter(|items| !items.iter().all(supple)) else { return Ok(true) };
        if !self.pliable(items) {
            return Ok(false);
        }
        let Some(mut page) = self.sheet.take() else { return Ok(false) };
        for format in &mut page.formats {
            format.measure = width;
        }
        let made = self.make(&page, items, job);
        self.sheet = Some(page);
        let Some(made) = made? else { return Ok(false) };
        let mut found = BTreeMap::<BlockId, VecDeque<Content>>::new();
        for item in made.into_iter().filter(|item| !supple(item)) {
            found.entry(item.id).or_default().push_back(item.content);
        }
        let old = || items.iter().filter(|item| !supple(item));
        let mut counts = BTreeMap::<BlockId, usize>::new();
        old().for_each(|item| *counts.entry(item.id).or_default() += 1);
        if counts.iter().any(|(id, n)| found.get(id).is_none_or(|list| list.len() != *n)) {
            return Ok(false);
        }
        for item in items.iter_mut().filter(|item| !supple(item)) {
            if let Some(content) = found.get_mut(&item.id).and_then(VecDeque::pop_front) {
                item.content = content;
            }
        }
        Ok(true)
    }

    fn make(&mut self, page: &Prepared, items: &[Item], job: &Job<'_>) -> Result<Option<Vec<Item>>> {
        let Some(opening) = page.opening.as_ref() else { return Ok(None) };
        let (mut wanted, mut keys) = (BTreeSet::new(), BTreeSet::new());
        for item in items.iter().filter(|item| !supple(item)) {
            wanted.insert(item.id.index);
            placed(item, &mut keys);
        }
        let again = Again { page, opening, wanted, placed: keys };
        // The page keeps its measures of full size. A trial leaves no trace.
        let blocks = &page.source.blocks;
        let range = blocks.start..blocks.end.min(self.work.measured[page.chapter].len());
        let kept = self.work.measured[page.chapter][range.clone()].to_vec();
        let ends = (self.work.media.len(), self.work.callout_overflows.len());
        let mut quiet = |_: crate::runtime::Progress<'_>| ();
        let mut job = Job { cancel: job.cancel, report: &mut quiet, pass: job.pass };
        let made = measure::again(self.plan, self.worker, self.stats, self.work, &mut job, &again);
        self.work.measured[page.chapter][range].clone_from_slice(&kept);
        self.work.media.truncate(ends.0);
        self.work.callout_overflows.truncate(ends.1);
        made.map(Some)
    }
}
