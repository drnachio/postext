//! The pages that a run of pages leaves empty at its ends.
use super::super::{Content, Control, Padding, PageBreak, Pagination, Settled};
use crate::Styles;
use std::sync::Arc;

impl Settled {
    /// The pages that a manual break leaves blank for its parity, on the
    /// sheets of the text before it. The page it lands on has those of this
    /// run, even when a heading then leaves it blank too.
    pub(in crate::layout::flow) fn lead_blanks(&mut self, styles: Arc<Styles>) -> Option<Self> {
        let first = self.items.iter().find_map(|item| match item.content {
            Content::Control(Control::Break { target, force, .. }) => Some((target, force)),
            _ => None,
        });
        let (target, force) = first?;
        let start = self.pages.start;
        let mut end = start + usize::from(force);
        let recto = (end + styles.page.before).is_multiple_of(2);
        end += usize::from(target == PageBreak::Odd && !recto || target == PageBreak::Even && recto);
        let mut placed = Pagination::default();
        while let Some(blank) = self.placed.blanks.first_mut().filter(|b| b.pages.start < end) {
            let pages = blank.pages.start..blank.pages.end.min(end);
            placed.blanks.push(Padding { pages: pages.clone(), reason: blank.reason });
            blank.pages.start = pages.end;
            if blank.pages.is_empty() {
                self.placed.blanks.remove(0);
            }
        }
        self.pages.start = placed.blanks.last()?.pages.end;
        Some(Self { styles, items: vec![], placed, pages: start..self.pages.start, terminal: None })
    }
}

impl Pagination {
    /// The last page before `end` with something on it.
    pub(in crate::layout::flow) fn last_page(&self, end: usize) -> Option<usize> {
        let slices = self.slices.iter().map(|s| s.page).filter(|p| *p < end).max();
        slices.max(self.fixed.range(..end).next_back().map(|(p, _)| *p))
    }

    /// Leave a last page with nothing on it to the run that follows.
    pub(in crate::layout::flow) fn yield_blank(&mut self, pages: &mut std::ops::Range<usize>) {
        let part = self.parts.last_key_value().map(|(p, _)| *p);
        if let Some(last) = self.last_page(usize::MAX).max(part).filter(|last| last + 1 < pages.end) {
            self.keep_before(last + 1);
            pages.end = last + 1;
        }
    }

    /// Give up the pages from `end` on.
    pub(in crate::layout::flow) fn keep_before(&mut self, end: usize) {
        self.slices.retain(|s| s.page < end);
        self.blanks.retain(|b| b.pages.start < end);
        if let Some(last) = self.blanks.last_mut() {
            last.pages.end = last.pages.end.min(end);
        }
        self.numbers.split_off(&end);
        self.fixed.split_off(&end);
        self.parts.split_off(&end);
        self.requested_pages = self.requested_pages.min(end);
    }
}
