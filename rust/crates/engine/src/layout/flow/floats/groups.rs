//! A spanning item starts a new group at a common depth. Head pictures
//! consume room only in their group. Feet constrain subsequent groups,
//! with each placement contributing to the balance of its own group.
use super::super::FIT_EPS;
use super::{
    Band, Content, FloatPosition, FlowFrame, FlowRunConfig, Geometry, Item, Pending, Reservations, Slice, Space,
    Trailing,
};
use std::borrow::Cow;

#[derive(Clone, Copy)]
pub(in crate::layout::flow) struct Group<'a> {
    space: &'a Space,
    lower: Option<(u32, usize)>,
    trailing: Option<Trailing>,
}

impl Space {
    pub fn group(&self, page: u32, band: usize) -> Group<'_> {
        Group { space: self, lower: (band > 0).then_some((page, band)), trailing: None }
    }
}

impl Group<'_> {
    pub fn ending(mut self, page: u32, end: usize) -> Self {
        self.trailing = self.space.trailing.get(&(page, end)).copied();
        self
    }
    pub fn keeps_slot(&self, column: u32, columns: u32) -> bool {
        self.trailing.is_none_or(|t| column + u32::from(t.head > 0.) + t.columns <= columns)
    }
    pub fn has_slot(&self) -> bool {
        self.trailing.is_some()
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
        if let Some(t) = self.trailing
            && t.page == page
            && (t.start..t.start + t.columns).contains(&column)
        {
            // The late picture can only head a column after the final
            // line. It cannot consume space before that line is placed.
            b.head = (b.head - t.head).max(0.);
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
    pub fn allows_inset(&self, page: u32, columns: u32, item: usize) -> bool {
        self.space.notes.terminal == Some((page, item)) || self.occupancy(page, columns).extra == 0.
    }
    // A previous caller may shorten just one column. A shared cut
    // above every reservation still has the same physical origin and
    // the same room in each column. Respect earlier caller limits too.
    pub fn fits_above(&self, page: u32, cfg: FlowRunConfig, depth: f64) -> bool {
        !self.has_slot()
            && (0..cfg.cols_per_page).all(|c| {
                let b = self.slot(page, c, false);
                b.head == 0.
                    && depth <= cfg.col_height - b.foot + FIT_EPS
                    && self.space.notes.limits.get(&(page, c)).is_none_or(|&h| depth <= h + FIT_EPS)
            })
    }
    // A direct note occupies its own frame's foot. The trial already
    // limits that column to the room above the note. Other columns
    // can still reach a common cut below that physical limit.
    pub fn closing_occupancy(&self, page: u32, columns: u32) -> Reservations {
        let mut r = self.occupancy(page, columns);
        if r.foot > 0.
            && !self.has_slot()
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
    // A spanning block must fit across every column. A previous spanning
    // opener reduces capacity on just its page, never on following pages.
    pub fn limits(&self, page: u32, top: f64, cfg: FlowRunConfig, wide: bool) -> Cow<'_, [FlowFrame]> {
        if top == 0. && self.lower.is_none() && self.trailing.is_none() && (!wide || self.space.frames.is_empty()) {
            return Cow::Borrowed(&self.space.frames);
        }
        let mut frames = Vec::with_capacity(self.space.frames.len() + cfg.cols_per_page as usize);
        for f in &self.space.frames {
            if f.page == page {
                continue;
            }
            if wide {
                if frames.last().is_some_and(|p: &FlowFrame| p.page == f.page) {
                    continue;
                }
                let band = self.space.shared(f.page);
                frames.push(FlowFrame {
                    page: f.page,
                    column: 0,
                    height: (cfg.col_height - band.head - band.foot).max(0.),
                });
            } else {
                frames.push(*f);
            }
        }
        for column in 0..if wide { 1 } else { cfg.cols_per_page } {
            let band = self.slot(page, column, wide);
            frames.push(FlowFrame { page, column, height: (cfg.col_height - band.head - band.foot - top).max(0.) });
        }
        frames.sort_unstable_by_key(|f| (f.page, f.column));
        Cow::Owned(frames)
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
        Reservations {
            extra: (total - shared * f64::from(columns)).max(0.),
            foot,
            ..self.heads.get(&(page, group)).copied().unwrap_or_default()
        }
    }
}

// Separators are sparse and arrive in source order. The same index
// locates the release band during a trial and its owner after acceptance.
#[derive(Default)]
pub(super) struct Starts(Vec<Start>);

struct Start {
    page: usize,
    item: usize,
    band: usize,
    y: f64,
}

impl Starts {
    pub(super) fn record(&mut self, plan: &Geometry<'_>, item: &Item, slice: &Slice) {
        let grid = plan.styles.body.text.leading;
        let bottom = slice.y + slice.depth;
        let y = if matches!(item.content, Content::Designed(_)) {
            ((bottom - 0.01) / grid).ceil() * grid
        } else {
            bottom + super::super::embed_gap(plan, item)
        };
        let band = self.0.last().filter(|s| s.page == slice.page).map_or(1, |s| s.band + 1);
        self.0.push(Start { page: slice.page, item: slice.item, band, y });
    }

    pub(super) fn after(&self, anchor: &Slice) -> (usize, f64) {
        let at = self.0.partition_point(|s| s.item <= anchor.item);
        self.0[..at].last().filter(|s| s.page == anchor.page).map_or((0, 0.), |s| (s.band, s.y))
    }

    pub(super) fn owner(&self, entry: &Pending, anchor: &Slice, picture: &Slice) -> Option<usize> {
        // A late head offered the foot by the chapter barrier belongs
        // to the closing band, even if the request preceded the title.
        if entry.position == FloatPosition::Top
            && (picture.wide || !entry.before)
            && picture.page == anchor.page
            && (picture.wide || picture.column == anchor.column)
        {
            return None;
        }
        let edge = if anchor.page < picture.page { 0 } else { anchor.item + usize::from(!entry.before) };
        let cut = self.0.partition_point(|s| (s.page, s.item) < (picture.page, edge));
        self.0.get(cut).filter(|s| s.page == picture.page).map(|s| s.band - 1)
    }
}
