//! Floats at the head of the page that names them. They are known from the
//! placement before, and take their room when the page opens.
use super::{Hold, LEAST_TEXT, Live, Seats, Shown, Slot, Waiting};

impl Live {
    /// Set the floats that head the open page. `across` takes only those
    /// as wide as the page, before the others.
    pub(super) fn head(&mut self, seats: &Seats<'_>, hold: Hold, across: bool) {
        if self.spared() {
            return;
        }
        let page = self.sheet.page.unwrap_or(0);
        for &(_, entry, column) in seats.heads_of(page) {
            let s = &self.sheet;
            let queued = s.waiting.iter().position(|w| w.entry == entry);
            // It has a place already, or its citation came before.
            let gone = queued.map_or(entry < s.asked, |at| s.waiting[at].free);
            if gone || s.headed.contains(&entry) || !self.follows(seats, entry) {
                continue;
            }
            let item = seats.object(entry);
            let (n, whole) = seats.across(item);
            if across && !whole {
                continue;
            }
            let from = if whole { 0 } else { column.min(seats.columns - n) };
            let slot = Slot { from, to: from + n, top: true, whole };
            let s = &self.sheet;
            if whole && s.columns.iter().any(|c| (c.head - s.columns[0].head).abs() > 0.5) {
                continue;
            }
            let w = Waiting { entry, rest: None, free: true, page, passed: (0, u32::MAX), pin: None };
            let seat = self.seat_in(seats, &w.at(seats, slot, Some(page)), slot, false);
            let fits = (slot.from..slot.to).all(|c| {
                s.columns[c].head + seat.need <= seats.share * seats.height + 0.01
                    && seat.need <= self.free(seats, c) - LEAST_TEXT * seats.grid + 0.01
            });
            let held = |depth: f64| slot.has(0) && self.free(seats, 0) - seat.need < depth - super::FIT_EPS;
            if !fits || hold.is_some_and(held) {
                continue;
            }
            self.seat(seats, &w, slot, seat, Shown::Whole);
            self.sheet.headed.push(entry);
            self.sheet.space.headed.insert(seats.queue[entry].item);
            if let Some(at) = queued {
                self.sheet.waiting.remove(at);
            }
        }
    }

    /// Every earlier float of the same numbers has its place.
    fn follows(&self, seats: &Seats<'_>, entry: usize) -> bool {
        let s = &self.sheet;
        let kind = &seats.queue[entry].kind;
        let waits = |e: usize| e < entry && seats.queue[e].kind == *kind;
        !s.waiting.iter().any(|w| waits(w.entry)) && !(s.asked..entry).any(|e| waits(e) && !s.headed.contains(&e))
    }
}
