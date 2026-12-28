//! A body paragraph that starts a fresh page has no pending margin,
//! heading or widow state. Stop at such a boundary only after placing
//! the successor again and comparing its first fragment in physical space.
use super::{
    FIT_EPS, Geometry, Item, LineRole, Page, PageRole, Pagination, Region, Role, bands::Bands, fragment, placement,
    resume,
};
use crate::{
    BlockId, Error, Fragment, Result, Snapshot,
    layout::Measured,
    runtime::Job,
    vdt::{Influence, Location},
};
use std::sync::Arc;

// Keep a failed speculative layout small even when there is no stable
// successor. The publication driver can reuse the edited measurement.
const PAGE_LIMIT: usize = 8;
const BLOCK_LIMIT: usize = 256;
const LINE_LIMIT: usize = 1024;

struct Window<'a> {
    old: &'a Snapshot,
    id: BlockId,
    measured: &'a Measured,
    first: usize,
    items: Vec<Item>,
}

fn ordinary(old: &Snapshot, index: usize) -> Option<&Page> {
    let page = old.page(index)?;
    if page.role != PageRole::Body
        || page.composed.is_some()
        || page.comic().is_some()
        || page.part_band.is_some()
        || !page.note_areas.is_empty()
        || old.diagnostics.on_page(index)
        || page.columns.is_empty()
        || page.fragments.is_empty()
        || page.columns.iter().any(|c| c.band != 0 || c.spanning || c.bounds != c.flow_bounds)
    {
        return None;
    }
    Some(page)
}

impl Window<'_> {
    fn item(&self, block: BlockId) -> Option<Item> {
        let entry = self.old.entry(block)?;
        let prior = entry.measured.as_deref()?;
        let source = self.old.block(block)?;
        let styles = self.old.styles();
        if entry.influence != Influence::Free
            || self.old.diagnostics.covers(block)
            || !resume::ordinary(styles, prior, source)
        {
            return None;
        }
        let record = if block == self.id { self.measured } else { prior };
        if record.paragraph.lines.len() > LINE_LIMIT || prior.paragraph.lines.len() > LINE_LIMIT {
            return None;
        }
        Some(resume::item(block, record))
    }

    // Visit each source block once, including a paragraph split across
    // columns or pages. The final item is the untouched successor.
    fn admit(&mut self, f: &Fragment, expected: BlockId, row: usize) -> Option<()> {
        if f.block != expected
            || f.role != Role::Paragraph
            || f.object.is_some()
            || f.floating
            || f.parent.is_some()
            || f.anchor.is_some()
            || f.generated.is_some()
            || f.opening.is_some()
            || f.first_line != row
            || f.lines.is_empty()
            || f.lines.iter().any(|l| l.role != LineRole::Body)
        {
            return None;
        }
        let before = self.old.entry(expected)?.measured.as_ref()?;
        let end = row + f.lines.len();
        if f.last != (end == before.paragraph.lines.len())
            || !before
                .paragraph
                .lines
                .get(row..end)?
                .iter()
                .zip(f.lines.iter())
                .all(|(line, placed)| Arc::ptr_eq(line, &placed.line) || *line == placed.line)
        {
            return None;
        }
        if row == 0 {
            if self.items.len() >= BLOCK_LIMIT {
                return None;
            }
            self.items.push(self.item(expected)?);
        }
        Some(())
    }

    fn rebuild(&self, plan: &Geometry<'_>, placement: &Pagination, end: usize) -> Option<Region> {
        let items = &self.items;
        let witness = items.len() - 1;
        let slices = &placement.slices;
        let cut = slices.partition_point(|s| s.item < witness);
        let join = slices.get(cut)?;
        if join.item != witness
            || join.page != end - self.first
            || join.column != 0
            || join.lines.start != 0
            || join.y != 0.
            || !placement.caps.is_empty()
        {
            return None;
        }
        let next = self.old.page(end)?;
        if fragment(plan, &items[witness], join, next.columns[0].bounds) != next.fragments[0] {
            return None;
        }
        let mut pages = Vec::new();
        let mut links = vec![Vec::new(); witness];
        let mut from = 0;
        for index in self.first..end {
            let previous = self.old.page(index)?;
            let relative = index - self.first;
            let style = &plan.styles.page;
            let frames = style.frames(index, plan.styles.body.rtl);
            let mut bands = Bands::new(placement, relative, previous.content, style, frames);
            let mut fragments = Vec::with_capacity(previous.fragments.len());
            while from < cut && slices[from].page == relative {
                let s = &slices[from];
                let item = &items[s.item];
                let frame = bands.rect(s, item);
                if s.y + s.depth > style.writing.depth(frame) + FIT_EPS {
                    return None;
                }
                let piece = bands.fragment(plan, item, s, frame);
                // The prefix must deliver the same first ordinary paragraph.
                if from == 0 && item.id != self.id && piece != previous.fragments[0] {
                    return None;
                }
                links[s.item].push(Location { page: index, fragment: fragments.len() });
                bands.push(plan, item, s, piece, &mut fragments);
                from += 1;
            }
            if fragments.is_empty() {
                return None;
            }
            let columns = bands.finish();
            if columns != previous.columns || fragments.as_slice() != previous.fragments.as_ref() {
                pages.push(Page { columns, fragments: fragments.into(), ..previous.clone() });
            }
        }
        if from != cut || pages.is_empty() {
            return None;
        }
        let mut locations = Vec::new();
        for (item, places) in items.iter().zip(links) {
            let old = self.old.locations(item.id);
            if places.is_empty() || old.iter().any(|p| !(self.first..end).contains(&p.page)) {
                return None;
            }
            if old != places {
                locations.push((item.id.index, places.into()));
            }
        }
        Some(Region { pages, locations, reused: witness })
    }
}

pub(super) fn boundary(old: &Snapshot, id: BlockId) -> Option<(usize, BlockId)> {
    if !old.unreserved || old.styles().page.side.is_some() {
        return None;
    }
    let loc = old.locations(id).first()?;
    // A replacement on the first row could pull back onto the previous
    // page. Re-enter before an unchanged paragraph in that case.
    let mut first = loc.page;
    loop {
        let page = ordinary(old, first)?;
        let start = &page.fragments[0];
        if start.block.chapter != id.chapter || (page.columns.len() > 1 && old.styles().page.balance) {
            return None;
        }
        if start.first_line == 0
            && start.column == 0
            && (start.block.index < id.index || (first == 0 && id.chapter == 0 && start.block.index == 0))
        {
            return Some((first, start.block));
        }
        if first == 0 || loc.page - first + 1 >= PAGE_LIMIT {
            return None;
        }
        first -= 1;
    }
}

pub(super) fn attempt(old: &Snapshot, id: BlockId, measured: &Measured, job: &Job<'_>) -> Result<Option<Region>> {
    let Some((first, mut expected)) = boundary(old, id) else { return Ok(None) };
    let plan = Geometry {
        start: 0,
        chapters: &[],
        exercises: None,
        rows: super::RowOrigin::Paragraph,
        styles: old.styles(),
        max_pages: PAGE_LIMIT + 1,
        levers: &super::stretch::NONE,
        joint: super::Joint::WHOLE,
        left: None,
    };
    let mut window = Window { old, id, first, measured, items: Vec::new() };
    let mut row = 0;
    for index in first..first + PAGE_LIMIT {
        job.cancel.check()?;
        let Some(page) = ordinary(old, index) else { return Ok(None) };
        for f in page.fragments.iter() {
            if window.admit(f, expected, row).is_none() {
                return Ok(None);
            }
            if f.last {
                expected.index += 1;
                row = 0;
            } else {
                row += f.lines.len();
            }
        }
        if row != 0 || expected.index <= id.index {
            continue;
        }
        let end = index + 1;
        let Some(next) = ordinary(old, end) else { return Ok(None) };
        if window.admit(&next.fragments[0], expected, 0).is_none() {
            return Ok(None);
        }
        let placed = match placement(&plan, &window.items, job) {
            Ok(placed) => placed,
            Err(Error::Limit("pages")) => return Ok(None),
            Err(error) => return Err(error),
        };
        if let Some(region) = window.rebuild(&plan, &placed, end) {
            return Ok(Some(region));
        }
        window.items.pop();
    }
    Ok(None)
}
