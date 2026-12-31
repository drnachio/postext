//! Sparse head and foot reservations. Floating objects and their texts
//! reuse their measurements while the receiving measure stays the same.
mod asks;
mod groups;
mod notes;
mod pads;
mod pins;
pub(super) mod seats;
mod side;
pub(super) mod stays;
pub(super) mod widths;

use super::{FlowRunConfig, objects::Frame};
use super::{Geometry, Item, Pagination, Slice, turns};
use crate::{
    Diagnostic, Result,
    layout::{Content, Control, FloatPosition},
    runtime::Job,
    vdt::{LineRole, Role},
};
pub(super) use asks::ROUNDS as HEAD_ROUNDS;
pub(super) use groups::Group;
pub(super) use pads::{Pads, ROUNDS as PAD_ROUNDS, same as same_pads};
pub(super) use seats::{Carried, Insets, Live, Mark, Outcome, Pages, Seats, runs};
use std::{collections::BTreeMap, rc::Rc, sync::Arc};

#[derive(Default, Debug, Clone, Copy, PartialEq)]
struct Band {
    head: f64,
    foot: f64,
    /// Only notes and fastened boxes take the foot. They can stand under a
    /// closing cut.
    direct: bool,
    /// The part of the foot that notes take.
    notes: f64,
}
#[derive(Default, Debug, Clone, Copy, PartialEq)]
pub(super) struct Reservations {
    pub extra: f64,
    pub foot: f64,
    pub min_height: f64,
    /// Objects of the band moved with its text. Few cuts are worth trying.
    pub crowded: bool,
}
#[derive(Clone, Default)]
pub(super) struct Space {
    bands: BTreeMap<(u32, u32), Band>,
    // A picture released by a paragraph shortens the column only
    // after that paragraph. Keep the prior bottom for each debit.
    foot_changes: BTreeMap<(u32, u32), Vec<(usize, f64)>>,
    // The global foot constrains every band. A picture below a span
    // charges its own head and its share of the foot only to that band.
    local: BTreeMap<(u32, usize, u32), Band>,
    placed: Vec<Slice>,
    /// Figures whose words can stand in the side column.
    words: Vec<side::Caption>,
    // Captions move with the physical stack after their first placement.
    pub(super) lifted: BTreeMap<super::Key, f64>,
    // The ordinal of a closed group that accepted a picture.
    // The paint order still puts the picture after ordinary text.
    pub(super) owners: BTreeMap<super::Key, usize>,
    /// Boxes at page coordinates: distance from the start of the text area
    /// and width.
    pub(super) pinned: BTreeMap<usize, (f64, f64)>,
    // A fastened box that found no room on a page does not come back.
    refused: std::collections::BTreeSet<(usize, u32)>,
    /// Feet of the columns that the text left for the page of such a box.
    left: BTreeMap<(u32, u32), f64>,
    /// Notes that have a place, by their item.
    noted: std::collections::BTreeSet<usize>,
    /// Consumed depth of each side column, by page and band.
    sides: BTreeMap<(usize, usize), side::Depth>,
    excess: Vec<(usize, f64)>,
    /// Objects of the side column on a page opened after the text, by item
    /// and page.
    pub(super) after: BTreeMap<usize, usize>,
    /// Objects that no page took.
    pub(super) lost: std::collections::BTreeSet<usize>,
    beside: BTreeMap<u32, Band>,
    /// Objects that cross the side column.
    crossings: Vec<side::Crossing>,
    /// Depth left by the side column to such an object on a page.
    limits: BTreeMap<(usize, u32), f64>,
    captions: side::Verdict,
    /// Pages that only the side column fills, with what the figures of
    /// the text column take of them.
    unread: BTreeMap<u32, Band>,
    /// Pictures reduced to the room of their slot.
    sized: BTreeMap<usize, Arc<Item>>,
    /// Parts of the tables that were cut.
    parts: BTreeMap<super::Key, Arc<Item>>,
    /// Columns whose lines run beside an object, by page, band and column.
    pub(super) shaped: std::collections::BTreeSet<(u32, usize, u32)>,
    /// Where the text went on under those objects, by page, band and column.
    pub(super) under: BTreeMap<(u32, usize, u32), f64>,
    /// Depth of the objects at the foot of those columns, which the text
    /// went beside: it counts as used.
    pub(super) ends: BTreeMap<(u32, usize, u32), f64>,
    /// How far a box that heads such a column stands below its text, which
    /// took back the band of a figure over the box.
    pub(super) sunk: BTreeMap<(u32, usize, u32), f64>,
    /// Columns that keep no text under an object, whatever is left of them.
    full: std::collections::BTreeSet<(u32, u32)>,
    /// Pages that open a run of text after a break.
    opened: std::collections::BTreeSet<u32>,
    /// Objects set at the head of the page that names them.
    headed: std::collections::BTreeSet<usize>,
    /// Where each object of the text columns starts.
    landings: BTreeMap<usize, pads::Landing>,
    /// Figures that the page naming them had no room for, with that page
    /// and what it lacked.
    short: BTreeMap<usize, (u32, f64)>,
    /// The same by page, with the figure.
    lacking: std::collections::BTreeSet<(u32, usize)>,
}
impl Space {
    /// Whether an object of the text waited for another page before `page`.
    pub(super) fn asked_before(&self, item: usize, page: usize) -> bool {
        self.landings.get(&item).is_some_and(|l| (l.asked as usize) < page)
    }

    pub(super) fn short(&self, item: usize) -> Option<(u32, f64)> {
        self.short.get(&item).copied()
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
    pub fn full(&self, page: u32, column: u32) -> bool {
        self.full.contains(&(page, column))
    }
    pub fn depth_for(&self, s: &Slice, depth: f64) -> f64 {
        let key = (s.page as u32, s.column as u32);
        let b = self.slot(key.0, key.1);
        let prior = self.foot_changes.get(&key).and_then(|cuts| cuts.iter().find(|(after, _)| s.item <= *after));
        (depth - b.head - prior.map_or(b.foot, |c| c.1)).max(0.)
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
                && matches!(l.role, LineRole::Caption | LineRole::ResourceNote | LineRole::Generated)
        })
        .map(|l| l.baseline());
    let edge = origin + floor;
    baseline.map_or(edge - depth, |v| edge - 0.2 * grid - v - d.adjust.below) - origin
}

pub(super) fn isolated_foot(item: &Item, cfg: FlowRunConfig, origin: f64) -> Option<f64> {
    let Content::Display(d) = &item.content else { return None };
    (d.floating == Some(FloatPosition::Bottom))
        .then(|| at_foot(d, cfg.col_height, item.height(), cfg.baseline_grid, origin).max(0.))
}

struct Pending {
    /// The item that names the object, or the one it follows.
    anchor: usize,
    item: usize,
    /// It stands before its anchor.
    before: bool,
    /// Its order among the objects that the anchor names.
    mention: usize,
    /// Source of the words that first name it in the anchor.
    offset: Option<usize>,
    /// The item whose text lets it go: the anchor, or the text that a
    /// heading keeps with.
    gate: usize,
    /// Objects numbered together keep their order.
    kind: Option<Arc<str>>,
    ask: asks::Ask,
    /// The block of the box that names it, where the anchor is a box.
    within: Option<crate::BlockId>,
    /// `offset` as it was before the entry waited for another item.
    source: Option<usize>,
    /// The item that comes after it, and the space written between that and
    /// the item before that stands above the object.
    above: Option<(usize, f64)>,
}

impl Pending {
    /// The text of the anchor names the object, which waits for that line.
    fn cited(&self) -> bool {
        self.mention != usize::MAX || self.offset.is_some() || self.within.is_some()
    }

    /// Its place in the order of the text: what is declared before an item
    /// comes before what the item names.
    fn order(&self) -> side::Order {
        match self.cited() {
            true => (self.anchor, true, self.mention, self.item),
            false => (self.anchor + usize::from(!self.before), false, 0, self.item),
        }
    }

    /// It stands before item `index`, or is named there.
    fn precedes(&self, index: usize) -> bool {
        self.anchor < index || self.before && self.anchor == index
    }
}

/// Where a paragraph first names a resource.
pub(super) fn citation_offset(plan: &crate::layout::Plan<'_>, id: crate::BlockId, item: &Item) -> Option<usize> {
    let key = item.anchor.as_ref()?;
    let text = &plan.chapters[id.chapter].block(id.index)?.text;
    let span = text.spans.iter().find(|span| {
        matches!(&span.role, crate::markup::Inline::Reference(name)
            if plan.outline.resource_key(name).is_some_and(|found| found == key))
    })?;
    text.original(span.range.start)
}

/// Whether an item calls a note in these rows of its text.
pub(super) fn calls(
    plan: &crate::layout::Plan<'_>,
    item: &Item,
    rows: Option<std::ops::Range<usize>>,
    note: &Item,
) -> bool {
    let Role::Note(key) = &note.role else { return false };
    let mut found = false;
    notes::passages(item, rows.map(Into::into), &mut |id, source| {
        let text = plan.chapters[id.chapter].block(id.index).map(|b| &b.text);
        found |= id.chapter == note.id.chapter
            && text.is_some_and(|text| {
                text.spans.iter().enumerate().any(|(i, span)| {
                    let own = plan.outline.note_key(id, i, &span.role).or_else(|| plan.outline.links.call(id, i));
                    own.is_some_and(|own| own == key)
                        && text.original(span.range.start).is_some_and(|at| source.contains(&at))
                })
            });
    });
    found
}

/// The sequence that numbers a resource.
fn numbered(plan: &crate::layout::Plan<'_>, item: &Item) -> Option<Arc<str>> {
    item.anchor.as_ref().and_then(|key| plan.doc.resource(key)).map(|r| Arc::from(r.type_id()))
}

/// An object that no entry of the queue sets.
const NO_ENTRY: u32 = u32::MAX;

pub(super) struct Floats {
    queue: Vec<Pending>,
    /// The entry of each object after the text, or `NO_ENTRY`.
    entries: Vec<u32>,
    notes: notes::Notes,
    regular: usize,
    asides: Vec<side::Aside>,
    /// Items whose words can stand in the side column.
    margins: Vec<usize>,
    slots: widths::Slots,
    /// Lines run beside some object.
    pub(super) alongside: bool,
    /// The holes that a die cuts in the pages.
    holes: Option<seats::Holes>,
    heads: asks::Heads,
    columns: usize,
    banded: bool,
    height: f64,
    grid: f64,
    /// The most of a column that the floats at its head take.
    share: f64,
    /// Figures at the foot of neighbouring columns stand in a row.
    row: bool,
    /// Figures that share an edge are set level.
    pub levels: bool,
    /// A page may be set tighter to keep the figures it names.
    pub pulls: bool,
    /// The boxes that float or not by the column where the text stands.
    stays: Rc<stays::Stays>,
    /// The changes of the folios between two blocks.
    changes: super::numbering::Changes,
}
/// Spaces written before objects that leave the text go on to the next text,
/// as a title does with the text that it is kept with. The answer has how much
/// of that space stands above each object.
fn pass_over(
    items: &mut Vec<Item>,
    styles: &crate::Styles,
    leaves: impl Fn(&Item) -> bool,
) -> BTreeMap<crate::BlockId, f64> {
    let mut above = BTreeMap::new();
    let mut from = 0;
    while let Some(at) = items[from..].iter().position(|i| i.skip > 0. || super::spaces(i)).map(|n| from + n) {
        let quiet = |item: &Item| super::spaces(item) || leaves(item);
        let end = items[at..].iter().position(|i| !quiet(i)).map_or(items.len(), |n| at + n);
        from = end.max(at + 1);
        if !items[at..end].iter().any(&leaves) {
            continue;
        }
        let id = items[at].id;
        let (mut space, mut passed) = (0., vec![]);
        for mut item in items.splice(at..end, []).collect::<Vec<_>>() {
            if let Content::Control(Control::Skip(amount)) = item.content {
                space += amount;
                continue;
            }
            space += std::mem::take(&mut item.skip);
            above.insert(item.id, space);
            passed.push(item);
        }
        match items.get_mut(at).filter(|n| n.lines() > 0 && n.id.chapter == id.chapter) {
            Some(next) => next.skip += space,
            None => passed.push(Item::control(id, Control::Skip(space), styles)),
        }
        from = at + passed.len();
        items.splice(at..at, passed);
    }
    above
}

impl Floats {
    /// Measure the objects for every column they can stand in, where the
    /// columns differ.
    pub(super) fn measure(
        &mut self,
        plan: &crate::layout::Plan<'_>,
        worker: &mut crate::Composer,
        items: &[Item],
        others: &super::others::Others,
    ) -> Result<()> {
        let objects = self.queue.iter().map(|e| e.item);
        // The notes of a composed page stand under its frames, at one width.
        let apart = |n: &&notes::Citation| !matches!(n.site, notes::Site::Sheet(_));
        let notes = self.notes.list.iter().filter(apart).map(|n| (n.owner, n.item));
        self.slots = widths::slots(plan, worker, items, objects, notes)?;
        self.slots.extend(others.floated(items, plan.styles.page.frames(0, false).len()));
        self.alongside |= others.beside() || self.slots.values().flatten().any(|i| i.wrap().is_some());
        Ok(())
    }

    /// The items that leave the text, or make it run beside them.
    pub(super) fn objects<'a>(&'a self, items: &'a [Item]) -> impl Iterator<Item = usize> + 'a {
        let notes = self.notes.list.iter().map(|n| n.item);
        let named = self.queue.iter().map(|e| e.item).chain(notes).chain(self.asides.iter().map(|a| a.item));
        let wraps = (0..items.len()).filter(|&i| items[i].wrap().is_some());
        named.chain(self.margins.iter().copied()).chain(wraps)
    }

    pub(super) fn is_empty(&self) -> bool {
        !self.alongside
            && self.queue.is_empty()
            && self.notes.is_empty()
            && self.asides.is_empty()
            && self.margins.is_empty()
    }

    pub fn collect(items: &mut Vec<Item>, stays: &Rc<stays::Stays>, plan: &crate::layout::Plan<'_>) -> Self {
        let mut queue = vec![];
        let mut extra = vec![];
        let mut notes = notes::take(items, plan, &mut extra);
        let mut regular = 0;
        let mut previous = None;
        let grid = plan.styles.body.text.leading;
        let height = plan.styles.page.writing.depth(plan.styles.page.content_area(0));
        let candidate = |item: &Item| {
            let d = match &item.content {
                Content::Display(d) => d,
                Content::Inset(frame) => {
                    return frame.pin.is_some() || frame.floating.is_some() && !stays.stays(item);
                }
                _ => return false,
            };
            d.floating.is_some()
                && (d.depth + grid < height
                    || d.divided.is_some()
                    || matches!(d.frame, Some(Frame::Turn { .. } | Frame::Upright { .. } | Frame::Plate(_)))
                    || matches!(d.object.as_deref(), Some(crate::vdt::Object::Image(_))))
        };
        let leaves = |item: &Item| item.aside() || item.floats().is_some() && candidate(item);
        let changes = super::numbering::take(items, leaves);
        let above = pass_over(items, plan.styles, leaves);
        // A declared object keeps its BlockId and geometry. Only the
        // reservation moves to the earlier text reference. The outline
        // has already resolved aliases and the order within a paragraph.
        let mut earlier = BTreeMap::new();
        let mut asides = vec![];
        let mut citing = vec![];
        // The same for a reference in a box, with the block that has it.
        let mut enclosed = BTreeMap::new();
        // The blocks of the last item, if it is a box.
        let mut boxed = None;
        items.retain_mut(|item| {
            if let Content::Text { .. } = item.content
                && let Some(declarations) = plan.outline.cited_declarations.get(&item.id)
            {
                for &(target, n) in declarations {
                    earlier.entry(target).or_insert((regular, n));
                }
            }
            if let Content::Inset(frame) = &item.content {
                let block = |index| crate::BlockId { index, ..item.id };
                let from = item.id.index + 1;
                let named = plan.outline.cited_declarations.range(block(from)..block(frame.end.max(from)));
                for (&id, declarations) in named {
                    for &(target, _) in declarations {
                        enclosed.entry(target).or_insert((regular, id));
                    }
                }
            }
            let within = Some(item.id).filter(|id| {
                boxed.as_ref().is_some_and(|(chapter, blocks): &(_, std::ops::Range<usize>)| {
                    *chapter == id.chapter && blocks.contains(&id.index)
                })
            });
            let (sender, within) = match enclosed.get(&item.id) {
                Some(&(anchor, id)) => (Some(anchor), Some(id)),
                None => (within.map(|_| regular - 1), within),
            };
            if item.aside() {
                let cited = earlier.get(&item.id).filter(|_| matches!(item.content, Content::Display(_))).copied();
                // A figure that is only cited comes right after its text.
                let named = |id: &crate::BlockId| {
                    matches!(item.content, Content::Display(_)) && citation_offset(plan, *id, item).is_some()
                };
                let after = sender.or_else(|| citing.last().filter(|id| named(id)).map(|_| regular - 1));
                let within = within
                    .filter(|_| cited.is_none())
                    .and_then(|block| citation_offset(plan, block, item).map(|offset| (block, offset)));
                let cited = cited.or(after.map(|at| (at, usize::MAX)));
                let (at, mention) = cited.unwrap_or((regular, usize::MAX));
                let kind = numbered(plan, item);
                asides.push(side::Aside { at, item: extra.len(), cited: cited.is_some(), mention, within, kind });
                extra.push(item.clone());
                return false;
            }
            let citation = earlier.get(&item.id);
            if item.floats().is_some() && candidate(item) {
                let before =
                    citation.is_none() && !enclosed.contains_key(&item.id) && previous != Some(item.id.chapter);
                let (anchor, mention) = citation
                    .copied()
                    .unwrap_or_else(|| (sender.unwrap_or_else(|| regular - usize::from(!before)), usize::MAX));
                let offset =
                    if before { None } else { citing.get(anchor).and_then(|&id| citation_offset(plan, id, item)) };
                let kind = numbered(plan, item);
                queue.push(Pending {
                    anchor,
                    item: extra.len(),
                    before,
                    mention,
                    offset,
                    gate: anchor,
                    kind,
                    ask: asks::Ask::read(plan, item),
                    within: within.filter(|_| citation.is_none()),
                    source: offset,
                    above: above.get(&item.id).map(|&space| (regular, space)),
                });
                extra.push(item.clone());
                return false;
            }
            if let Content::Inset(frame) = &mut item.content
                && frame.floating.is_some()
            {
                // It is set in the text, as any other box.
                Arc::make_mut(frame).floating = None;
            }
            previous = if item.lines() == 0 { None } else { Some(item.id.chapter) };
            boxed = match &item.content {
                Content::Inset(frame) => Some((item.id.chapter, item.id.index + 1..frame.end)),
                _ => None,
            };
            citing.push(item.id);
            regular += 1;
            true
        });
        if !earlier.is_empty() || !enclosed.is_empty() {
            // What a box names comes before what is written after the box.
            queue.sort_by_key(|f| (f.anchor, !f.before, f.mention, f.within.is_none(), f.within));
        }
        // Before an item come the objects set there, then those it cites.
        asides.sort_by_key(|a| (a.at, a.cited, a.cited.then_some(a.mention)));
        for a in &mut asides {
            a.item += regular;
        }
        for f in &mut queue {
            f.item += regular;
        }
        if plan.styles.settings["headings"]["keepWithNext"] != false {
            for f in queue.iter_mut().filter(|f| f.cited()) {
                if matches!(items[f.anchor].role, Role::Heading(_)) {
                    let text = |i: &Item| i.lines() > 0 && !matches!(i.role, Role::Heading(_));
                    let next = items[f.anchor + 1..].iter().position(text);
                    (f.gate, f.offset) = (next.map_or(usize::MAX, |n| f.anchor + 1 + n), Some(0));
                }
            }
        }
        items.extend(extra);
        let holes = seats::Holes::read(plan, &items[..regular]);
        let alongside = holes.is_some() || items.iter().any(|i| i.wrap().is_some());
        let gates = queue.iter().map(|f| (f.item, (f.anchor, false)));
        notes.settle(items, regular, &gates.chain(asides.iter().map(|a| (a.item, (a.at, true)))).collect());
        let margins = (0..items.len()).filter(|&i| side::margin(&items[i]).is_some()).collect();
        let page = &plan.styles.page;
        let layout = &plan.styles.settings["layout"];
        let mut entries = vec![NO_ENTRY; items.len() - regular];
        for (at, entry) in queue.iter().enumerate() {
            entries[entry.item - regular] = at as u32;
        }
        debug_assert!(queue.is_sorted_by_key(|f| (f.anchor, !f.before)));
        let share = layout["maxTopFraction"].as_f64().filter(|v| *v > 0. && *v <= 1.);
        Self {
            queue,
            entries,
            regular,
            notes,
            asides,
            margins,
            slots: BTreeMap::new(),
            alongside,
            holes,
            heads: asks::Heads::default(),
            columns: page.frames(0, plan.styles.body.rtl).len(),
            banded: page.banded(),
            height,
            grid,
            share: share.unwrap_or(0.7),
            row: layout["footFloatRow"] == true,
            levels: layout["alignFloatsAcrossColumns"] == true,
            pulls: layout["pullFloatsToCitation"] == true,
            stays: Rc::clone(stays),
            changes,
        }
    }

    /// The page from which each figure of the side column may stand: that of
    /// the last figure before it in the columns of text.
    fn holds(&self, flow: &Pagination) -> side::Holds {
        let mut landed = BTreeMap::new();
        for s in flow.space.placed.iter().chain(&flow.slices).filter(|s| s.floating) {
            landed.entry(s.item).or_insert(s.page);
        }
        // Those of each kind, in that order, with the last page that takes one
        // of them so far.
        let mut kinds: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        if self.asides.iter().any(|a| a.kind.is_some()) {
            for e in &self.queue {
                if let (Some(kind), Some(&page)) = (&e.kind, landed.get(&e.item)) {
                    kinds.entry(kind).or_default().push((e.order(), page));
                }
            }
        }
        for own in kinds.values_mut() {
            own.sort_unstable();
            let mut last = 0;
            for (_, page) in own {
                last = last.max(*page);
                *page = last;
            }
        }
        let numbered = self.asides.iter().filter_map(|a| Some((a, a.kind.clone()?)));
        let hold = |(a, kind): (&side::Aside, Arc<str>)| {
            let own = a.order();
            let same = kinds.get(&*kind).map_or(&[][..], |k| k);
            let last = same[..same.partition_point(|e| e.0 < own)].last().map_or(0, |e| e.1);
            (a.item, (kind, last))
        };
        numbered.map(hold).collect()
    }

    /// What the pass must leave alone: boxes at a point of their page, and
    /// the side column.
    fn settle(&self, plan: &Geometry<'_>, items: &[Item], flow: &Pagination, previous: &Space) -> Space {
        let mut space = Space::default();
        let style = &plan.styles.page;
        let grid = plan.styles.body.text.leading;
        let height = style.writing.depth(style.content_area(0));
        debug_assert!(flow.slices.iter().filter(|s| s.item < self.regular).is_sorted_by_key(|s| s.item));
        debug_assert!(flow.slices.is_sorted_by_key(|s| s.page));
        let mut sheets = pins::Sheets::new(plan, items, flow, previous, (self.regular, height, grid));
        // The first page of each chapter.
        let mut chapters: Option<BTreeMap<usize, &Slice>> = None;
        let first = |chapters: &mut Option<BTreeMap<_, _>>, chapter: usize| {
            let all = chapters.get_or_insert_with(|| {
                let mut all = BTreeMap::new();
                flow.slices.iter().for_each(|s| _ = all.entry(items[s.item].id.chapter).or_insert(s));
                all
            });
            all.get(&chapter).copied()
        };
        for entry in &self.queue {
            let item = &items[entry.item];
            if !pins::pinned(item) {
                continue;
            }
            let at = flow.reach(self.regular, entry.anchor, true);
            let anchor = at
                .checked_sub(1)
                .and_then(|i| flow.slices.get(i))
                .filter(|s| !entry.before && s.item == entry.anchor && items[s.item].id.chapter == item.id.chapter);
            let opener = || flow.text_from(self.regular, at).filter(|s| s.item == entry.anchor);
            let page =
                anchor.or_else(opener).or_else(|| first(&mut chapters, item.id.chapter)).map_or(0, |s| s.page as u32);
            let next = if entry.before { entry.anchor } else { entry.anchor + 1 };
            let closing = items[..self.regular].get(next).is_none_or(|i| {
                i.id.chapter != item.id.chapter
                    || matches!(i.content, Content::Control(_))
                        && !matches!(i.content, Content::Control(Control::Skip(_)))
            });
            // Nothing else is set on the page that a last break opens.
            let alone =
                entry.before && flow.text_from(self.regular, flow.reach(self.regular, entry.anchor, false)).is_none();
            let page = if alone && flow.requested_pages > 0 { flow.requested_pages as u32 - 1 } else { page };
            sheets.fasten(&mut space, page, &pins::Request { item: entry.item, anchor, closing });
        }
        if style.has_float_side() {
            let wide = |page| flow.space.beside.get(&page).copied().unwrap_or_default();
            let below = plan.styles.settings["layout"]["inlineResourceGap"] != "above";
            let embed = if below { grid } else { 0. };
            let words = flow.space.words.clone();
            let across = |page| match plan.styles.page.slots(page, plan.styles.body.rtl)[..] {
                [text, side, ..] => (side.x - text.x, side.right() - text.x),
                _ => (0., 0.),
            };
            let spared = plan.styles.settings["layout"]["openerFloats"] == "avoid";
            let heads = flow.slices.iter().filter(|s| spared && s.item < self.regular && s.lines.start == 0);
            let openers = heads.filter(|s| plan.opens_page(items, s.item)).map(|s| s.page).collect();
            let frame = (grid, height, embed);
            let sides = side::stack(
                (&self.asides, self.regular, self.holds(flow)),
                items,
                flow,
                frame,
                (&wide, &across),
                words,
                openers,
            );
            space.placed.extend(sides.placed);
            space.owners.extend(sides.owners);
            space.sides = sides.used;
            space.excess = sides.excess;
            space.after = sides.after;
            space.lost = sides.lost;
            space.sized = sides.sized;
            space.limits = previous.limits.clone();
            space.limits.extend(sides.limits);
            space.captions = sides.captions;
            space.captions.follow(&previous.captions);
            // Text after the end of a run starts past the pages that
            // only its side column fills.
            let taken = flow.space.placed.iter().map(|s| s.page).collect::<std::collections::BTreeSet<_>>();
            for page in sides.opened.into_iter().filter(|p| !taken.contains(p)) {
                let page = page as u32;
                let open = previous.unread.get(&page).copied().unwrap_or_else(|| flow.space.slot(page, 0));
                space.unread.insert(page, open);
                space.bands.insert((page, 0), Band { head: height, ..Band::default() });
            }
        }
        space
    }

    pub fn place(
        &self,
        plan: &Geometry<'_>,
        items: &mut [Item],
        job: &Job<'_>,
        diagnostics: &mut Vec<Diagnostic>,
        mut fit: Option<turns::Fitting<'_, '_>>,
    ) -> Result<Pagination> {
        // What the last placement took from a figure does not bind this one.
        for entry in &self.queue {
            if let Content::Display(d) = &mut items[entry.item].content
                && let Some(whole) = d.adjust.whole.take()
            {
                *d = Arc::unwrap_or_clone(whole);
            }
        }
        let still = self.asides.is_empty()
            && self.margins.is_empty()
            && !self.queue.iter().any(|e| pins::pinned(&items[e.item]));
        if let Some(f) = fit.as_mut().filter(|_| !still) {
            f.kept = None;
        }
        let mut base = Space::default();
        self.describe(items, &base.captions);
        let mut body = self.pass(plan, items, &base, job, fit.as_mut())?;
        let mut stable = false;
        for round in 0..8 {
            if let Some(f) = &mut fit
                && f.fit(items, &body.space.placed, &self.slots)?
            {
                if let Some(kept) = f.kept.take() {
                    kept.forget();
                }
                self.describe(items, &base.captions);
                body = self.pass(plan, items, &base, job, fit.as_mut())?;
                continue;
            }
            if still {
                stable = true;
                break;
            }
            let mut next = self.settle(plan, items, &body, &base);
            if round >= 4 {
                next.captions.keep(&base.captions);
            }
            stable = next.bands == base.bands
                && next.sides == base.sides
                && next.limits == base.limits
                && next.captions.under == base.captions.under;
            base = next;
            if stable {
                break;
            }
            self.describe(items, &base.captions);
            body = self.pass(plan, items, &base, job, fit.as_mut())?;
        }
        if !stable {
            diagnostics.push(Diagnostic::warning(
                "float-convergence",
                "figure or note anchors did not settle in eight passes",
            ));
        }
        self.finish(plan, items, &mut body, base);
        Ok(body)
    }

    fn pass(
        &self,
        plan: &Geometry<'_>,
        items: &mut [Item],
        base: &Space,
        job: &Job<'_>,
        fit: Option<&mut turns::Fitting<'_, '_>>,
    ) -> Result<Pagination> {
        let (text, objects) = items.split_at_mut(self.regular);
        let seats = Seats::new(plan, self, objects, base);
        turns::place(plan, text, &seats, job, fit)
    }

    /// Join the objects to the text they stand with.
    fn finish(&self, plan: &Geometry<'_>, items: &mut [Item], body: &mut Pagination, mut base: Space) {
        // An object in a band that another one follows is read with it.
        let mut bands = BTreeMap::new();
        for s in body.slices.iter().filter(|s| body.opens(s)) {
            *bands.entry(s.page).or_insert(0_usize) += 1;
        }
        let space = &mut body.space;
        let last = |s: &Slice| bands.get(&s.page).copied().unwrap_or(0);
        for s in &space.placed {
            if space.owners.get(&s.key()).is_some_and(|&band| band >= last(s)) {
                space.owners.remove(&s.key());
            }
        }
        space.owners.append(&mut base.owners);
        for (i, item) in std::mem::take(&mut space.sized).into_iter().chain(std::mem::take(&mut base.sized)) {
            if self.slots.contains_key(&i) {
                // Balancing can go back to a placement after another one
                // set the object in a column of another width.
                body.pieces.insert((i, 0), item.clone());
            }
            items[i] = Arc::unwrap_or_clone(item);
        }
        body.pieces.append(&mut space.parts);
        let (seated, fixed) = (std::mem::take(&mut space.placed), std::mem::take(&mut base.placed));
        self.interleave(seated, fixed, &mut body.slices);
        space.pinned = base.pinned;
        space.left = base.left;
        space.sides = base.sides;
        space.captions = base.captions;
        space.unread = base.unread;
        space.after = base.after;
        space.lost.extend(base.lost);
        self.hang(plan, items, body, &body.space.captions);
        body.callout_excess.extend(base.excess);
        body.slices.sort_by_key(|s| s.page);
    }

    /// Read the objects of the text columns and those beside them in the
    /// order of the text that calls for them, page by page.
    fn interleave(&self, seated: Vec<Slice>, fixed: Vec<Slice>, out: &mut Vec<Slice>) {
        if seated.is_empty() || fixed.is_empty() {
            out.extend(seated);
            out.extend(fixed);
            return;
        }
        let waiting = self.queue.iter().map(|f| (f.item, (f.anchor, !f.before)));
        let places = waiting.chain(self.asides.iter().map(|a| (a.item, (a.at, a.cited)))).collect::<BTreeMap<_, _>>();
        let key = |s: &Slice| (s.page, places.get(&s.item).copied().unwrap_or((usize::MAX, true)));
        let mut seated = seated.into_iter().peekable();
        for slice in fixed {
            while let Some(before) = seated.next_if(|s| key(s) <= key(&slice)) {
                out.push(before);
            }
            out.push(slice);
        }
        out.extend(seated);
    }
}
