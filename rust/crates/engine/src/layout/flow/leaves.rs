//! What each page gets from its paper, once every page has its place: the
//! cuts of its leaf and its stock.
use super::{Content, Control, Settled};
use crate::{
    BlockId, Page,
    layout::{
        Plan,
        leaves::{Dice, Die, Punch, templates},
    },
    vdt::{DieCut, Paper},
};
use std::sync::Arc;

/// By page, from the first one on. Empty for a book of plain pages.
#[derive(Default)]
pub(super) struct Leaves {
    cuts: Vec<Option<Arc<DieCut>>>,
    papers: Vec<Option<Arc<Paper>>>,
    /// The templates of the book can cut, so that a page is not finished
    /// until the other side of its leaf is.
    pub waits: bool,
    /// The holes of the templates, with the page of each.
    lifted: Vec<(usize, Arc<Die>)>,
    /// Pages of the book before the first one.
    before: usize,
    /// The most leaves that one of them goes through.
    reach: usize,
}

/// Whether a page can only be finished with those around it.
pub(super) fn waits(plan: &Plan<'_>) -> bool {
    plan.styles.settings["dieCuts"].is_object() || !plan.outline.fences.is_empty() || templates(plan.styles)
}

/// The block that tells which run a page belongs to.
fn openers(runs: &[Settled], count: usize) -> Vec<Option<BlockId>> {
    let mut found = vec![None; count];
    for run in runs {
        let mut floats = std::collections::BTreeMap::new();
        for s in &run.placed.slices {
            let id = run.items[s.item].id;
            if s.floating {
                floats.entry(s.page).or_insert(id);
            } else {
                found[s.page].get_or_insert(id);
            }
        }
        for (&page, &(item, n)) in &run.placed.fixed {
            let id = match &run.items[item].content {
                Content::Control(Control::Sheets(set)) => set.pages[n].fragments.first().map(|f| f.block),
                _ => Some(run.items[item].id),
            };
            found[page] = id;
        }
        for (&page, (id, _)) in &run.placed.parts {
            found[page].get_or_insert(*id);
        }
        for (page, id) in floats {
            found[page].get_or_insert(id);
        }
    }
    found
}

/// A page without a block of its own belongs to a run when the pages before
/// and after it do.
fn runs<T: Clone>(
    openers: &[Option<BlockId>],
    of: impl Fn(BlockId) -> Option<T>,
    same: impl Fn(&T, &T) -> bool,
) -> Vec<Option<T>> {
    let own: Vec<_> = openers.iter().map(|id| id.map(&of)).collect();
    let mut after = vec![None; own.len()];
    let mut next = None;
    for (i, value) in own.iter().enumerate().rev() {
        after[i] = next.clone();
        if let Some(value) = value {
            next = value.clone();
        }
    }
    let mut before = None;
    own.into_iter()
        .zip(after)
        .map(|(own, after)| {
            if let Some(own) = own {
                before.clone_from(&own);
                return own;
            }
            before.clone().zip(after).filter(|(a, b)| same(a, b)).map(|(a, _)| a)
        })
        .collect()
}

impl Leaves {
    pub fn read(plan: &Plan<'_>, settled: &[Settled], count: usize) -> Self {
        if !waits(plan) {
            return Self::default();
        }
        let waits = templates(plan.styles);
        let fences = &plan.outline.fences;
        let dice = Dice::read(plan.styles);
        let openers = if fences.is_empty() { vec![] } else { openers(settled, count) };
        let papers = runs(&openers, |id| fences.paper(id).cloned(), Arc::ptr_eq);
        let Some(dice) = dice else {
            return Self { before: plan.styles.page.before, papers, waits, ..Self::default() };
        };
        let die = |id| fences.die(id).and_then(|name| dice.find(name)).cloned();
        let placed: Vec<(usize, Arc<Die>)> =
            runs(&openers, die, Arc::ptr_eq).into_iter().enumerate().filter_map(|(n, die)| Some((n, die?))).collect();
        // Counted from the front of the whole book.
        let before = plan.styles.page.before;
        let cuts = (before..before + count)
            .map(|page| {
                let from = placed.partition_point(|(at, _)| (at + before) / 2 + dice.reach() <= page / 2);
                let to = placed.partition_point(|(at, _)| (at + before) / 2 <= page / 2);
                let punch: Punch = dice.holes(
                    page,
                    before + count,
                    placed[from..to].iter().map(|(at, die)| (at + before, die.clone())),
                );
                punch.finish(dice.outline(page))
            })
            .collect();
        Self { before, cuts, papers, waits, ..Self::default() }
    }

    /// Keep the holes that the template of a page cuts.
    pub fn lift(&mut self, page: usize, cuts: impl Iterator<Item = Arc<Die>>) {
        for die in cuts {
            self.reach = self.reach.max(die.leaves);
            self.lifted.push((page + self.before, die));
        }
    }

    /// Add to a page the holes of the templates, once both sides of its
    /// leaf are known.
    pub fn finish(&self, page: &mut Page) {
        let index = page.index + self.before;
        let from = self.lifted.partition_point(|(at, _)| at / 2 + self.reach <= index / 2);
        let near = &self.lifted[from..];
        if near.is_empty() {
            return;
        }
        let mut punch = Punch::resume(index, page.bounds.width, page.die_cut.as_deref());
        near.iter().for_each(|(at, die)| punch.cut(*at, die));
        let outline = page.die_cut.as_ref().and_then(|c| c.outline.clone());
        page.die_cut = punch.finish(outline);
    }

    pub fn stamp(&self, page: &mut Page) {
        page.die_cut = self.cuts.get(page.index).cloned().flatten();
        page.paper = self.papers.get(page.index).cloned().flatten();
    }
}
