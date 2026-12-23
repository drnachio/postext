//! Notes first seen in a box are pending until the flow resumes.
//! Price each set against the space *after* the chosen cuts. A foot
//! that would move an already placed child waits for the next text.
use super::{BTreeMap, Citation, Content, Frame, Item, Pagination, Slice, Trace};
use crate::{Result, runtime::Job};

pub(super) struct Settings<'a> {
    pub prior: &'a super::Space,
    pub capacity: f64,
    pub head: f64,
    pub columns: u32,
    pub spread: bool,
}

#[derive(Clone, Copy, Default)]
struct Load {
    depth: f64,
    count: usize,
}

impl Load {
    fn add(&mut self, item: &Item, head: f64) {
        self.depth += if self.count == 0 { head } else { item.style.after.max(0.) };
        self.depth += item.height() * item.lines() as f64;
        self.count += 1;
    }
}

fn slot(s: &Slice) -> Frame {
    (s.page as u32, s.column as u32)
}

impl Settings<'_> {
    fn advance(&self, (page, column): Frame) -> Frame {
        if self.spread || column + 1 == self.columns { (page + 1, 0) } else { (page, column + 1) }
    }

    pub(super) fn routes(
        &self,
        notes: &[Citation],
        items: &[Item],
        flow: &Pagination,
        trace: &Trace,
        reservations: &mut super::Reservations,
        job: &Job<'_>,
    ) -> Result<BTreeMap<usize, Frame>> {
        let slices = &flow.slices;
        let inset = |s: &Slice| matches!(items[s.item].content, Content::Inset(_));
        let terminal = slices.last().filter(|s| inset(s));
        let mut queued = BTreeMap::<usize, Vec<usize>>::new();
        let mut reserved = BTreeMap::<Frame, Load>::new();
        for n in notes {
            job.cancel.check()?;
            let at = trace.first(n)?;
            let mut index = if let super::Site::Inset(i) = at.site { Some(i) } else { None };
            // Keep any earlier deferred calls ahead of a final box on
            // the opening page of a spread, even on a note-only leaf.
            if self.spread && at.frame.0 % 2 == 1 && terminal.is_some_and(|s| slot(s).0 == at.frame.0) {
                index = Some(slices.len() - 1);
            }
            if let Some(i) = index {
                queued.entry(i).or_default().push(n.item);
            } else {
                reserved.entry(at.frame).or_default().add(&items[n.item], self.head);
            }
        }

        let mut destinations = BTreeMap::new();
        while let Some((&start, _)) = queued.first_key_value() {
            job.cancel.check()?;
            let mut index = start;
            let mut groups = BTreeMap::<Frame, (f64, Vec<usize>)>::new();
            while index < slices.len() && inset(&slices[index]) {
                if index.is_multiple_of(512) {
                    job.cancel.check()?;
                }
                let s = &slices[index];
                let key = slot(s);
                if let Some(ids) = queued.remove(&index) {
                    groups.entry(key).or_default().1.extend(ids);
                }
                if let Some(group) = groups.get_mut(&key) {
                    group.0 = s.y + s.depth;
                }
                index += 1;
            }
            let last = &slices[index - 1];
            let end = slot(last);
            let resume = slices.get(index).map(slot);
            let mut pending = Vec::new();
            // The first caller can stay on an earlier frame if the
            // entire set fits. Otherwise carry it through the inset,
            // without charging any of the intervening pieces.
            for (key, (bottom, ids)) in groups {
                if !self.spread
                    && (key != end || resume.is_some_and(|next| next > key))
                    && self.fits(key, bottom, &ids, items, &reserved)
                {
                    for id in ids {
                        destinations.insert(id, key);
                    }
                } else {
                    pending.extend(ids);
                }
            }
            if pending.is_empty() {
                continue;
            }
            let free = self.fits(end, last.y + last.depth, &pending, items, &reserved);
            let target = if let Some(next) = resume.filter(|&next| next > end) {
                next
            } else if free {
                end
            } else {
                // The paragraph that would receive the set must travel
                // with it. Pin the already chosen cut, including its
                // final grid step, before solving the next pass.
                if resume == Some(end) {
                    let top = self.prior.slot(end.0, end.1).head;
                    let stop = (last.y + last.depth - top).max(0.);
                    reservations.cap(end, stop);
                }
                self.advance(end)
            };
            // A second inset below the receiving paragraph shares its
            // foot. Include the first set when pricing that later cut.
            let load = reserved.entry(target).or_default();
            for id in pending {
                load.add(&items[id], self.head);
                destinations.insert(id, target);
            }
        }
        Ok(destinations)
    }

    fn fits(&self, key: Frame, bottom: f64, ids: &[usize], items: &[Item], reserved: &BTreeMap<Frame, Load>) -> bool {
        let mut load = reserved.get(&key).copied().unwrap_or_default();
        for &id in ids {
            load.add(&items[id], self.head);
        }
        bottom + load.depth <= self.capacity + 0.01
    }
}
