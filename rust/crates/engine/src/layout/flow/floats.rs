//! Sparse head and foot reservations. Floating objects and their texts
//! reuse their measurements while the receiving measure stays the same.
mod groups;
mod notes;
mod pins;
mod side;
pub(super) mod widths;

use super::{FlowFrame, Geometry, Item, Pagination, Slice, turns};
use super::{FlowRunConfig, objects::Frame};
use crate::{
    Diagnostic, Error, Result,
    layout::{Content, FloatPosition},
    runtime::Job,
    vdt::LineRole,
};
pub(super) use groups::Group;
use std::collections::BTreeMap;

#[derive(Default, Debug, Clone, Copy, PartialEq)]
struct Band {
    head: f64,
    foot: f64,
    // Only normal, single-frame definitions can sit under a closing cut.
    direct_notes: bool,
}
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) struct Reservations {
    pub extra: f64,
    pub foot: f64,
    pub min_height: f64,
    pub free_start: bool,
    pub opening: bool,
}
#[derive(Default)]
pub(super) struct Space {
    bands: BTreeMap<(u32, u32), Band>,
    // A picture released by a paragraph shortens the column only
    // after that paragraph. Keep the prior bottom for each debit.
    foot_changes: BTreeMap<(u32, u32), Vec<(usize, f64)>>,
    // A delayed head float occupying the foot of the closing page
    // cannot also accept the trial cut for a shorter band.
    deferred: std::collections::BTreeSet<(u32, usize)>,
    heads: BTreeMap<(u32, usize), Reservations>,
    // The global foot constrains every band. A picture below a span
    // charges its own head and its share of the foot only to that band.
    local: BTreeMap<(u32, usize, u32), Band>,
    // A picture offered by the final paragraph of a run can move
    // with that paragraph. A cut must leave room for its whole slot.
    trailing: BTreeMap<(u32, usize), Trailing>,
    // A prior citation can already occupy the fresh sheet when a
    // second authored separator is processed.
    released: BTreeMap<u32, usize>,
    initial_groups: bool,
    // At an uneven cut, a pending page-width head must be drained
    // before a spanning title can open the next article.
    pending: std::collections::BTreeSet<usize>,
    frames: Vec<FlowFrame>,
    placed: Vec<Slice>,
    // Captions move with the physical stack after their first placement.
    pub(super) lifted: BTreeMap<usize, f64>,
    // The ordinal of a closed group that accepted a picture.
    // The paint order still puts the picture after ordinary text.
    pub(super) owners: BTreeMap<usize, usize>,
    /// Boxes at page coordinates: distance from the start of the text area
    /// and width.
    pub(super) pinned: BTreeMap<usize, (f64, f64)>,
    // A fastened box that found no room on a page does not come back.
    refused: std::collections::BTreeSet<(usize, u32)>,
    /// Feet of the columns that the text left for the page of such a box.
    left: BTreeMap<(u32, u32), f64>,
    notes: notes::Reservations,
    /// Consumed depth of each side column, by page and band.
    sides: BTreeMap<(usize, usize), side::Depth>,
    excess: Vec<(usize, f64)>,
    beside: BTreeMap<u32, Band>,
    captions: side::Verdict,
    /// Pages that only the side column fills, with what the figures of
    /// the text column take of them.
    unread: BTreeMap<u32, Band>,
}
impl Space {
    pub(super) fn occupied_before(&self, page: u32, index: usize) -> bool {
        self.released.get(&page).is_some_and(|&i| i < index)
    }
    pub fn pending_after(&self, item: usize) -> bool {
        self.pending.contains(&item)
    }
    pub fn can_balance(&self, page: u32, band: usize) -> bool {
        !self.initial_groups && !self.deferred.contains(&(page, band))
    }
    fn slot(&self, page: u32, column: u32) -> Band {
        self.bands.get(&(page, column)).copied().unwrap_or_default()
    }
    pub fn area(&self, page: u32, column: u32, depth: f64) -> (f64, f64) {
        let mut b = self.slot(page, column);
        b.foot = self.left.get(&(page, column)).copied().unwrap_or(b.foot);
        (b.head, (depth - b.head - b.foot).max(0.))
    }
    /// The open part of a text column that nothing is set in.
    pub fn unread(&self, page: u32, depth: f64) -> Option<(f64, f64)> {
        self.unread.get(&page).map(|b| (b.head, (depth - b.head - b.foot).max(0.)))
    }
    pub fn depth_for(&self, s: &Slice, depth: f64) -> f64 {
        let key = (s.page as u32, s.column as u32);
        let b = self.slot(key.0, key.1);
        let prior = self.foot_changes.get(&key).and_then(|cuts| cuts.iter().find(|(after, _)| s.item <= *after));
        (depth - b.head - prior.map_or(b.foot, |c| c.1)).max(0.)
    }
    pub fn available(&self, page: u32, column: u32, wide: bool, depth: f64) -> f64 {
        self.group(page, 0).available(page, column, wide, depth)
    }
    fn shared(&self, page: u32) -> Band {
        let mut band = Band::default();
        for b in self.bands.range((page, 0)..=(page, u32::MAX)).map(|(_, b)| b) {
            band.head = band.head.max(b.head);
            band.foot = band.foot.max(b.foot);
        }
        band
    }
}
#[derive(Clone, Copy, PartialEq)]
struct Trailing {
    page: u32,
    start: u32,
    columns: u32,
    head: f64,
}

/// A floated box ends at its frame. A resource can end at its words.
fn foot_of(item: &Item, height: f64, depth: f64, grid: f64, origin: f64) -> f64 {
    match &item.content {
        Content::Display(d) => at_foot(d, height, depth, grid, origin),
        _ => ((height + 0.01) / grid).floor() * grid - depth,
    }
}

/// The space a float keeps from the text on each side. A box keeps its own
/// margin when that is wider.
fn gaps(item: &Item, grid: f64) -> (f64, f64) {
    match &item.content {
        Content::Inset(_) => (item.style.before.max(grid), item.style.after.max(grid)),
        _ => (grid, grid),
    }
}

fn at_foot(d: &crate::layout::Display, height: f64, depth: f64, grid: f64, origin: f64) -> f64 {
    // Only text below the picture owns its closing baseline.
    // A description above or beside it leaves the picture as the foot.
    let floor = ((height + 0.01) / grid).floor() * grid;
    if let Some(crate::vdt::Object::Comic(c)) = d.object.as_deref()
        && let Some(strip) = c.strip()
    {
        let edge = origin + floor;
        // The float measurement reserves padding before adding
        // the last baseline. The painted line adds padding last.
        let caption = d.lines.last().filter(|_| !strip.caption_above);
        return caption.map_or(edge - depth, |l| edge - 0.2 * grid - (l.bounds.y + l.line.alphabetic_baseline()))
            - origin;
    }
    let bottom = match d.object.as_deref() {
        Some(crate::vdt::Object::Image(img)) => img.bounds.bottom(),
        Some(crate::vdt::Object::Table(table)) => table.bounds.bottom(),
        _ => f64::NEG_INFINITY,
    };
    let baseline = d
        .lines
        .last()
        .filter(|l| {
            !matches!(d.frame, Some(Frame::Upright { .. }))
                && l.bounds.y >= bottom - 0.5
                && matches!(l.role, LineRole::Caption | LineRole::ResourceNote)
        })
        .map(|l| l.baseline());
    let edge = origin + floor;
    baseline.map_or(edge - depth, |v| edge - 0.2 * grid - v) - origin
}

pub(super) fn isolated_foot(item: &Item, cfg: FlowRunConfig, origin: f64) -> Option<f64> {
    let Content::Display(d) = &item.content else { return None };
    (d.floating == Some(FloatPosition::Bottom))
        .then(|| at_foot(d, cfg.col_height, item.height(), cfg.baseline_grid, origin).max(0.))
}

/// One footer moving within its own column. Other floats, moved
/// closing stacks and note reservations require a new placement pass.
pub(super) struct FootMove {
    index: usize,
    y: f64,
    depth: f64,
    foot: f64,
}

impl Space {
    pub(super) fn grow_foot(
        &self,
        plan: &Geometry<'_>,
        slice: &Slice,
        display: &crate::layout::Display,
        used: f64,
    ) -> Option<FootMove> {
        let key = (slice.page as u32, slice.column as u32);
        let band = self.bands.get(&key)?;
        if band.head != 0. || self.notes.limits.contains_key(&key) {
            return None;
        }
        let style = &plan.styles.page;
        let height = style.writing.depth(style.content_area(slice.page));
        let grid = plan.styles.body.text.leading;
        if (height - band.foot + grid - slice.y).abs() > 0.01 {
            return None;
        }
        let origin = style.page_to_flow(style.trim()).bounds(style.content_area(slice.page)).y;
        let y = at_foot(display, height, display.depth, grid, origin);
        let foot = height - y + grid;
        // The entire change is in empty space. The citation and all
        // subsequent lines keep their slots, including the next column.
        if height - foot < used - 0.01
            || foot <= band.foot
            || (y + display.depth - (slice.y + slice.depth)).abs() > 0.01
        {
            return None;
        }
        let index = self.frames.binary_search_by_key(&key, |f| (f.page, f.column)).ok()?;
        Some(FootMove { index, y, depth: display.depth, foot })
    }

    pub(super) fn commit_foot(&mut self, slice: &mut Slice, change: FootMove) {
        let frame = &mut self.frames[change.index];
        let band = self.bands.get_mut(&(frame.page, frame.column)).expect("reserved foot");
        slice.y = change.y;
        slice.depth = change.depth;
        frame.height -= change.foot - band.foot;
        band.foot = change.foot;
    }
}

struct Chapter {
    start: (u32, u32),
    end: u32,
    last_item: usize,
    bottom: f64,
}

struct Pending {
    anchor: usize,
    item: usize,
    position: FloatPosition,
    before: bool,
    mention: usize,
    /// Source of the words that first name it in the anchor.
    offset: Option<usize>,
}
impl Pending {
    /// The part of a paragraph with the citing line, when the lines after
    /// it open another sheet. The object then heads that sheet.
    fn turned<'a>(&self, body: &'a [Slice], items: &[Item]) -> Option<&'a Slice> {
        let offset = self.offset?;
        let Content::Text { paragraph, .. } = &items[self.anchor].content else { return None };
        let parts = &body[body.partition_point(|s| s.item < self.anchor)..];
        let parts = &parts[..parts.partition_point(|s| s.item == self.anchor)];
        let last = parts.last()?;
        let cited = parts
            .iter()
            .rfind(|s| paragraph.lines.get(s.lines.start).is_some_and(|line| line.source.start <= offset))?;
        (cited.page < last.page).then_some(cited)
    }

    // At this point only regular slices have been placed, in source
    // order. A reference can release a picture on its citing page.
    // A standalone declaration follows the entire preceding paragraph,
    // including continuations in another column.
    fn release<'a>(&self, body: &'a [Slice]) -> Option<&'a Slice> {
        let edge = if self.before || self.mention != usize::MAX {
            body.partition_point(|s| s.item < self.anchor)
        } else {
            body.partition_point(|s| s.item <= self.anchor).checked_sub(1)?
        };
        body.get(edge).filter(|s| s.item == self.anchor)
    }
}

/// Where a paragraph first names a resource.
fn citation_offset(plan: &crate::layout::Plan<'_>, id: crate::BlockId, item: &Item) -> Option<usize> {
    let key = item.anchor.as_ref()?;
    let text = &plan.chapters[id.chapter].block(id.index)?.text;
    let span = text.spans.iter().find(|span| {
        matches!(&span.role, crate::markup::Inline::Reference(name)
            if plan.outline.resource_key(name).is_some_and(|found| found == key))
    })?;
    text.original(span.range.start)
}

pub(super) struct Floats {
    queue: Vec<Pending>,
    isolated: bool,
    pub(super) growth: bool,
    notes: Vec<notes::Citation>,
    regular: usize,
    asides: Vec<side::Aside>,
    /// Items whose words can stand in the side column.
    margins: Vec<usize>,
}
impl Floats {
    pub(super) fn is_empty(&self) -> bool {
        self.queue.is_empty() && self.notes.is_empty() && self.asides.is_empty() && self.margins.is_empty()
    }

    pub fn collect(items: &mut Vec<Item>, plan: &crate::layout::Plan<'_>) -> Self {
        let mut queue = vec![];
        let mut extra = vec![];
        let mut notes = notes::take(items, plan, &mut extra);
        let mut regular = 0;
        let mut previous = None;
        let grid = plan.styles.body.text.leading;
        let height = plan.styles.page.writing.depth(plan.styles.page.content_area(0));
        // Quarter turns and plates reserve an entire sheet independently.
        let dedicated = |item: &Item| {
            let Content::Display(d) = &item.content else { return false };
            matches!(d.frame, Some(Frame::Turn { .. } | Frame::Plate(_)))
        };
        let candidate = |item: &Item| {
            let d = match &item.content {
                Content::Display(d) => d,
                // A box no column can hold is cut in the text, if it can be.
                Content::Inset(frame) => {
                    return frame.pin.is_some()
                        || frame.floating.is_some() && (frame.rows() < 2 || item.height() <= height + 0.01);
                }
                _ => return false,
            };
            d.floating.is_some()
                && (d.depth + grid < height
                    || matches!(d.frame, Some(Frame::Turn { .. } | Frame::Upright { .. } | Frame::Plate(_)))
                    || matches!(d.object.as_deref(), Some(crate::vdt::Object::Image(_))))
        };
        let mut isolated = std::collections::BTreeSet::new();
        for group in items.split(|item| {
            matches!(
                item.content,
                Content::Control(
                    crate::layout::Control::Break { .. }
                        | crate::layout::Control::PageFence
                        | crate::layout::Control::Sheets(_)
                        | crate::layout::Control::Comic { .. }
                )
            )
        }) {
            let mut visible = group.iter().filter(|item| item.lines() > 0);
            if let Some(first) = visible.next()
                && matches!(first.content, Content::Display(_))
                && candidate(first)
                && !dedicated(first)
                && !(first.style.span && plan.styles.page.columns > 1)
                && visible.all(candidate)
            {
                isolated.insert(first.id);
            }
        }
        // A declared object keeps its BlockId and geometry. Only the
        // reservation moves to the earlier text reference. The outline
        // has already resolved aliases and the order within a paragraph.
        let mut earlier = BTreeMap::new();
        let mut growth = false;
        let mut asides = vec![];
        let mut citing = vec![];
        items.retain_mut(|item| {
            growth |=
                matches!(&item.content,Content::Display(d) if d.picture_fit.as_ref().is_some_and(|fit|fit.flexible()));
            if let Content::Text { .. } = item.content
                && let Some(declarations) = plan.outline.cited_declarations.get(&item.id)
            {
                for &(target, n) in declarations {
                    earlier.entry(target).or_insert((regular, n));
                }
            }
            if item.aside() {
                let cited = earlier.get(&item.id).filter(|_| matches!(item.content, Content::Display(_)));
                let (at, mention) = cited.map_or((regular, usize::MAX), |&(at, n)| (at, n));
                asides.push((mention, side::Aside { at, item: extra.len(), cited: cited.is_some() }));
                extra.push(item.clone());
                return false;
            }
            // In an isolated group an uncited opener keeps the break
            // as its anchor. The body cut positions it.
            let citation = earlier.get(&item.id).filter(|_| !dedicated(item));
            if let Some((position, _)) = item.floats()
                && candidate(item)
                && (citation.is_some() || !isolated.contains(&item.id))
            {
                let before = citation.is_none() && previous != Some(item.id.chapter);
                let (anchor, mention) =
                    citation.copied().unwrap_or_else(|| (if before { regular } else { regular - 1 }, usize::MAX));
                let offset =
                    if before { None } else { citing.get(anchor).and_then(|&id| citation_offset(plan, id, item)) };
                queue.push(Pending { anchor, item: extra.len(), position, before, mention, offset });
                extra.push(item.clone());
                return false;
            }
            previous = if item.lines() == 0 { None } else { Some(item.id.chapter) };
            citing.push(item.id);
            regular += 1;
            true
        });
        if !earlier.is_empty() {
            queue.sort_by_key(|f| (f.anchor, !f.before, f.mention));
        }
        for n in &mut notes {
            n.item += regular;
        }
        // Before an item come the objects set there, then those it cites.
        asides.sort_by_key(|(mention, a)| (a.at, a.cited, a.cited.then_some(*mention)));
        let asides = asides.into_iter().map(|(_, a)| side::Aside { item: a.item + regular, ..a }).collect();
        for f in &mut queue {
            f.item += regular;
        }
        items.extend(extra);
        let margins = (0..items.len()).filter(|&i| side::margin(&items[i]).is_some()).collect();
        Self { queue, regular, notes, isolated: !isolated.is_empty(), growth, asides, margins }
    }

    fn reserve(
        &self,
        plan: &Geometry<'_>,
        items: &[Item],
        flow: &Pagination,
        previous: &Space,
        job: &Job<'_>,
    ) -> Result<Space> {
        let mut space = Space::default();
        let style = &plan.styles.page;
        let grid = plan.styles.body.text.leading;
        let frames = style.frames(0, plan.styles.body.rtl);
        let height = style.writing.depth(frames[0]);
        let origin = style.page_to_flow(style.trim()).bounds(style.content_area(0)).y;
        let cols = frames.len() as u32;
        debug_assert!(flow.slices.is_sorted_by_key(|s| s.item));
        let mut chapters = BTreeMap::new();
        let mut starts = groups::Starts::default();
        for s in &flow.slices {
            if s.wide && !s.floating && !self.queue.is_empty() {
                starts.record(plan, &items[s.item], s);
            }
            let start = (s.page as u32, s.column as u32);
            let chapter = items[s.item].id.chapter;
            let span =
                chapters.entry(chapter).or_insert(Chapter { start, end: start.0, last_item: s.item, bottom: 0. });
            if start.0 > span.end {
                span.end = start.0;
                span.bottom = 0.;
            }
            if start.0 == span.end {
                span.bottom = span.bottom.max(s.y + s.depth);
                span.last_item = s.item;
            }
        }
        // The last non-empty paragraph can precede a manual break.
        // On a single-column sheet this closes the old foot and
        // offers a fresh head even in the absence of subsequent text.
        if cols == 1 {
            for (&chapter, span) in &mut chapters {
                if items[span.last_item + 1..self.regular]
                    .iter()
                    .take_while(|i| i.id.chapter == chapter)
                    .any(|i| matches!(i.content, Content::Control(crate::layout::Control::Break { manual: true, .. })))
                {
                    span.end += 1;
                    span.bottom = 0.;
                }
            }
        }
        // Notes own the bottom of their column. A later illustration
        // reserves above them even when its citation preceded the note.
        notes::reserve(plan, &self.notes, items, flow, previous, &mut space, job)?;
        let mut note_slices = std::mem::take(&mut space.placed);
        let mut occupied = 0..0;
        // What objects across the page leave of the side column.
        let mut beside = BTreeMap::<u32, Band>::new();
        let mut captions = vec![];
        for (index, entry) in self.queue.iter().enumerate() {
            job.cancel.check()?;
            let item = &items[entry.item];
            let turned = entry.turned(&flow.slices, items);
            let anchor =
                turned.or_else(|| entry.release(&flow.slices)).filter(|s| items[s.item].id.chapter == item.id.chapter);
            let anchored = anchor
                .map(|s| (s.page as u32, s.column as u32))
                .or_else(|| chapters.get(&item.id.chapter).map(|span| span.start));
            let (mut page, mut column) = anchored.unwrap_or((0, 0));
            let (release_band, base) = anchor.filter(|_| !entry.before).map(|s| starts.after(s)).unwrap_or_default();
            if let Content::Inset(inset) = &item.content
                && inset.pin.is_some()
            {
                let anchor = anchor.filter(|_| !entry.before);
                let next = if entry.before { entry.anchor } else { entry.anchor + 1 };
                let closing = items[..self.regular].get(next).is_none_or(|i| {
                    i.id.chapter != item.id.chapter
                        || matches!(i.content, Content::Control(_))
                            && !matches!(i.content, Content::Control(crate::layout::Control::Skip(_)))
                });
                // Nothing else is set on the page that a last break opens.
                let alone = entry.before && flow.slices.last().is_none_or(|s| s.item < entry.anchor);
                if alone && flow.requested_pages > 0 {
                    page = flow.requested_pages as u32 - 1;
                }
                let sheets = pins::Sheets { plan, items, flow, height, grid };
                sheets.fasten(&mut space, previous, page, &pins::Request { item: entry.item, anchor, closing });
                continue;
            }
            let wide = item.style.span && style.banded();
            if wide {
                column = 0
            }
            let depth = item.height();
            let display = if let Content::Display(d) = &item.content { Some(d) } else { None };
            let shape = display.and_then(|d| d.frame.as_ref());
            let dedicated = matches!(shape, Some(Frame::Turn { .. } | Frame::Plate(_)));
            let upright = matches!(shape, Some(Frame::Upright { .. }));
            let (above, below) = gaps(item, grid);
            let lines = if let Content::Inset(frame) = &item.content { 0..frame.rows() } else { 0..1 };
            // An overheight picture cannot use a later column of the same
            // page. Give it a fresh sheet at its own measure. The overflow
            // remains visible to preflight and cannot displace the prose.
            let overheight = !upright && depth > height + 0.01;
            if dedicated || overheight || (upright && (cols == 1 || wide) && depth + grid * 2. > height + 0.01) {
                if dedicated || !entry.before {
                    page += 1;
                } else if let Some(old) = previous.placed.get(index).filter(|s| s.item == entry.item) {
                    // The reservation itself can have moved the following
                    // paragraph. Keep the opening float in its original slot.
                    page = page.min(old.page as u32);
                }
                // Skip a consecutive run of unavailable sheets. Multiple
                // plates can share one anchor in an illustrated book.
                if occupied.contains(&page) {
                    page = occupied.end;
                } else if page != occupied.end {
                    occupied.start = page;
                }
                loop {
                    job.cancel.check()?;
                    if page as usize >= plan.max_pages {
                        return Err(Error::Limit("float pages"));
                    }
                    if !flow.fixed.contains_key(&(page as usize)) && space.shared(page) == Band::default() {
                        break;
                    }
                    page += 1;
                }
                occupied.end = page + 1;
                for c in 0..cols {
                    space.bands.insert((page, c), Band { head: height, ..Band::default() });
                }
                if dedicated || wide {
                    beside.insert(page, Band { head: height, ..Band::default() });
                }
                let y = if upright && entry.position == FloatPosition::Bottom {
                    (height - depth).max(0.)
                } else if overheight && !dedicated && entry.position == FloatPosition::Bottom {
                    foot_of(item, height, depth, grid, origin)
                } else {
                    0.
                };
                space.placed.push(Slice {
                    item: entry.item,
                    page: page as usize,
                    column: 0,
                    lines,
                    y,
                    depth,
                    wide: if dedicated || upright { cols > 1 } else { wide },
                    before: 0.,
                    grid_end: false,
                    floating: true,
                });
                continue;
            }
            let mut first = true;
            let across = if wide { cols } else { item.floats().map_or(1, |(_, n)| n as u32) };
            if entry.before
                && (across > 1 || !item.is_strip())
                && !wide
                && let Some(old) =
                    previous.placed.get(index).filter(|s| s.item == entry.item && s.page == page as usize)
            {
                // This plate precedes the text. If its own reservation
                // moved that text to the next group, following the text
                // would alternate the two groups on every pass.
                column = old.column as u32;
            }
            let mut closing = None;
            let mut closing_band = None;
            // A box asked for the head of a page never takes a foot.
            let strict = display.is_none();
            if turned.is_some() {
                (page, column, first) = (page + 1, 0, false);
            } else if (wide || cols == 1 && !entry.before)
                && entry.position == FloatPosition::Top
                && let Some(span) = chapters.get(&item.id.chapter)
            {
                // The head of the citing frame is already occupied. A
                // top float waits for the next sheet if prose continues.
                // The chapter barrier can still offer the current foot.
                let at = flow.slices.partition_point(|s| s.page < page as usize);
                let only_row = flow.last_cut(page as usize).is_some()
                    && flow.slices.get(at).is_some_and(|s| s.depth <= grid + 0.01)
                    && flow.slices.get(at + 1).is_none_or(|s| s.page != page as usize);
                if wide
                    && previous.pending_after(entry.anchor)
                    && let Some(&y) = flow.closed_before_heading.get(&(page as usize))
                {
                    closing_band = Some((page, y));
                } else if page < span.end || only_row || strict {
                    page += 1;
                    first = false;
                } else {
                    if !item.is_strip()
                        && !(wide && flow.boundaries.contains_key(&(page as usize, release_band)))
                        && (flow.caps.contains_key(&(page as usize, release_band))
                            || previous.deferred.contains(&(page, release_band)))
                    {
                        space.deferred.insert((page, release_band));
                    }
                    // Offering the foot is conditional on the chapter ending
                    // here. Moving that final line invalidates the offer on
                    // the very next pass, even if the citation itself stays.
                    if wide && !entry.before {
                        // A closing page-wide float competes with the
                        // deepest column. Never let it evict those rows
                        // and then follow them on the next pass.
                        closing_band = Some((page, span.bottom));
                    } else if cols == 1 && !wide {
                        let after = flow.slices.partition_point(|s| s.page <= page as usize);
                        closing = flow.slices[at..after].iter().rfind(|s| items[s.item].id.chapter == item.id.chapter);
                    }
                }
            }
            if turned.is_none() && !entry.before && entry.position == FloatPosition::Top && !wide && cols > 1 {
                // A head slot needs an empty column. At the end of a
                // row defer to the next sheet while the chapter continues.
                // Its closing barrier can still offer the current foot.
                if column + across < cols {
                    column += 1;
                    first = false;
                } else if strict || chapters.get(&item.id.chapter).is_some_and(|span| page < span.end) {
                    page += 1;
                    column = 0;
                    first = false;
                }
            }
            if column + across > cols {
                page += 1;
                column = 0;
                first = false;
            }
            loop {
                job.cancel.check()?;
                if page as usize >= plan.max_pages {
                    return Err(Error::Limit("float pages"));
                }
                if flow.fixed.contains_key(&(page as usize)) {
                    page += 1;
                    column = 0;
                    first = false;
                    continue;
                }
                let range = column..column + across;
                let (group, origin_y) =
                    if anchored.is_some_and(|(p, _)| p == page) { (release_band, base) } else { (0, 0.) };
                let head = range.clone().map(|c| space.group(page, group).top(page, c)).fold(0., f64::max);
                let foot = range.clone().map(|c| space.slot(page, c).foot).fold(0., f64::max);
                // An in-text citation is queued *after* its paragraph,
                // even if that paragraph opens an empty page. Only an
                // explicit opener or a fresh frame offers the head.
                let top = ((entry.before && !wide) || !first)
                    && (entry.position == FloatPosition::Top
                        // On this sheet an unknown position can use
                        // either free slot. Only auto proposes a fresh head.
                        || (entry.position == FloatPosition::Auto
                            || entry.position == FloatPosition::Unrecognised
                                && anchored.is_some_and(|(p, _)| p == page))
                            && (!wide || !first));
                let (at, band) = if top {
                    let need = ((depth + below - 0.01) / grid).ceil() * grid;
                    (origin_y + head, Band { head: head + need, foot, ..Band::default() })
                } else {
                    let at = foot_of(item, height - foot, depth, grid, origin);
                    (at, Band { head, foot: height - at + above, ..Band::default() })
                };
                // The queue was released by an already placed paragraph.
                // Its own figure cannot evict that anchor to find room.
                // Measure from the previous head, as the trial includes
                // the entire new reservation at both ends of the column.
                let anchor_depth = closing
                    .or(anchor)
                    .filter(|s| !entry.before && s.page == page as usize && range.contains(&(s.column as u32)))
                    .map_or(0., |s| {
                        (s.y + s.depth - origin_y - previous.group(page, group).offset(page, s.column as u32, s.wide))
                            .max(0.)
                    });
                let through_anchor =
                    closing_band.filter(|&(p, _)| p == page).map_or(anchor_depth, |(_, y)| (y - origin_y).max(0.));
                // A second floating band must leave at least three rows
                // for the text. A lone plate can fill an empty column.
                let min_body = if head + foot > 0. { 3. * grid } else { grid };
                if (origin_y + band.head + band.foot + min_body.max(through_anchor) <= height + 0.01)
                    || (through_anchor == 0. && head + foot == 0.0 && at >= 0.0 && at + depth <= height + 0.01)
                {
                    if !top
                        && wide
                        && previous.pending_after(entry.anchor)
                        && flow.closed_before_heading.contains_key(&(page as usize))
                        && anchor.is_some_and(|s| s.page == page as usize)
                    {
                        space.pending.insert(entry.anchor);
                    }
                    if !top
                        && !entry.before
                        && !wide
                        && across == 1
                        && let Some(s) = closing.or(anchor)
                        && (s.page, s.column) == (page as usize, column as usize)
                    {
                        space.foot_changes.entry((page, column)).or_default().push((s.item, foot));
                    }
                    if wide {
                        let side = beside.entry(page).or_default();
                        *side = Band { head: if group == 0 { band.head } else { side.head }, foot: band.foot, ..*side };
                    }
                    for c in range {
                        if group == 0 {
                            space.bands.insert((page, c), band);
                        } else {
                            let earlier = space.slot(page, c);
                            space.local.entry((page, 0, c)).or_insert(earlier);
                            let local = space.local.entry((page, group, c)).or_default();
                            local.head = band.head;
                            local.foot += band.foot - foot;
                            space.bands.entry((page, c)).or_default().foot = band.foot;
                        }
                    }
                    if !entry.before && anchor.is_some_and(|s| s.page < page as usize) {
                        space.released.entry(page).or_insert(entry.anchor);
                    }
                    if !wide
                        && !entry.before
                        && !item.is_strip()
                        && (top || across > 1)
                        && anchor.is_some_and(|s| s.page == page as usize)
                    {
                        space.trailing.insert(
                            (page, entry.anchor + 1),
                            Trailing { page, start: column, columns: across, head: band.head - head },
                        );
                    }
                    if top && !wide && item.is_strip() && entry.before {
                        space.heads.entry((page, group)).or_default().opening = true;
                    }
                    if top && !wide && item.is_strip() && !entry.before {
                        // A cut must expose a line below a strip in
                        // the destination column, even if it is empty.
                        let heads = space.heads.entry((page, group)).or_default();
                        heads.min_height = heads.min_height.max(band.head + grid);
                    }
                    if top && !wide && (across > 1 || !item.is_strip()) {
                        // Such a group heads otherwise empty columns.
                        // A level cut cannot pass through its frame. An
                        // uncited opener can leave a new band of text to
                        // its side if at least two columns remain there.
                        let heads = space.heads.entry((page, group)).or_default();
                        heads.min_height = heads.min_height.max(band.head);
                        heads.free_start |= entry.before && column == 0 && across + 2 <= cols;
                    }
                    let picture = Slice {
                        item: entry.item,
                        page: page as usize,
                        column: column as usize,
                        lines: lines.clone(),
                        y: at,
                        depth,
                        wide,
                        before: 0.,
                        grid_end: false,
                        floating: true,
                    };
                    if let Some(margin) = side::margin(item)
                        && let Some(d) = display
                    {
                        let late = !entry.before && entry.mention == usize::MAX;
                        // Judge the room for the words with the figure
                        // set as if they had it.
                        let mut alone = d.clone();
                        margin.set(&mut alone, Some(Default::default()));
                        let y = if top { at } else { at_foot(&alone, height - foot, alone.depth, grid, origin) };
                        captions.push(side::Caption {
                            // The words of a figure that heads the sheet its
                            // paragraph turns to are there from the start.
                            at: entry.anchor + usize::from(late && turned.is_none()),
                            before: entry.before || late && turned.is_none(),
                            item: entry.item,
                            page: page as usize,
                            band: group,
                            y,
                            depth: alone.depth,
                            foot: !top,
                        });
                    }
                    if let Some(owner) = anchor.and_then(|s| starts.owner(entry, s, &picture)) {
                        space.owners.insert(entry.item, owner);
                    }
                    space.placed.push(picture);
                    break;
                }
                if !wide && column + across < cols {
                    column += 1
                } else {
                    column = 0;
                    page += 1
                }
                first = false;
            }
        }
        if !style.writing.vertical() && plan.styles.settings["layout"]["hugClosingFloats"] != false {
            hug_closing(&mut space, &chapters, &flow.closed_before_heading, items, cols, grid);
        }
        if style.has_float_side() {
            let wide = |page| beside.get(&page).copied().unwrap_or_default();
            let below = plan.styles.settings["layout"]["inlineResourceGap"] != "above";
            let embed = if below { grid } else { 0. };
            let sides = side::stack((&self.asides, self.regular), items, flow, (grid, height, embed), &wide, captions);
            space.placed.extend(sides.placed);
            space.owners.extend(sides.owners);
            space.sides = sides.used;
            space.excess = sides.excess;
            space.captions = sides.captions;
            space.captions.follow(&previous.captions);
            // Text after the end of a run starts past the pages that
            // only its side column fills.
            for page in sides.opened {
                let page = page as u32;
                space.unread.insert(page, space.slot(page, 0));
                space.bands.insert((page, 0), Band { head: height, ..Band::default() });
            }
            space.beside = beside;
        }
        space.placed.append(&mut note_slices);
        let mut limits = space.notes.limits.clone();
        for (&frame, b) in &space.bands {
            let depth = (height - b.head - b.foot).max(0.);
            limits.entry(frame).and_modify(|h| *h = h.min(depth)).or_insert(depth);
        }
        space.frames = limits.into_iter().map(|((page, column), height)| FlowFrame { page, column, height }).collect();
        Ok(space)
    }

    // A group containing only floats keeps the first one in the
    // paginator, so it can observe an explicit page separator. Expose
    // the same column reservation as for an ordinary released float.
    fn isolated(&self, plan: &Geometry<'_>, items: &[Item], body: &mut Pagination, space: &mut Space) {
        if !self.isolated {
            return;
        }
        let grid = plan.styles.body.text.leading;
        let style = &plan.styles.page;
        let depth = style.writing.depth(style.content_area(0));
        for s in body.slices.iter().filter(|s| s.floating && items[s.item].is_strip()) {
            let Content::Display(d) = &items[s.item].content else { continue };
            let band = space.bands.entry((s.page as u32, s.column as u32)).or_default();
            if d.floating == Some(FloatPosition::Bottom) {
                band.foot = band.foot.max(depth - (s.y - grid));
            } else {
                band.head = band.head.max(s.y + ((s.depth + grid - 0.01) / grid).ceil() * grid);
            }
            body.caps.remove(&(s.page, 0));
        }
    }

    pub fn place(
        &self,
        plan: &Geometry<'_>,
        items: &mut [Item],
        job: &Job<'_>,
        diagnostics: &mut Vec<Diagnostic>,
        mut fit: Option<turns::Fitting<'_, '_>>,
    ) -> Result<Pagination> {
        // Find initial head slots before a trial cut can push the
        // citation into a later column and occupy the slot itself.
        let mut space = Space {
            pending: self
                .queue
                .iter()
                .filter(|f| {
                    f.position == FloatPosition::Top
                        && items[f.item].style.span
                        && !items[f.item].is_strip()
                        && plan.styles.page.columns > 1
                        && plan.styles.page.balance
                })
                .map(|f| f.anchor)
                .collect(),
            initial_groups: self.queue.iter().any(|entry| {
                let item = &items[entry.item];
                entry.position == FloatPosition::Top && item.floats().is_some_and(|(_, n)| n > 1)
                    || (!entry.before || item.style.span) && !item.is_strip()
            }),
            ..Space::default()
        };
        self.describe(items, &space.captions);
        let mut body = turns::place(plan, &mut items[..self.regular], &space, job, fit.as_mut())?;
        if self.is_empty() {
            self.isolated(plan, items, &mut body, &mut space);
            body.space = space;
            return Ok(body);
        }
        let mut stable = false;
        for round in 0..8 {
            let mut next = self.reserve(plan, items, &body, &space, job)?;
            if let Some(f) = &mut fit
                && f.fit(items, &next.placed[..self.queue.len()])?
            {
                self.describe(items, &space.captions);
                next = self.reserve(plan, items, &body, &space, job)?;
            }
            if round >= 4 {
                next.captions.keep(&space.captions);
            }
            if next.bands == space.bands
                && next.frames == space.frames
                && next.deferred == space.deferred
                && next.heads == space.heads
                && next.local == space.local
                && next.trailing == space.trailing
                && next.pending == space.pending
                && next.released == space.released
                && next.sides == space.sides
                && next.captions.under == space.captions.under
                && !space.initial_groups
            {
                space = next;
                stable = true;
                break;
            }
            self.describe(items, &next.captions);
            body = turns::place(plan, &mut items[..self.regular], &next, job, fit.as_mut())?;
            space = next;
        }
        if !stable {
            diagnostics.push(Diagnostic::warning(
                "float-convergence",
                "figure or note anchors did not settle in eight passes",
            ));
        }
        self.isolated(plan, items, &mut body, &mut space);
        body.slices.append(&mut space.placed);
        self.hang(plan, items, &body, &space.captions);
        body.callout_excess.extend(std::mem::take(&mut space.excess));
        body.space = space;
        body.slices.sort_by_key(|s| s.page);
        Ok(body)
    }
}

/// Lift a closing stack as a unit. Its full reservation is retained so
/// this final adjustment can never attract more text into the frame.
fn hug_closing(
    space: &mut Space,
    chapters: &BTreeMap<usize, Chapter>,
    closed: &BTreeMap<usize, f64>,
    items: &[Item],
    cols: u32,
    grid: f64,
) {
    let floats = &mut space.placed;
    if floats.is_empty() {
        return;
    }
    let mut stacks = BTreeMap::<(usize, usize), (f64, Vec<usize>)>::new();
    for (i, s) in floats.iter().enumerate() {
        let chapter = items[s.item].id.chapter;
        let bottom = closed
            .get(&s.page)
            .copied()
            .or_else(|| chapters.get(&chapter).filter(|span| span.end as usize == s.page).map(|span| span.bottom));
        if let Some(y) = bottom
            && y > 0.
            && s.y >= y - 0.5
        {
            stacks.entry((chapter, s.page)).or_insert_with(|| (y, vec![])).1.push(i);
        }
    }
    for (bottom, mut indices) in stacks.into_values() {
        // Only ordinary resources can move as a closing stack. A narrow
        // column float, a box or a comic stays at the reserved foot, and
        // so does whatever stands below it.
        // The others keep the order in which they were placed.
        let fixed = indices.iter().filter(|&&i| {
            let item = &items[floats[i].item];
            cols > 1 && !floats[i].wide || item.is_strip() || !matches!(item.content, Content::Display(_))
        });
        let limit = fixed.map(|&i| floats[i].y).fold(f64::INFINITY, f64::min);
        indices.retain(|&i| floats[i].y < limit);
        if indices.is_empty() {
            continue;
        }
        let mut y = ((bottom - 0.01) / grid).ceil() * grid + grid;
        let available = indices.iter().map(|&i| floats[i].y + floats[i].depth).fold(0., f64::max);
        let need = indices.iter().map(|&i| floats[i].depth + grid).sum::<f64>() - grid;
        if y + need > available + 0.01 {
            continue;
        }
        for i in indices {
            let s = &mut floats[i];
            if y < s.y - 0.5 {
                space.lifted.insert(s.item, s.y);
                s.y = y;
            }
            y = s.y + s.depth + grid;
        }
    }
}
