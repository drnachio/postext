//! The way back to the start of a band.
use super::{super::Pagination, Mark, Row};

impl Pagination {
    pub(super) fn mark(&self, page: usize) -> Mark {
        Mark {
            slices: self.slices.len(),
            blanks: self.blanks.len(),
            blank_end: self.blanks.last().map_or(0, |b| b.pages.end),
            requested: self.requested_pages,
            numbers: self.numbers.range(page..).map(|(k, v)| (*k, *v)).collect(),
        }
    }

    /// Forget what was placed since `mark`, taken where `item` was next.
    pub(super) fn back(&mut self, mark: &Mark, (page, band): (usize, usize), item: usize, row: Row) {
        self.slices.truncate(mark.slices);
        self.fitted.split_off(&item);
        self.callout_excess.split_off(&item);
        let line = match row {
            Row::First => 0,
            Row::Line(n) => n,
            Row::Part(at) => at.row,
        };
        self.streams.split_off(&(item, line));
        self.pieces.split_off(&(item, line));
        self.caps.split_off(&(page, band));
        self.boundaries.split_off(&(page, band));
        self.heading_space.split_off(&(page, band, 0));
        let gaps = self.gaps.split_off(&(page, 0, 0));
        self.gaps.extend(gaps.into_iter().take_while(|(k, _)| k.0 == page).filter(|(k, _)| k.2 < item));
        self.numbers.split_off(&page);
        self.numbers.extend(mark.numbers.iter().map(|(k, v)| (*k, *v)));
        self.blanks.truncate(mark.blanks);
        if let Some(last) = self.blanks.last_mut() {
            last.pages.end = mark.blank_end;
        }
        self.requested_pages = mark.requested;
    }
}
