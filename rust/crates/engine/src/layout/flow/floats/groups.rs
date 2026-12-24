//! What the objects on a page leave to the text of each band. A page-wide
//! item starts a new band at a common depth. Heads belong to their band.
//! Feet hold for every band of the page.
use super::super::FIT_EPS;
use super::{Band, FlowRunConfig, Reservations, Space};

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
    pub fn offset(&self, page: u32, column: u32, wide: bool) -> f64 {
        self.slot(page, column, wide).head
    }
    pub fn available(&self, page: u32, column: u32, wide: bool, depth: f64) -> f64 {
        let b = self.slot(page, column, wide);
        (depth - b.head - b.foot).max(0.)
    }
    // A final inset's own notes were fitted only after that inset.
    // They can stand below a shorter cut even in just one column.
    pub fn allows_inset(&self, page: u32, columns: u32, item: usize, base: &Space) -> bool {
        base.notes.terminal == Some((page, item)) || self.occupancy(page, columns).extra == 0.
    }
    // A previous caller may shorten just one column. A shared cut
    // above every reservation still has the same physical origin and
    // the same room in each column. Respect earlier caller limits too.
    pub fn fits_above(&self, page: u32, cfg: FlowRunConfig, depth: f64, base: &Space) -> bool {
        (0..cfg.cols_per_page).all(|c| {
            let b = self.slot(page, c, false);
            b.head == 0.
                && depth <= cfg.col_height - b.foot + FIT_EPS
                && base.notes.limits.get(&(page, c)).is_none_or(|&h| depth <= h + FIT_EPS)
        })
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
                b.head == 0. && (b.foot == 0. || b.direct_notes)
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
            shared = shared.min(b.foot);
            foot = foot.max(physical.foot);
            total += b.foot + b.head;
        }
        Reservations { extra: (total - shared * f64::from(columns)).max(0.), foot, ..Reservations::default() }
    }
}
