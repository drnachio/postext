//! Figures side by side at the foot of the columns (`layout.footFloatRow`),
//! and pictures cropped to stay with the line that names them.
use super::{Content, Item, LEAST_TEXT, Live, Seat, Seats, Shown, Slot, Waiting, pads};
use crate::vdt::LineRole;
use std::{borrow::Cow, sync::Arc};

/// Parts of what a picture can lose, from the least.
const SHARES: [f64; 4] = [0.25, 0.5, 0.75, 1.];

fn cropped(item: &Item, delta: f64, row: bool) -> Option<Arc<Item>> {
    let (d, _) = pads::figure(item)?;
    let d = d.picture_fit.as_ref()?.cropped(d, delta, row)?;
    Some(Arc::new(Item { content: Content::Display(d), ..item.clone() }))
}

impl Live {
    /// An object stands at the foot of the column.
    pub(super) fn footed(&self, column: usize) -> bool {
        self.sheet.feet.get(column).is_some_and(|f| !f.is_empty())
    }

    /// Order the places so that the foot of a later column comes before
    /// another object over the one at the foot of this column.
    pub(super) fn row_first(&self, slots: &mut [Slot], at: usize) {
        if self.footed(at) {
            slots.sort_by_key(|s| s.whole || s.top || s.from <= at || self.footed(s.from));
        }
    }

    /// The only figure at the foot of the column before a place, which a
    /// new one there stands level with: its column and its slice.
    fn leader<'b>(&'b self, seats: &Seats<'b>, slot: Slot) -> Option<(usize, usize, &'b Item)> {
        if !seats.row || slot.top || slot.whole || slot.to - slot.from != 1 || self.footed(slot.from) {
            return None;
        }
        let column = slot.from.checked_sub(1)?;
        let &[(entry, placed, true)] = self.sheet.feet.get(column)?.as_slice() else { return None };
        let item = self.sheet.shown(seats, entry, placed);
        pads::figure(item).map(|_| (column, placed, item))
    }

    /// The picture cropped toward the depth of the one it stands beside.
    pub(super) fn row_crop(&self, seats: &Seats<'_>, item: &Item, slot: Slot) -> Option<Arc<Item>> {
        let (_, _, leader) = self.leader(seats, slot)?;
        let delta = pads::figure(leader)?.1.height - pads::figure(item)?.1.height;
        cropped(item, delta, true)
    }

    /// Where a figure at the foot goes for its words to start level with
    /// those beside it. It rises, or the other does, in the room that its
    /// column has. The second value tells whether they stand in a row.
    pub(super) fn level(&mut self, seats: &Seats<'_>, slot: Slot, item: &Item, y: f64) -> (f64, bool) {
        let words = |item: &Item| {
            let (d, body) = pads::figure(item)?;
            let first = d.lines.iter().find(|l| l.role == LineRole::Caption)?;
            (first.bounds.y > body.y).then_some(first.bounds.y)
        };
        let Some((column, placed, leader)) = self.leader(seats, slot) else { return (y, false) };
        let (Some(own), Some(other)) = (words(item), words(leader)) else { return (y, false) };
        let page = self.sheet.page.unwrap_or(0);
        let target = self.sheet.space.placed[placed].y + other - own;
        let rise = |live: &mut Self, c: usize, by: f64| {
            let foot = live.sheet.columns[c].foot + by;
            live.sheet.end_at(page, c, foot);
        };
        if target < y - 0.01 {
            if self.free(seats, slot.from) < y - target {
                return (y, false);
            }
            rise(self, slot.from, y - target);
            return (target, true);
        }
        if target > y + 0.01 {
            let by = target - y;
            if self.sheet.cut.is_some() || self.free(seats, column) < by + LEAST_TEXT * seats.grid {
                return (y, false);
            }
            self.sheet.space.placed[placed].y -= by;
            rise(self, column, by);
        }
        // Nothing goes under either of them any more.
        self.sheet.stacks.retain(|k| !(k.from..k.to).contains(&column));
        (y, true)
    }

    /// The least crop that keeps a picture on the page that names it.
    pub(super) fn pulled(
        &self,
        seats: &Seats<'_>,
        w: &Waiting,
        slot: Slot,
        item: &Item,
        over_box: bool,
    ) -> Option<(Shown, Seat)> {
        if !seats.levers.crops.contains(&seats.queue[w.entry].item) || Some(w.page) != self.sheet.page {
            return None;
        }
        let shrink = pads::figure(item)?.0.picture_fit.as_ref()?.slack(pads::figure(item)?.0)?;
        SHARES.iter().find_map(|share| {
            let item = cropped(item, -shrink * share, false)?;
            let seat = self.seat_in(seats, &item, slot, over_box);
            self.fits(seats, &item, slot, &seat, over_box).then_some((Shown::Smaller(item), seat))
        })
    }

    /// Keep what the page that names a figure lacked to hold it.
    pub(super) fn missed(&mut self, seats: &Seats<'_>, w: &Waiting, slots: &[Slot], over_box: bool) {
        let entry = &seats.queue[w.entry];
        if !seats.pull || Some(w.page) != self.sheet.page || entry.ask.pin.is_some() || w.rest.is_some() {
            return;
        }
        let lacks = |slot: &Slot| {
            let item: Cow<'_, Item> = w.at(seats, *slot, self.sheet.page);
            pads::figure(&item)?;
            let free = (slot.from..slot.to).map(|c| self.free(seats, c)).fold(f64::INFINITY, f64::min);
            Some((self.seat_in(seats, &item, *slot, over_box).need - free).max(1.))
        };
        if let Some(px) = slots.iter().filter_map(lacks).reduce(f64::min) {
            let known = self.sheet.space.short.entry(entry.item).or_insert((w.page, px));
            known.1 = known.1.min(px);
        }
    }
}
