//! Figures across the page that a box as wide finds waiting.
use super::{Content, Item, Live, Seats, whole_sheet};

impl<'a> Seats<'a> {
    /// An object by its number among all the items.
    pub fn item(&self, item: usize) -> &'a Item {
        &self.objects[item - self.regular]
    }
}

impl Live {
    /// The first figure from place `at` of the queue that can stand at the
    /// cut of the open band, with its place.
    pub fn next_across<'a>(&self, seats: &Seats<'a>, at: usize) -> Option<(usize, &'a Item)> {
        if !seats.active || self.sheet.part || self.spared() {
            return None;
        }
        (at..self.sheet.waiting.len()).find_map(|i| {
            let w = &self.sheet.waiting[i];
            let item = seats.object(w.entry);
            let stands = w.free
                && w.rest.is_none()
                && item.style.span
                && seats.banded
                && matches!(item.content, Content::Display(_))
                && !whole_sheet(item)
                && seats.queue[w.entry].ask.pin.is_none()
                && !self.held_back(seats, i);
            stands.then_some((i, item))
        })
    }

    /// Take a figure from the queue. The result is its number among the
    /// items.
    pub fn take_across(&mut self, seats: &Seats<'_>, at: usize) -> usize {
        let w = self.sheet.waiting.remove(at);
        seats.queue[w.entry].item
    }

    /// Where the page ends for something as wide as it.
    pub fn floor_across(&self, seats: &Seats<'_>) -> f64 {
        let deepest = self.sheet.columns.iter().map(|c| c.foot).fold(0., f64::max);
        self.sheet.height.unwrap_or(seats.height) - deepest
    }
}
