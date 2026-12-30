//! What the objects on a page leave to the text of each band. A page-wide
//! item starts a new band at a common depth. Heads belong to their band.
//! Feet hold for every band of the page.
use super::{Band, Reservations, Space};

#[derive(Clone, Copy)]
pub(in crate::layout::flow) struct Group<'a> {
    space: &'a Space,
    lower: Option<(u32, usize)>,
}

impl Space {
    pub fn group(&self, page: u32, band: usize) -> Group<'_> {
        Group { space: self, lower: (band > 0).then_some((page, band)) }
    }
}

impl Group<'_> {
    pub(super) fn band(&self, page: u32, column: u32) -> Band {
        self.slot(page, column, false)
    }
    fn slot(&self, page: u32, column: u32, wide: bool) -> Band {
        let mut b = if wide { self.space.shared(page) } else { self.space.slot(page, column) };
        if let Some((_, band)) = self.lower.filter(|&(p, _)| p == page) {
            b.head = if wide {
                self.space.local.range((page, band, 0)..=(page, band, u32::MAX)).map(|(_, b)| b.head).fold(0., f64::max)
            } else {
                self.space.local.get(&(page, band, column)).map_or(0., |b| b.head)
            };
        }
        b
    }
    pub fn top(&self, page: u32, column: u32) -> f64 {
        self.slot(page, column, false).head
    }
    pub fn foot(&self, page: u32, column: u32) -> f64 {
        self.slot(page, column, false).foot
    }
    /// The part of the foot that notes take.
    pub fn notes(&self, page: u32, column: u32) -> f64 {
        self.slot(page, column, false).notes
    }
    pub fn offset(&self, page: u32, column: u32, wide: bool) -> f64 {
        self.slot(page, column, wide).head
    }
    pub fn available(&self, page: u32, column: u32, wide: bool, depth: f64) -> f64 {
        let b = self.slot(page, column, wide);
        (depth - b.head - b.foot).max(0.)
    }
    /// The depth of a column down to a cut. The cut counts from the head of
    /// the page, and the depth from under the objects there.
    pub fn above(&self, cut: Option<f64>, depth: f64, page: u32, column: u32) -> f64 {
        cut.map_or(depth, |cut| depth.min((cut - self.top(page, column)).max(0.)))
    }
    // A direct note occupies its own frame's foot. The trial already
    // limits that column to the room above the note. Other columns
    // can still reach a common cut below that physical limit.
    pub fn closing_occupancy(&self, page: u32, columns: u32) -> Reservations {
        let mut r = self.occupancy(page, columns);
        if r.foot > 0.
            && self.lower.is_none()
            && (0..columns).all(|c| {
                let b = self.space.slot(page, c);
                b.head == 0. && (b.foot == 0. || b.direct)
            })
        {
            r.extra = 0.;
            r.foot = 0.;
        }
        r
    }
    pub fn occupancy(&self, page: u32, columns: u32) -> Reservations {
        let group = self.lower.filter(|&(p, _)| p == page).map_or(0, |(_, band)| band);
        self.space.occupancy(page, group, columns)
    }
}
impl Space {
    fn occupancy(&self, page: u32, group: usize, columns: u32) -> Reservations {
        if self.bands.is_empty() && self.local.is_empty() {
            return Reservations::default();
        }
        let mut shared = f64::INFINITY;
        let mut foot = 0_f64;
        let mut total = 0.;
        for c in 0..columns {
            let physical = self.slot(page, c);
            let b = self
                .local
                .get(&(page, group, c))
                .copied()
                .unwrap_or_else(|| if group == 0 { physical } else { Band::default() });
            // Notes stand under the cut, in their own column.
            let own = b.foot - b.notes;
            shared = shared.min(own);
            foot = foot.max(physical.foot - physical.notes);
            total += own + b.head;
        }
        Reservations { extra: (total - shared * f64::from(columns)).max(0.), foot, ..Reservations::default() }
    }
}
