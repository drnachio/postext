//! The chapter that each page of a book belongs to. 1.x sets each chapter as
//! a document of its own, and some fields of a design ask for it.
use super::Settled;
use crate::{Styles, layout::furniture};

/// Whether a design prints the pages of a chapter.
pub(super) fn counted(styles: &Styles) -> bool {
    super::revision::prints(&styles.settings, &["{totalPages"])
}

/// Whether a design prints something that starts again in each chapter.
pub(super) fn matter(styles: &Styles) -> bool {
    counted(styles) || furniture::marks::used(styles)
}

/// The chapters of `count` pages. A blank page goes with the chapter that it
/// makes room for.
pub(super) fn of(runs: &[Settled], count: usize) -> Vec<usize> {
    let mut out = vec![usize::MAX; count];
    let mut note = |page: usize, chapter: usize| {
        if let Some(own) = out.get_mut(page) {
            *own = chapter.min(*own);
        }
    };
    for run in runs {
        for s in &run.placed.slices {
            note(s.page, run.items[s.item].id.chapter);
        }
        for (&page, &(item, _)) in &run.placed.fixed {
            note(page, run.items[item].id.chapter);
        }
        for (&page, (id, _)) in &run.placed.parts {
            note(page, id.chapter);
        }
    }
    let mut next = out.iter().rev().copied().find(|&c| c != usize::MAX).unwrap_or(0);
    for own in out.iter_mut().rev() {
        next = next.min(*own);
        *own = next;
    }
    out
}
