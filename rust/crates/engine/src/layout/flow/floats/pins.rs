//! Boxes fastened to a point of the page. The columns they cover give up
//! the room under them, and only text that comes after them moves.
use super::super::{Geometry, Item, Pagination, Slice};
use super::{Band, Space};
use crate::Rect;
use crate::layout::Content;
use std::collections::{BTreeMap, BTreeSet};

/// Whether an object stands at a point of its page.
pub(super) fn pinned(item: &Item) -> bool {
    matches!(&item.content, Content::Inset(frame) if frame.pin.is_some())
}

/// A box to be fastened, with the text it follows.
pub(super) struct Request<'a> {
    pub item: usize,
    /// The last text before the box. A box that opens a chapter has none.
    pub anchor: Option<&'a Slice>,
    /// Nothing follows the box before the next page break.
    pub closing: bool,
}

#[derive(Clone, Copy)]
enum Cut {
    Foot(f64),
    Head(f64),
}

/// The box on one page: its frame in the axes of the text, and what it
/// takes of each column it covers.
struct Zone {
    frame: Rect,
    cuts: Vec<(u32, Cut)>,
    /// Every column could give the room without moving earlier text.
    free: bool,
}

pub(super) struct Sheets<'a> {
    pub plan: &'a Geometry<'a>,
    pub items: &'a [Item],
    pub flow: &'a Pagination,
    pub regular: usize,
    pub height: f64,
    pub grid: f64,
    previous: &'a Space,
    /// Where the last round had each box.
    stood: BTreeSet<(usize, usize)>,
    /// What is fastened on each page.
    taken: BTreeMap<usize, Vec<Slice>>,
}

impl<'a> Sheets<'a> {
    pub(super) fn new(
        plan: &'a Geometry<'a>,
        items: &'a [Item],
        flow: &'a Pagination,
        previous: &'a Space,
        (regular, height, grid): (usize, f64, f64),
    ) -> Self {
        let stood = previous.placed.iter().filter(|s| pinned(&items[s.item])).map(|s| (s.item, s.page)).collect();
        Self { plan, items, flow, regular, height, grid, previous, stood, taken: BTreeMap::new() }
    }

    /// The flow frames and the text area of a page, in the same axes.
    fn columns(&self, page: u32) -> (Vec<Rect>, Rect) {
        let style = &self.plan.styles.page;
        let axes = style.page_to_flow(style.trim());
        let frames = style.frames(page as usize, self.plan.styles.body.rtl);
        (frames.into_iter().map(|r| axes.bounds(r)).collect(), axes.bounds(style.content_area(page as usize)))
    }

    /// Depth taken in each column by the text before the box.
    fn used(&self, page: u32, request: &Request<'_>, columns: usize) -> Vec<f64> {
        let mut used = vec![0.; columns];
        let Some(last) = request.anchor else { return used };
        let start = self.flow.slices.partition_point(|s| s.page < page as usize);
        let end = self.flow.reach(self.regular, last.item, true).max(start);
        for s in self.flow.slices[start..end].iter().take_while(|s| s.page == page as usize) {
            let bottom = s.y + s.depth;
            for (_, u) in used.iter_mut().enumerate().filter(|&(c, _)| s.wide || c == s.column) {
                *u = f64::max(*u, bottom);
            }
        }
        used
    }

    fn zone(&self, space: &Space, page: u32, request: &Request<'_>) -> Zone {
        let item = &self.items[request.item];
        let Content::Inset(inset) = &item.content else { unreachable!() };
        let pin = inset.pin.as_ref().expect("a fastened box");
        let (columns, content) = self.columns(page);
        let frame = pin.place(&self.plan.styles.page, page as usize, inset.width, item.height());
        let grid = self.grid;
        let top = ((frame.y - item.style.before - content.y + 0.01) / grid).floor() * grid;
        let bottom = ((frame.bottom() + item.style.after - content.y - 0.01) / grid).ceil() * grid;
        let used = self.used(page, request, columns.len());
        let mut cuts = vec![];
        let mut free = true;
        let covered = |r: &Rect| frame.x < r.right() - 0.5 && frame.right() > r.x + 0.5;
        // Columns under a box that closes the text give their last lines
        // to the others, when those have the room.
        let level = self.level(&used, request, |c| covered(&columns[c]), top);
        for (c, column) in columns.iter().enumerate().filter(|(_, r)| covered(r)) {
            let band = space.slot(page, c as u32);
            let (start, end) = (band.head, self.height - band.foot - self.flow.space.slot(page, c as u32).notes);
            if top >= end - 0.5 || bottom <= start + 0.5 {
                continue;
            }
            debug_assert!(column.width > 0.);
            if (top + bottom) / 2. >= start + (end - start) / 2. {
                if top < used[c] - 0.01 && !level {
                    free = false;
                } else {
                    cuts.push((c as u32, Cut::Foot(top)));
                }
            } else if used[c] > 0. {
                free = false;
            } else {
                cuts.push((c as u32, Cut::Head(bottom)));
            }
        }
        let area = Rect { y: frame.y - content.y, ..frame };
        free &= !self.taken.get(&(page as usize)).into_iter().flatten().any(|s| {
            let place = space.pinned.get(&s.item).map(|&(x, width)| (content.x + x, width));
            let (x, width) = place.unwrap_or_else(|| {
                if s.wide {
                    return (content.x, content.width);
                }
                let across = self.items[s.item].floats().map_or(1, |(_, n)| n);
                let last = columns[(s.column + across - 1).min(columns.len() - 1)];
                let first = columns[s.column];
                (first.x.min(last.x), first.right().max(last.right()) - first.x.min(last.x))
            });
            Rect::new(x, s.y, width, s.depth).intersects(area)
        });
        let end = request.anchor.map_or(0, |a| self.flow.reach(self.regular, a.item, true));
        let start = self.flow.slices.partition_point(|s| s.page < page as usize).min(end);
        let own = self.flow.slices[start..end].iter().take_while(|s| s.page == page as usize);
        free &= !own.into_iter().any(|s| s.wide && Rect::new(content.x, s.y, content.width, s.depth).intersects(area));
        Zone { frame: Rect { x: frame.x - content.x, ..area }, cuts, free }
    }

    fn level(&self, used: &[f64], request: &Request<'_>, covered: impl Fn(usize) -> bool, top: f64) -> bool {
        let styles = self.plan.styles;
        if !request.closing || used.len() < 2 || !styles.page.balance {
            return false;
        }
        let under = (0..used.len()).filter(|&c| covered(c)).count();
        let others = used.len() - under;
        let total = used.iter().sum::<f64>();
        let lines = |depth: f64| ((depth - 0.01) / self.grid).ceil() * self.grid;
        lines(total / used.len() as f64) <= top + 0.5
            || others > 0 && top > 0. && lines((total - under as f64 * top) / others as f64) <= self.height + 0.5
    }

    /// Fasten the box on the page of the text it follows, or on the next
    /// one when it would cover what is already set there.
    pub(super) fn fasten(&mut self, space: &mut Space, page: u32, request: &Request<'_>) {
        let previous = self.previous;
        // The room it asked for sent the text it follows to the next page.
        let tried = previous.refused.contains(&(request.item, page.saturating_sub(1)))
            || request.closing && page > 0 && self.stood.contains(&(request.item, page as usize - 1));
        let home = if tried { page - 1 } else { page };
        let refused = tried || previous.refused.contains(&(request.item, page));
        if refused {
            space.refused.insert((request.item, home));
        }
        let mut target = page;
        let mut zone = self.zone(space, page, request);
        if refused || !zone.free {
            if !request.closing && request.anchor.is_some() {
                self.leave(space, page, request);
            }
            target = home + 1;
            while self.flow.fixed.contains_key(&(target as usize)) {
                target += 1;
            }
            zone = self.zone(space, target, &Request { anchor: None, ..*request });
        }
        for &(c, cut) in &zone.cuts {
            let band = space.bands.entry((target, c)).or_default();
            match cut {
                Cut::Foot(y) => {
                    band.direct |= band.foot == 0.;
                    band.foot = band.foot.max(self.height - y);
                }
                Cut::Head(y) => band.head = band.head.max(y),
            }
        }
        let column = zone.cuts.first().map_or(0, |&(c, _)| c as usize);
        let Content::Inset(inset) = &self.items[request.item].content else { unreachable!() };
        space.pinned.insert(request.item, (zone.frame.x, zone.frame.width));
        let slice = Slice {
            item: request.item,
            page: target as usize,
            column,
            lines: 0..inset.rows(),
            y: zone.frame.y,
            depth: zone.frame.height,
            wide: false,
            before: 0.,
            grid_end: false,
            floating: true,
        };
        self.taken.entry(slice.page).or_default().push(slice.clone());
        space.placed.push(slice);
    }

    /// Text after the box goes on where the box is: on the next page.
    fn leave(&self, space: &mut Space, page: u32, request: &Request<'_>) {
        let columns = self.columns(page).0.len();
        let used = self.used(page, request, columns);
        let current = request.anchor.map_or(0, |s| s.column);
        for (c, used) in used.into_iter().enumerate().skip(current) {
            let band: &mut Band = space.bands.entry((page, c as u32)).or_default();
            space.left.insert((page, c as u32), band.foot);
            band.foot = band.foot.max(self.height - used.max(band.head));
        }
    }
}
