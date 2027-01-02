//! Placement through the existing pagination kernel. Read the solver's
//! slices once, then retain only directly addressable physical fragments.
mod across;
mod balance;
mod bands;
mod between;
pub(super) mod chapter;
mod children;
pub(super) mod comic;
mod cuts;
mod events;
mod facing;
mod fitting;
pub(super) mod fixed;
pub(super) use fixed::exclusions::contour;
mod floats;
mod groups;
mod heading;
mod joints;
mod kept;
mod lead;
mod leaves;
mod leftover;
mod lists;
mod notes;
mod numbering;
mod numbers;
pub(super) mod others;
mod owners;
mod pages;
mod panels;
pub(super) use pages::Pages;
mod pull;
mod region;
mod rejoin;
mod resume;
pub(super) mod returns;
pub(super) mod revision;
mod stretch;
mod tables;
pub(super) mod turns;
mod unwrapped;
use joints::Joint;
pub(super) use lead::introduces;
pub(crate) use numbers::last as last_line_number;
pub(super) use region::{Region, region};
pub(crate) use resume::Tail;
pub(super) use resume::resume;
pub(crate) use stretch::Asks;
use stretch::Steps;
pub(super) use turns::guarded;

use super::inset::Span;
use super::{Content, Control, Item, Numbering, Plan, furniture, objects};
use crate::{
    Column, Composer, Diagnostic, Error, Fragment, Page, PlacedLine, Rect, Result, Stage, Statistics, Transform,
    runtime::Job,
    style::PageBreak,
    vdt::{BlankReason, Influence, LineRole, PageRole, Role},
};
use postext_layout::paginate::*;
use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Debug)]
struct Slice {
    item: usize,
    page: usize,
    column: usize,
    lines: Range<usize>,
    y: f64,
    depth: f64,
    wide: bool,
    before: f64,
    grid_end: bool,
    floating: bool,
}
/// An item and the first of its lines or rows in a slice.
type Key = (usize, usize);

impl Slice {
    fn key(&self) -> Key {
        (self.item, self.lines.start)
    }
}

#[derive(Clone, Copy)]
struct Cut {
    depth: f64,
    natural: f64,
    // A band that was already level only loses the space below its
    // text. A balanced band receives the limit before placing text.
    after_layout: bool,
    // The band ends its section, and no wide block stands under it.
    closing: bool,
    // The cut makes room for a box across the page. The last column may
    // still end above it.
    for_box: bool,
    /// The box of one column that ends the band by going to the next page.
    exit: Option<usize>,
    /// The band had room to fill before it was cut.
    short: bool,
    /// What opens the band. A cut belongs to it and not to the page.
    opens: Option<cuts::Opens>,
}
#[derive(Default)]
struct Pagination {
    slices: Vec<Slice>,
    // Only the chosen cut needs a new, smaller picture. Avoid making
    // every line slice larger for the sake of these sparse objects.
    fitted: BTreeMap<usize, Box<Item>>,
    /// Parts of the tables that were cut between their rows.
    pieces: BTreeMap<Key, Arc<Item>>,
    numbers: BTreeMap<usize, Numbering>,
    // Each closing row belongs to one column band. A spanning
    // item can leave several differently capped bands on one page.
    caps: BTreeMap<(usize, usize), Cut>,
    /// The cuts that the ends of sections would take, asked with their bands
    /// open.
    asked: BTreeMap<usize, cuts::Asked>,
    /// Where the titles right over boxes came to.
    titles: floats::stays::Titles,
    boundaries: BTreeMap<(usize, usize), heading::Boundary>,
    // A heading refund returns the box height, keeping any collapsed
    // space in that column without stretching its last text fragment.
    heading_space: BTreeMap<(usize, usize, usize), f64>,
    // A directive consumes room without increasing the height of
    // either neighbouring fragment. Keep ordinary slices compact.
    gaps: BTreeMap<(usize, usize, usize), f64>,
    // At most the final slice of a callout can have no legal cut.
    // Key by item so float retries and band ordering can move slices.
    callout_excess: BTreeMap<usize, f64>,
    // Only simultaneous continuations need per-stream row positions.
    // Key by item and ordinal so moving a slice preserves the cut.
    streams: BTreeMap<(usize, usize), Span>,
    blanks: Vec<Padding>,
    requested_pages: usize,
    fixed: BTreeMap<usize, (usize, usize)>,
    parts: BTreeMap<usize, (crate::BlockId, Arc<crate::PageStyle>)>,
    space: floats::Space,
}
/// The first of several adjacent parity blanks can inherit a mark from
/// the page after the last one. Group them as the cursor advances. A
/// forced separator starts a new group and stops propagation.
struct Padding {
    pages: Range<usize>,
    reason: BlankReason,
}

impl Pagination {
    /// How many pieces of `item` stand at the end of the text.
    fn standing(&self, item: usize) -> u32 {
        let text = self.slices.iter().rev().filter(|s| !s.floating);
        text.take_while(|s| s.item >= item).filter(|s| s.item == item).count() as u32
    }

    /// How many pieces of its item stand before a slice.
    fn before(&self, s: &Slice) -> u32 {
        if s.lines.start == 0 {
            return 0;
        }
        let end = self.slices.partition_point(|p| p.page <= s.page);
        let text = self.slices[..end].iter().rev().filter(|p| !p.floating);
        let own = text.skip_while(|p| p.item != s.item).take_while(|p| p.item == s.item);
        own.filter(|p| p.lines.start < s.lines.start).count() as u32
    }

    /// What a slice shows: its item, a smaller picture or part of a table.
    fn shown<'a>(&'a self, items: &'a [Item], s: &Slice) -> &'a Item {
        match self.pieces.get(&s.key()) {
            Some(piece) => piece,
            None => self.fitted.get(&s.item).map_or(&items[s.item], Box::as_ref),
        }
    }

    fn stream(&self, s: &Slice) -> Option<&Span> {
        self.streams.get(&(s.item, s.lines.start))
    }

    fn gap(&self, s: &Slice) -> f64 {
        self.gaps.get(&(s.page, s.column, s.item)).copied().unwrap_or(0.)
    }
    // A numbering directive waits through parity blanks. When a
    // composed fence emits several pages, the 1.x boundary is the
    // page the fence leaves occupied after placing all its transfers.
    fn apply_boundaries(&mut self, items: &[Item]) {
        if self.numbers.is_empty() {
            return;
        }
        let mut changes = BTreeMap::new();
        for (start, change) in std::mem::take(&mut self.numbers) {
            let at = self.slices.partition_point(|s| s.page < start);
            // The next chapter goes on from the last page of this one.
            if self
                .slices
                .get(at)
                .is_some_and(|s| change.after.is_some_and(|chapter| items[s.item].id.chapter != chapter))
            {
                continue;
            }
            let text = self.slices.get(at).map_or(usize::MAX, |s| s.page);
            let text = self.parts.range(start..).next().map_or(text, |(&index, _)| text.min(index));
            let mut sheets = self.fixed.range(start..);
            let target = match sheets.next() {
                Some((&index, &(item, _))) if index <= text => {
                    sheets.take_while(|(_, (i, _))| *i == item).last().map_or(index, |(&k, _)| k)
                }
                _ if text != usize::MAX => text,
                _ => continue,
            };
            changes.insert(target, change);
        }
        self.numbers = changes;
    }

    fn insert_blank(&mut self, index: &mut u32, reason: BlankReason) {
        let start = *index as usize;
        *index = index.saturating_add(1);
        let end = *index as usize;
        if let Some(last) = self.blanks.last_mut()
            && last.pages.end == start
            && last.reason == reason
        {
            last.pages.end = end;
        } else {
            self.blanks.push(Padding { pages: start..end, reason });
        }
    }

    // Only headings can propagate state backwards onto parity leaves.
    // Preview the next page without building or emitting that page twice.
    fn inherit_on(
        &self,
        page: &mut Page,
        next: usize,
        from: usize,
        items: &[Item],
        plan: &Plan<'_>,
        chapter: &mut furniture::RunningChapter,
    ) {
        let mut visit = |id, role: &Role| {
            if let Role::Heading(level) = *role {
                if level == 1
                    && let Some(value) = plan.outline.chapters.get(&id)
                {
                    *chapter = value.clone();
                }
                plan.outline.transition(&mut page.section, id, level);
            }
        };
        if let Some(&(i, n)) = self.fixed.get(&next)
            && let Content::Control(Control::Sheets(set)) = &items[i].content
        {
            for f in set.pages[n].fragments.iter() {
                visit(f.block, &f.role);
            }
        } else {
            for s in self.slices[from..].iter().take_while(|s| s.page == next) {
                let item = &items[s.item];
                visit(item.id, &item.role);
            }
        }
    }
}

// A flow column translates the measured paragraph to the page once.
// A composed frame carries line boxes through its inset and frame
// transforms. Keep those rows relative to the final upright line.
#[derive(Clone, Copy)]
pub(super) enum RowOrigin {
    Paragraph,
    Frame,
}

struct Geometry<'a> {
    rows: RowOrigin,
    // The local restart paths only accept plain paragraphs. A full
    // run also has authored heading names to resolve at each boundary.
    chapters: &'a [Arc<crate::ParsedChapter>],
    exercises: Option<&'a crate::exercises::Exercises>,
    styles: &'a crate::Styles,
    // The page on which this run of sheets begins.
    start: usize,
    max_pages: usize,
    levers: &'a stretch::Levers,
    /// How the run meets the ones beside it.
    joint: Joint,
    /// Nothing: a chapter leaves no state to the next one. The sheets of
    /// `fixed` still name it.
    #[expect(dead_code)]
    left: Option<()>,
}

const RUN_LIMIT: usize = 4096;

impl Geometry<'_> {
    /// Whether item `i` is a title that opens its page: with its own break,
    /// or as the first text of the chapter.
    fn opens_page(&self, items: &[Item], i: usize) -> bool {
        use PageBreak::{Even, Odd, Page};
        matches!(items[i].role, Role::Heading(_))
            && (matches!(items[i].style.break_before, Page | Odd | Even)
                || !self.joint.goes_on && items[..i].iter().all(|item| matches!(item.content, Content::Control(_))))
    }
}

/// The section ends before this item.
fn stops(item: &Item) -> bool {
    match &item.content {
        Content::Control(c) => matches!(
            c,
            Control::Part(_)
                | Control::PageFence
                | Control::Leaf
                | Control::Comic { .. }
                | Control::Sheets(_)
                | Control::Break { manual: false, .. }
        ),
        _ => !matches!(item.style.break_before, PageBreak::Auto | PageBreak::Column),
    }
}

fn spaces(item: &Item) -> bool {
    matches!(item.content, Content::Control(Control::Skip(_)))
}

/// Whether a part ends here without a break, so that text goes on under its
/// own.
fn runs_on(plan: &Geometry<'_>, item: &Item) -> bool {
    matches!(item.content, Content::Control(Control::EndPart))
        && plan.styles.settings["parts"]["breakAfter"]["enabled"] == false
}

/// Whether the text stops before this item, the break that a part owes
/// after its end included.
fn halts(plan: &Geometry<'_>, item: &Item) -> bool {
    stops(item) || matches!(item.content, Content::Control(Control::EndPart)) && !runs_on(plan, item)
}

fn ends_band(rest: &[Item]) -> bool {
    rest.iter().find(|i| !spaces(i)).is_none_or(|next| {
        matches!(
            next.content,
            Content::Control(
                Control::Sheets(_) | Control::PageFence | Control::Leaf | Control::Break { manual: false, .. }
            )
        )
    })
}

/// Regular blocks for the flow kernel, and what follows them.
struct BodyRun<'a, 'b> {
    turns: Option<&'a mut turns::Turns<'b>>,
    items: &'a [Item],
    next: Option<&'a Item>,
}

/// Whether nothing but the ends of containers stands in the source between
/// two blocks. A box or a figure that floats from there takes no room, but
/// the space above the second one then comes to a grid line.
fn follows_closely(plan: &Geometry<'_>, before: &Item, item: &Item) -> bool {
    let (from, to) = (before.id, item.id);
    if matches!(before.content, Content::Inset(_)) || from.chapter != to.chapter {
        return true;
    }
    let Some(chapter) = plan.chapters.get(to.chapter) else { return true };
    let kind = |i: usize| chapter.block(i).map(|b| &b.kind);
    // A box takes the place of the first block in it.
    let opens =
        |i: &usize| matches!(item.content, Content::Inset(_)) && matches!(kind(*i), Some(crate::BlockKind::Begin(_)));
    // A resource set in the text goes by the block before its own.
    let own = usize::from(
        matches!(before.content, Content::Display(_))
            && matches!(kind(from.index + 1), Some(crate::BlockKind::Resource(_))),
    );
    let mut between = (from.index + 1 + own..to.index).rev().skip_while(opens).filter_map(kind);
    between.all(|k| matches!(k, crate::BlockKind::End(_)))
}

/// The heads of the columns beside the one that holds a spanning opener,
/// when a heading follows that opener. Distances from the band's top.
#[derive(Clone, Copy, PartialEq)]
struct UnderOpener {
    page: u32,
    band: usize,
    text: f64,
    // The first visible heading. It counts once it stands in the first
    // column.
    level: Option<f64>,
    placed: bool,
}

/// How many short columns a block leaves without a line.
const MOVES: u32 = 4;

#[derive(Default)]
struct Flow {
    cursor: FlowCursor,
    /// Pages of the book before the first one.
    before: u32,
    top: f64,
    band: usize,
    balance: bool,
    external_next: bool,
    following_space: f64,
    heading_follows: bool,
    /// The last item packed and the text after it are both headings.
    heading_run: bool,
    under_opener: Option<UnderOpener>,
    /// The space written under a title across the page. The columns beside
    /// the title do not start under it.
    opener_space: f64,
    opener_snaps: bool,
    /// The open band starts under a page-wide title.
    opener_above: bool,
    /// That title is kept with what follows it.
    opener_keeps: bool,
    deferred_cap: bool,
    closing: bool,
    ints: Vec<u32>,
    dimensions: Vec<f64>,
    openings: Vec<FlowOpening>,
    leads: Vec<FlowLead>,
    joined: Vec<(usize, u32)>,
    groups: Vec<FlowGroup>,
    spaces: Vec<FlowSpace>,
    /// The lists of the run whose space above is told whole ([lists::Gap]).
    lent: Vec<usize>,
    output: FlowRunOutput,
    live: floats::Live,
    /// The run starts again at the head of a page its first item opened.
    reentered: bool,
    /// The band where the author ended a column by hand.
    parted: Option<(usize, usize)>,
    /// A box that breaks, and how many short columns it left with the titles
    /// over it.
    left_short: (usize, u8),
    /// A band may have to be set again.
    replays: bool,
    cutting: cuts::Cutting,
    /// What opened the last band.
    opened: Option<cuts::Opens>,
}
impl Flow {
    /// The marks of the last title across the page. They stay for the text
    /// after it in the chapter.
    fn rest(&mut self) -> [&mut bool; 5] {
        [
            &mut self.opener_above,
            &mut self.opener_keeps,
            &mut self.opener_snaps,
            &mut self.deferred_cap,
            &mut self.reentered,
        ]
    }

    /// The text enters item `i`. The first one of a chapter finds nothing of
    /// the chapter before.
    fn enters(&mut self, items: &[Item], i: usize) {
        let own = items[i].id.chapter;
        let before = items[..i].iter().rev().find(|item| !matches!(item.content, Content::Control(_)));
        if before.is_some_and(|item| item.id.chapter != own) {
            self.rest().into_iter().for_each(|mark| *mark = false);
        }
    }

    fn reserve(&mut self, out: &mut Pagination, entry: (usize, usize), max_pages: usize) -> Result<()> {
        let p = self.cursor.page_index;
        if p as usize >= max_pages {
            return Err(Error::Limit("pages"));
        }
        out.fixed.insert(p as usize, entry);
        self.cursor.page_index = p.checked_add(1).ok_or(Error::Limit("pages"))?;
        Ok(())
    }

    fn level(&self, out: &Pagination, columns: u32, tolerance: f64) -> bool {
        let page = self.cursor.page_index;
        let group = self.group(page);
        let mut bottoms: Vec<_> = (0..columns).map(|c| self.top + group.top(page, c)).collect();
        for slice in self.open_band_of(out) {
            bottoms[slice.column] = bottoms[slice.column].max(slice.y + slice.depth);
        }
        let high = bottoms.iter().copied().fold(0., f64::max);
        bottoms.iter().all(|v| high - v <= tolerance)
    }
    /// Leave a space under the last block of the column, as far as the
    /// column goes. An empty one has nothing to separate. What stands before
    /// item `index`, or is named there, is placed above the space.
    fn skip(
        &mut self,
        amount: f64,
        seats: &floats::Seats<'_>,
        (index, item): (usize, Option<&Item>),
        config: FlowRunConfig,
        out: &mut Pagination,
    ) {
        if self.cursor.blocks_in_col > 0 {
            self.live.start(seats, index, item, &mut self.cursor);
        }
        let c = self.cursor;
        let here = |s: &&Slice| s.page == c.page_index as usize && s.column == c.col_index as usize;
        let Some(last) = out.slices.last().filter(here).filter(|_| c.blocks_in_col > 0) else { return };
        let head = self.group(c.page_index).offset(c.page_index, c.col_index, false) + self.top;
        let foot = self.ends_at((c.page_index, c.col_index, self.band), false, config, out);
        // Objects can leave a cut column no room at all.
        let charge = amount.min(foot - head - c.used_height).max(-c.used_height.max(0.));
        self.cursor.used_height += charge;
        self.opener_space += charge;
        // A block deeper than its column does not count past the foot, however
        // many spaces follow it.
        let charge = if charge > 0. { charge } else { (foot - last.y - last.depth - out.gap(last)).min(0.) };
        if amount > 0. && charge != 0. {
            *out.gaps.entry((last.page, last.column, last.item)).or_default() += charge;
        }
    }

    /// The space above a block that goes on to the column `to` ends the one
    /// before, as far as that column goes.
    fn leaves_space(
        &self,
        amount: f64,
        to: (u32, u32),
        (section, wide): (u32, bool),
        config: FlowRunConfig,
        out: &mut Pagination,
    ) {
        let Some(last) = out.slices.last().filter(|_| amount > 0.) else { return };
        let (key, at) = ((last.page, last.column, last.item), (last.page as u32, last.column as u32));
        if at == to {
            return;
        }
        let band = if at.0 == section { self.band } else { 0 };
        // Titles that were taken back from the column leave it with the rest
        // of what stood over them.
        if out.heading_space.contains_key(&(last.page, band, last.column)) {
            return;
        }
        let foot = self.ends_at((at.0, at.1, band), wide, config, out);
        let charge = amount.min(foot - last.y - last.depth);
        if charge != 0. {
            *out.gaps.entry(key).or_default() += charge;
        }
    }

    /// Where a column of a band ends, from the head of its page: at the cut
    /// of the band, or above what stands at its foot.
    fn ends_at(
        &self,
        (page, column, band): (u32, u32, usize),
        wide: bool,
        config: FlowRunConfig,
        out: &Pagination,
    ) -> f64 {
        let group = self.live.space(page).group(page, band);
        let foot = group.offset(page, column, wide) + group.available(page, column, wide, config.col_height);
        let own = |page| self.cutting.cut.filter(|_| self.cutting.of(page, band));
        let cut = out.caps.get(&(page as usize, band)).map(|c| c.depth).or(own(page as usize));
        cut.map_or(foot, |cut| foot.min(cut))
    }

    /// What the objects on a page leave to the open band.
    fn group(&self, page: u32) -> floats::Group<'_> {
        self.live.space(page).group(page, self.band)
    }

    /// Item `index` is next, and whether it can be cut. Objects that stand before it, or that the
    /// text above names, take the room they find here.
    fn turn(&mut self, seats: &floats::Seats<'_>, index: usize, item: Option<(&Item, bool)>, out: &Pagination) {
        let page = self.cursor.page_index;
        // An object of the text that opened the page keeps its room there when
        // its band is set again.
        let object = |item: &Item| matches!(&item.content, Content::Display(d) if d.floating.is_none());
        let hold = item.filter(|(item, _)| self.reentered && object(item)).map(|(item, _)| item.height());
        self.live.open(seats, page, out.parts.contains_key(&(page as usize)), hold);
        if let Some(item) = item {
            self.live.meets(seats, index, item, &mut self.cursor);
        }
        self.live.start(seats, index, item.map(|i| i.0), &mut self.cursor);
    }

    /// The flow stops before item `index`. No object crosses that point.
    fn close(&mut self, plan: &Geometry<'_>, seats: &floats::Seats<'_>, index: usize) -> Result<()> {
        self.clear(plan, seats, index, true)
    }
    fn clear(&mut self, plan: &Geometry<'_>, seats: &floats::Seats<'_>, index: usize, hugs: bool) -> Result<()> {
        self.live.clear_beside(seats, &mut self.cursor, None);
        if let Some(page) = self.live.close(seats, index, &mut self.cursor, plan.max_pages, hugs) {
            if page as usize >= plan.max_pages {
                return Err(Error::Limit("float pages"));
            }
            self.cursor = FlowCursor { page_index: page, ..FlowCursor::default() };
            self.head_page();
        }
        if self.live.stuck {
            return Err(Error::Layout("note separator and one line exceed a full frame".into()));
        }
        Ok(())
    }

    /// The text goes on at the head of a page, under no title.
    fn head_page(&mut self) {
        (self.top, self.band) = (0., 0);
        (self.opener_above, self.opener_keeps) = (false, false);
    }

    fn page(&mut self, how: PageBreak, force: bool, ncol: u32, out: &mut Pagination) {
        // A break in the text does not leave the page of a part with
        // nothing under its title. The next block takes the one it owes.
        let opening = out.parts.contains_key(&(self.cursor.page_index as usize));
        let text = self.cursor.blocks_in_col != 0 || self.live.occupied(self.cursor.page_index);
        self.turn_page((how, force), (ncol, opening && text), out);
    }

    /// Leave the page, even if it only has the title of a part.
    fn leave(&mut self, how: PageBreak, force: bool, ncol: u32, out: &mut Pagination) {
        let opening = out.parts.contains_key(&(self.cursor.page_index as usize));
        self.turn_page((how, force), (ncol, opening), out);
    }

    fn turn_page(&mut self, (how, force): (PageBreak, bool), (ncol, opening): (u32, bool), out: &mut Pagination) {
        // A break that leaves no text behind opens no page.
        let left = opening || self.cursor.blocks_in_col != 0 || self.cursor.col_index != 0 || self.top != 0.;
        if how != PageBreak::Column && left {
            self.live.broken();
        }
        let ncol = if opening { 1 } else { ncol };
        let occupied = opening
            || self.live.occupied(self.cursor.page_index)
            || self.cursor.blocks_in_col != 0
            || self.cursor.used_height > FIT_EPS
            || self.top != 0.0;
        if how == PageBreak::Column && self.cursor.col_index + 1 < ncol {
            self.cursor = FlowCursor {
                page_index: self.cursor.page_index,
                col_index: self.cursor.col_index + 1,
                ..FlowCursor::default()
            };
            return;
        }
        let mut p = self.cursor.page_index;
        if occupied || self.cursor.col_index != 0 || how == PageBreak::Column {
            p = p.saturating_add(1)
        }
        self.cursor = FlowCursor { page_index: p, ..FlowCursor::default() };
        self.head_page();
        // An opening heading or directive has nothing to separate. A
        // spread can still require a first recto before its left sheet.
        if p > 0 || self.before > 0 {
            if force {
                out.insert_blank(&mut self.cursor.page_index, BlankReason::Forced);
            }
            self.pad(how, out);
        }
    }

    fn pad(&mut self, how: PageBreak, out: &mut Pagination) {
        let p = &mut self.cursor.page_index;
        let recto = (*p + self.before).is_multiple_of(2);
        if how == PageBreak::Odd && !recto || how == PageBreak::Even && recto {
            out.insert_blank(p, BlankReason::Parity);
        }
    }

    fn pack(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        offset: usize,
        config: FlowRunConfig,
        after: Option<&Item>,
    ) -> f64 {
        let grid = config.baseline_grid;
        self.ints.clear();
        self.dimensions.clear();
        self.openings.clear();
        self.leads.clear();
        self.joined.clear();
        self.groups.clear();
        self.spaces.clear();
        self.lent.clear();
        let body = &plan.styles.settings["bodyText"];
        let shrinks = lists::give(plan.styles);
        let headings = &plan.styles.settings["headings"];
        let remainder = headings["columnHeadSpace"] == "remainder";
        let split_by_rules = headings["keepWithNextSplit"] == "rules";
        let short = if body["shortListSplit"] == "avoid" {
            body["shortListMaxItems"].as_u64().unwrap_or(3).min(1_000_000) as usize
        } else {
            0
        };
        let snap_top = body["snapTopToGrid"] == true;
        let formula_snap = plan.styles.settings["math"]["snapTopToGrid"] == true;
        let penalty = |key: &str, or| body[key].as_f64().unwrap_or(or);
        let (widow, orphan, slack) =
            (penalty("widowPenalty", 1000.), penalty("orphanPenalty", 1000.), penalty("slackWeight", 10.));
        let below_inline = (gap_below(plan), plan.styles.page.banded());
        let mut note_head = None;
        let mut foot_rule = 0.;
        let mut gap = None;
        // Rows that keep together go on with the title above them.
        let mut titled = false;
        for (i, item) in items.iter().enumerate() {
            let style = &item.style;
            let next = items.get(i + 1);
            titled = i > 0 && {
                let above = &items[i - 1];
                matches!(above.role, Role::Heading(_)) && above.style.keep_next || titled && groups::same(above, item)
            };
            let over = std::mem::replace(&mut gap, if shrinks { lists::gap(plan, item, next) } else { None });
            let next_heading = next.map_or(self.heading_follows, |n| heading::meets(plan, item, n));
            // Two headings with only fences between them keep one rhythm.
            // The box or the columns that hold the second still count as a
            // block for the other rules, and a box that floats is no less
            // between them.
            // The first row of a generated list can be in the next run
            // when this title spans columns. It still parts two titles.
            let heading_run = heading::runs(plan, item, next.or(after), next_heading);
            self.heading_run = heading_run;
            let head = if let Role::Heading(n) = item.role {
                let b = plan.chapters.get(item.id.chapter).and_then(|c| c.block(item.id.index));
                Some(plan.styles.heading_grid(n, b))
            } else {
                None
            };
            // The gap under an inline resource counts from its foot. The
            // grid snap spends part of it and the rest is owed below.
            let (inline, carry) = (inline(item), owed_below(below_inline, item));
            // The first block of a run already has its own in the cursor.
            let skip = if i > 0 { item.skip } else { 0. };
            // A lever never lowers a resource set in the text. Its gap is
            // the float gap, whatever ends above it.
            let extra = if embedded(item) { 0. } else { plan.levers.above(offset + i) };
            let extra = if over == Some(lists::Gap::Given) { extra + style.before } else { extra };
            let longer = plan.levers.longer(offset + i);
            let keeps = matches!(item.role, Role::Heading(_)) && next.is_some();
            let below = if keeps { heading::space_after(plan, item, next) } else { 0. };
            let kept =
                remainder.then(|| heading::remainder(plan, items, i, (heading_run, self.heading_follows))).flatten();
            let head_space = if matches!(item.role, Role::Note(_)) {
                // Only a trailing run can use the space above the foot for
                // its rule. Intermediate notes may start a column with the
                // next chapter directly below them.
                let (head, tail) = *note_head.get_or_insert_with(|| {
                    let tail = if plan.styles.settings["footnotes"]["chapterEndAlign"] == "text" {
                        items.len()
                    } else {
                        items.iter().rposition(|item| !matches!(item.role, Role::Note(_))).map_or(0, |i| i + 1)
                    };
                    (notes::head(plan.styles), tail)
                });
                if i < tail {
                    head
                } else {
                    foot_rule = head;
                    0.
                }
            } else {
                0.
            };
            let spaced = head_space > 0.
                || style.pull != 0.
                || carry.is_some()
                || extra != 0.
                || longer != 0.
                || skip != 0.
                || below != 0.
                || kept.is_some();
            if spaced {
                self.spaces.push(FlowSpace {
                    block: i,
                    pull: style.pull,
                    carry,
                    extra,
                    longer,
                    skip,
                    below,
                    head: head_space,
                    kept,
                });
            }
            let running = matches!(item.role, Role::Paragraph | Role::Quote);
            // The items of a list may part where a paragraph does not.
            let body = &plan.styles.settings["bodyText"];
            let listed = |rule: &str| !matches!(item.role, Role::ListItem(_)) || body[rule] != false;
            let mut flags = 0;
            for (on, bit) in [
                // Text without a margin of its own follows a negative
                // one from the container above it.
                (!running || style.before > 0., BLK_FLAG_COLLAPSE_TOP_MARGIN),
                (spaced, BLK_FLAG_SPACED),
                (matches!(item.content, Content::Text { .. }), BLK_FLAG_BAND_TEXT),
                (matches!(item.role, Role::Formula | Role::Score), BLK_FLAG_BAND_LEVEL),
                (
                    (matches!(item.role, Role::Heading(_) | Role::Formula | Role::Score)
                        || matches!(item.content, Content::Inset(_)) && item.wrap().is_none())
                        && (i == 0 || follows_closely(plan, &items[i - 1], item)),
                    BLK_FLAG_EXACT_GAP,
                ),
                (item.splittable(), BLK_FLAG_CAN_SPLIT),
                (
                    matches!(&item.content,Content::Display(d) if d.floating.is_none() && d.picture_fit.is_some()),
                    BLK_FLAG_TRY_FIT,
                ),
                (style.orphans > 1 && listed("avoidOrphansInLists"), BLK_FLAG_AVOID_ORPHANS),
                (style.widows > 1 && listed("avoidWidowsInLists"), BLK_FLAG_AVOID_WIDOWS),
                (matches!(item.role, Role::Heading(_)), BLK_FLAG_IS_HEADING),
                // The title looks ahead for the minimum number of body
                // lines. Inline comic strips participate in that rollback.
                // An embedded resource advances independently.
                (
                    style.keep_next || titled && (!matches!(item.role, Role::Figure | Role::Table) || item.is_strip()),
                    BLK_FLAG_KEEP_WITH_NEXT,
                ),
                (style.rows.is_some_and(|r| r.repeats()), BLK_FLAG_REPEAT),
                (
                    gap != Some(lists::Gap::Given) && (style.snap && !heading_run || gap.is_some()),
                    BLK_FLAG_SNAP_TO_GRID,
                ),
                (head.is_some_and(|g| g.regain) && !style.snap && !next_heading, BLK_FLAG_REGAIN_GRID),
                (
                    head.is_some()
                        && next.is_some_and(|n| {
                            matches!(n.role, Role::Paragraph | Role::Quote) && n.style.snap_top.unwrap_or(snap_top)
                        }),
                    BLK_FLAG_NEXT_SNAPS_TOP,
                ),
                (next.is_some() || self.external_next || self.following_space > 0., BLK_FLAG_HAS_NEXT),
                (next_heading, BLK_FLAG_NEXT_IS_HEADING),
                (split_by_rules, BLK_FLAG_KEEP_WITH_NEXT_RULES),
                (
                    match &item.content {
                        Content::HeadingAnchor(_) => false,
                        Content::Inset(frame) => frame.snap_top,
                        _ if matches!(item.role, Role::Formula) => formula_snap,
                        _ => head.map_or_else(
                            || over == Some(lists::Gap::Given) || style.snap_top.unwrap_or(snap_top),
                            |g| g.top || style.band.is_some() && style.snap,
                        ),
                    },
                    BLK_FLAG_SNAP_TOP_TO_GRID,
                ),
            ] {
                if on {
                    flags |= bit
                }
            }
            if shrinks {
                flags |= lists::flags(plan, item);
                // The kernel would keep the space over an item that opens on
                // the grid. Here only the box above stands on it.
                if over == Some(lists::Gap::Given) {
                    flags &= !BLK_FLAG_LIST_OPENS;
                    self.lent.push(i);
                }
            }
            // The threshold is in body lines. Even a one-line successor
            // needs the configured room after a heading in mid-column.
            if let Some(cap) = item.initial() {
                self.openings.push(FlowOpening {
                    block: i,
                    rise: cap.rise,
                    sink: cap.sink as u32,
                    reserve: cap.reserve as u32,
                });
            }
            self.groups.extend(groups::starting(items, i, config.col_height));
            if short > 0 {
                self.groups.extend(groups::short_list(plan, items, i, short, config.col_height, self.leads.last_mut()));
            }
            if let Some(lead) = next.and_then(|next| lead::between(plan, item, next)) {
                self.leads.push(FlowLead { block: i, ..lead });
            }
            if matches!(item.role, Role::Score)
                && let Some((gap, need)) = super::objects::score::kept(plan.styles, plan.chapters, items, i)
            {
                self.leads.push(FlowLead { block: i, gap, need, ..Default::default() });
            }
            if let Content::Text { paragraph, .. } = &item.content {
                let joined = |(_, l): &(u32, &Arc<crate::Line>)| l.joined;
                self.joined.extend((0..).zip(paragraph.lines.iter()).filter(joined).map(|(n, _)| (i, n)));
            }
            let minimum = plan.styles.body.widows.max(1).max(next.and_then(Item::initial).map_or(1, |cap| cap.sink));
            self.ints.extend_from_slice(&[
                item.lines() as u32,
                flags,
                style.widows as u32,
                style.orphans as u32,
                minimum as u32,
                0,
            ]);
            let height = if matches!(item.content, Content::HeadingAnchor(_)) { 0. } else { item.height().max(0.005) };
            self.dimensions.extend_from_slice(&[
                height,
                if over.is_some() { 0. } else { style.before },
                match carry {
                    _ if gap == Some(lists::Gap::Kept) => lists::kept(item, next.unwrap(), grid),
                    Some(_) if !inline => 0.,
                    _ if running => style.after,
                    _ => style.after.max(0.),
                },
                widow,
                orphan,
                slack,
            ]);
            debug_assert!(grid.is_finite());
        }
        foot_rule
    }

    /// Whether a page-wide box fits under the band it closes, with the
    /// least text that may stand below it.
    fn frame_fits(&self, plan: &Geometry<'_>, item: &Item, (foot, spacing): (f64, f64), room: f64, grid: f64) -> bool {
        let up = |v: f64| panels::snap(v, grid);
        let body = &plan.styles.body;
        let lines = body.widows.max(1) as f64;
        let after =
            if matches!(item.content, Content::Display(_)) { embed_gap(plan, item) } else { item.style.after.max(0.) };
        let end = up(foot) + up(spacing + item.height() + after) + lines * body.text.leading;
        // One that may be cut also stands flush with the foot.
        let flush = matches!(&item.content, Content::Inset(frame) if !frame.keep);
        end <= room + 0.01 || flush && up(foot) + up(spacing + item.height()) <= room + 0.01
    }

    /// The gap under a picture across the page, and the least text there.
    fn least_below(&self, plan: &Geometry<'_>, item: &Item) -> f64 {
        let body = &plan.styles.body;
        embed_gap(plan, item) + body.widows.max(1) as f64 * body.text.leading
    }

    /// A picture with a safe area can lose what lies outside it to fit.
    fn crops(&self, plan: &Geometry<'_>, item: &Item, (foot, spacing): (f64, f64), floor: f64) -> bool {
        let Content::Display(d) = &item.content else { return false };
        let grid = plan.styles.body.text.leading;
        let free = floor - panels::snap(foot, grid) - self.least_below(plan, item);
        let room = ((free + 0.01) / grid).floor() * grid - spacing;
        d.picture_fit.as_ref().is_some_and(|p| matches!(p.trial(d, room), Ok(Some(_))))
    }

    /// How far the text of a band starts under the title that opens it. The
    /// first column holds the title, so its lines count from there.
    fn under_title(&self, page: u32, begins: FlowCursor, out: &Pagination) -> f64 {
        if begins.blocks_in_col == 0 {
            return 0.;
        }
        let mut slices = out.slices.iter().rev().take_while(|s| s.page == page as usize);
        slices.find(|s| s.wide && !s.floating).map_or(0., |s| self.top - s.y)
    }

    fn run(
        &mut self,
        plan: &Geometry<'_>,
        run: BodyRun<'_, '_>,
        (offset, continuation): (usize, usize),
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
    ) -> Result<usize> {
        let BodyRun { items, next, mut turns } = run;
        if let Some(t) = turns.as_deref_mut() {
            t.forget(offset + usize::from(continuation > 0));
        }
        let section = self.cursor.page_index;
        self.open_band(plan, seats, (offset, cuts::Row::Line(continuation)), items[0].id.chapter, out);
        let opening =
            out.parts.get(&(section as usize)).map(|(_, s)| s.writing.depth(s.content_area(section as usize)));
        let wide = items[0].style.span
            && opening.is_none()
            && (plan.styles.page.banded() || out.boundaries.contains_key(&(section as usize, self.band)));
        let inline = |item: &Item| matches!(&item.content, Content::Display(d) if d.floating.is_none());
        let hold = std::mem::take(&mut self.reentered) && continuation == 0 && inline(&items[0]);
        if let Some(t) = turns.as_deref() {
            t.others.part.set(opening.map(|_| section));
        }
        self.live.open(seats, section, opening.is_some(), hold.then(|| items[0].height()));
        self.live.enter(seats, section, self.band, self.top, false);
        if wide {
            self.live.cut_at(None, false);
        }
        self.ground(plan, offset);
        let mut live = std::mem::take(&mut self.live);
        let deferred = !wide && std::mem::take(&mut self.deferred_cap);
        let visit = if deferred { balance::Visit::Late } else { balance::Visit::First };
        let foot_rule = self.pack(plan, items, offset, config, next);
        // A box or a group of columns is a run of its own.
        let last = items.len() - 1;
        let boxed = next.filter(|n| matches!(n.content, Content::Inset(_)));
        if let Some(lead) = boxed.and_then(|next| lead::between(plan, &items[last], next)) {
            self.leads.push(FlowLead { block: last, ..lead });
        }
        if continuation > 0 {
            let total = turns.as_ref().and_then(|v| v.length(offset)).unwrap_or(self.ints[0] as usize);
            self.ints[0] = total.checked_sub(continuation).filter(|n| *n > 0).ok_or(Error::InvalidPosition)? as u32;
            // The kernel sees a first part here. The snap of a list tail
            // belongs to a block that was never split.
            self.ints[1] &= !(BLK_FLAG_SNAP_TO_GRID | BLK_FLAG_SPACED);
            // A new batch may begin in the middle of a note. Keep
            // only the reservation that repeats on a new column.
            let mut head = 0.;
            if let Some(s) = self.spaces.first_mut().filter(|s| s.block == 0 && s.head > 0.) {
                head = s.head;
                *s = FlowSpace { head, ..Default::default() };
                self.ints[1] |= BLK_FLAG_SPACED;
            }
            self.dimensions[2] = items[0].style.after;
            // Do not invoke the kernel's emergency first-block split
            // when only an indivisible widow/orphan tail remains, unless no
            // column can hold it with the notes that it calls.
            let first = &items[0].style;
            let broken = events::lines(items, offset, turns.as_deref())(offset);
            let notes = seats.called_from(offset, broken, continuation);
            if head + self.ints[0] as f64 * items[0].height() + notes <= config.col_height + FIT_EPS
                && (self.ints[0] as usize) < first.orphans.max(1) + first.widows.max(1)
            {
                self.ints[1] &= !BLK_FLAG_CAN_SPLIT;
            }
            self.dimensions[1] = 0.;
            self.openings.retain(|cap| cap.block != 0);
            self.leads.retain(|lead| lead.block != 0 || !lead.whole);
            if matches!(items[0].role, Role::ListItem(_)) {
                self.groups.retain(|group| group.first != 0);
            }
            // The kernel counts the lines that are left.
            self.joined.retain(|&(i, n)| i != 0 || n as usize > continuation);
            for (_, n) in self.joined.iter_mut().take_while(|(i, _)| *i == 0) {
                *n -= continuation as u32;
            }
        }
        let mut cfg = config;
        let mut begins = self.cursor;
        // Depth kept under a picture that is cropped to stay here.
        let mut below = 0.;
        if !wide && continuation == 0 && lists::seated(plan, &items[0]) && begins.blocks_in_col > 0 {
            let used_height = panels::origin(begins, self.dimensions[1], true, config.baseline_grid);
            begins = FlowCursor { used_height, pending_spacing: 0., exact_spacing: None, ..begins };
            self.dimensions[1] = 0.;
        }
        if wide {
            // A spanning embed owes its gap to the band below it.
            self.ints[1] &= !BLK_FLAG_SPACED;
            if matches!(items[0].content, Content::Display(_)) {
                self.dimensions[2] = 0.;
            }
            // What the column of floats holds stays above the cut too.
            let group = live.space(section).group(section, self.band);
            let beside = seats.side_foot(section, self.band);
            if begins.col_index != 0 || begins.blocks_in_col != 0 || beside.is_some() {
                let max = out
                    .slices
                    .iter()
                    .rev()
                    .take_while(|s| s.page == section as usize)
                    .map(|s| s.y + s.depth + out.gap(s))
                    .chain((0..config.cols_per_page).map(|c| self.top + group.top(section, c)))
                    .chain(beside)
                    .fold(self.top, f64::max)
                    - group.offset(section, 0, true);
                self.top = 0.;
                begins = FlowCursor {
                    page_index: section,
                    used_height: max,
                    blocks_in_col: 1,
                    pending_spacing: self.cursor.pending_spacing,
                    exact_spacing: self.cursor.exact_spacing,
                    ..FlowCursor::default()
                };
            }
            // Right under another one it stands on an empty band.
            let bare = begins.blocks_in_col == 0 && self.top > 0.;
            if crosses(&items[0]) && (begins.blocks_in_col > 0 || bare) {
                let group = live.space(section).group(section, self.band);
                let head = group.offset(section, 0, true);
                // The band closes on the grid of the page.
                if !bare {
                    begins.used_height = panels::snap(head + begins.used_height, config.baseline_grid) - head;
                }
                let room = head + group.available(section, 0, true, config.col_height);
                let spacing = if bare { 0. } else { self.cursor.pending_spacing.max(items[0].style.before) };
                let foot = (if bare { self.top } else { head + begins.used_height }, spacing);
                if self.frame_fits(plan, &items[0], foot, room, config.baseline_grid) {
                } else if self.crops(plan, &items[0], foot, room) {
                    below = self.least_below(plan, &items[0]);
                } else {
                    self.top = 0.;
                    begins = FlowCursor { page_index: section + 1, ..FlowCursor::default() };
                }
            }
            cfg.cols_per_page = 1;
            // The run is measured from the head of the page again.
            live.enter(seats, section, self.band, self.top, false);
        }
        // At the head of another column under a design, a heading
        // takes the same top as the first visible one below the title.
        // Text starts below the margin of the design.
        if !wide
            && begins.blocks_in_col == 1
            && (begins.trailing_headings == 1 || self.opener_above)
            && self.top > 0.
            && begins.col_index == 0
            && cfg.cols_per_page > 1
            && live.space(section).group(section, self.band).occupancy(section, cfg.cols_per_page).extra == 0.
        {
            let snapped = |at: f64, on: bool| {
                if on && cfg.baseline_grid > 0. {
                    ((at - 0.01) / cfg.baseline_grid).ceil() * cfg.baseline_grid
                } else {
                    at
                }
            };
            let foot = begins.used_height;
            let space = if self.opener_above { self.opener_space } else { 0. };
            let level = foot + begins.owed(true).max(self.dimensions[1]);
            self.under_opener = Some(UnderOpener {
                page: section,
                band: self.band,
                text: snapped(foot - space + begins.pending_spacing, self.opener_snaps),
                level: (matches!(items[0].role, Role::Heading(_)) && !items[0].style.hidden)
                    .then(|| snapped(level, self.ints[1] & BLK_FLAG_SNAP_TOP_TO_GRID != 0)),
                placed: false,
            });
        }
        let under = self.under_opener.filter(|u| !wide && (u.page, u.band) == (section, self.band));
        let pushed = plan.levers.heads(offset..offset + items.len(), out);
        let mut trials = fitting::Trials::default();
        let rewinds = RefCell::new(Vec::new());
        let others = turns.as_deref().map(|t| t.others);
        let column = Cell::new((section, 0));
        let stops = self.closing
            || next.map_or(!plan.joint.broken, |n| {
                !matches!(n.style.break_before, PageBreak::Auto | PageBreak::Column)
                    || match &n.content {
                        Content::Control(Control::EndPart) => !runs_on(plan, n),
                        Content::Control(c) => matches!(c, Control::Part(_) | Control::Comic { .. }),
                        _ => false,
                    }
            });
        // A cut made for the box leaves the foot of the page to it. A figure
        // still goes there under the cut of a closing band.
        let over_box =
            !self.cutting.closes() && next.is_some_and(|n| n.style.span && matches!(n.content, Content::Inset(_)));
        let mark = live.mark(seats);
        // The column that holds the title across the page counts as a whole
        // one: a title under nothing but titles has no better place.
        let stays = Cell::new(false);
        // Whether the first title under it is still taken to stand there.
        let beside = Cell::new(true);
        // Whether the columns beside the title begin at their very head.
        let bare = Cell::new(false);
        // What the feet of the page hold before the band is set.
        let taken = live.space(section).group(section, 0).occupancy(section, cfg.cols_per_page).foot;
        let reached = RefCell::new(None::<events::Reached>);
        // A block leaves only so many short columns empty.
        let tired = self.left_short == (offset, MOVES as u8);
        let mut solve = |cap: f64, buf: &mut FlowRunOutput, record: bool, live: &mut floats::Live| {
            let mut undone = rewinds.borrow_mut();
            if record {
                undone.clear();
            }
            // A trial closing band is measured from the top of each
            // column. A top float spends part of that trial height.
            live.back(&mark);
            if !wide {
                live.cut_at((cap < cfg.col_height).then_some(cap + self.top), over_box);
            }
            // Under a cut the columns are short, not the page. A block that
            // may not be divided there goes on instead of being forced.
            let cut = !wide && opening.is_none() && cap < cfg.col_height - below;
            let columns = if cut { cfg.cols_per_page } else { 0 };
            let frames =
                (0..columns).map(|column| FlowFrame { page: section, column, height: cap }).collect::<Vec<_>>();
            let following = FlowRunConfig { col_height: if cut { cfg.col_height } else { cap }, ..cfg };
            let first =
                opening.map_or(following, |height| FlowRunConfig { cols_per_page: 1, col_height: height, ..cfg });
            if let Some(t) = turns.as_deref_mut() {
                t.begin();
            }
            facing::paginate(
                plan.styles.page.before,
                FlowBlocks { count: items.len(), ints: &self.ints, dimensions: &self.dimensions },
                FlowPages { first, following },
                begins,
                buf,
                FlowTrial {
                    limits: FlowLimits {
                        frames: &frames,
                        openings: &self.openings,
                        leads: &self.leads,
                        joined: &self.joined,
                        groups: &self.groups,
                    },
                    measure: &mut |index, room| {
                        let other = others.filter(|_| !wide).and_then(|o| o.at(offset + index, column.get()));
                        trials.measure(other.map_or(&items[index], |o| o), index, room)
                    },
                },
                FlowEdges {
                    heading_start: under.and_then(|u| u.level).filter(|_| beside.get()),
                    text_start: under.map(|u| u.text).filter(|_| !bare.get()),
                    heading_placed: under.is_some_and(|u| u.placed),
                    following_space: self.following_space,
                    spaces: &self.spaces,
                    heads: &pushed,
                    // A trial cut keeps the overrun, which is how the
                    // margin of its last block reaches the next band.
                    keep_foot: cap >= cfg.col_height,
                    facing: plan.styles.settings["headings"]["keepWithNextSpread"] == true,
                    whole: if wide || cut || stays.get() || tired { 0. } else { config.col_height },
                },
                &mut events::Events {
                    live,
                    seats,
                    items,
                    offset,
                    continuation,
                    section,
                    wide,
                    first: if opening.is_some() { f64::INFINITY } else { config.col_height - self.top },
                    whole: config.col_height,
                    foot_rule,
                    level: cut || opening.is_some(),
                    opener: self.opener_above,
                    blocks: &self.ints,
                    spaces: &self.spaces,
                    next,
                    turns: turns.as_deref_mut(),
                    rewinds: record.then_some(&mut *undone),
                    column: &column,
                    facing: (plan.styles.settings["headings"]["keepWithNextSpread"] == true)
                        .then_some(cfg.cols_per_page),
                    written: 0.,
                    reached: &reached,
                    lent: lists::Lent {
                        items: &self.lent,
                        grid: cfg.baseline_grid,
                        frames: &frames,
                        depths: [first.col_height, following.col_height],
                        at: Cell::default(),
                    },
                },
            );
        };
        // A line of the band can be a part of a table deeper than the column.
        // A cut below the foot would send it on from page to page for ever.
        let cut = self.cutting.cut.filter(|_| !wide);
        let limit = cut.map_or(cfg.col_height - below, |cut| (cut - self.top).min(cfg.col_height));
        solve(limit, &mut self.output, true, &mut live);
        let titles = begins.trailing_headings > 0 && begins.trailing_headings == begins.blocks_in_col;
        if self.output.blocks_consumed == 0 && titles && !wide && self.opener_above {
            stays.set(true);
            solve(limit, &mut self.output, true, &mut live);
        }
        let first = self.output.slices_u32.first_chunk().map(|at: &[u32; 4]| (at[2], at[3]));
        if under.is_some_and(|u| !u.placed && u.level.is_some()) && first.is_some_and(|at| at != (section, 0)) {
            // It leaves the other columns nothing to be level with.
            beside.set(false);
            solve(limit, &mut self.output, true, &mut live);
        }
        // A cut may leave a column just the block that opens it. The space
        // beside the title gives way, and the block does not leave the band.
        if let Some(space) = under.filter(|_| cut.is_some()).map(|u| u.text) {
            let slices = self.output.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
            let at = slices.iter().position(|s| s[2] != section);
            let empty = at.is_none_or(|at| at == 0 || slices[at - 1][3] + 1 < cfg.cols_per_page);
            let whole = |i: &&Item| matches!(i.role, Role::Heading(_)) || !matches!(i.content, Content::Text { .. });
            let next = at.map(|at| &items[slices[at][0] as usize]).filter(whole);
            let depth = next.map(|i| i.height() * i.lines() as f64);
            if empty && depth.is_some_and(|depth| depth <= limit + 0.01 && depth + space > limit + 0.01) {
                beside.set(false);
                bare.set(true);
                solve(limit, &mut self.output, true, &mut live);
            }
        }
        let depth = |page: u32, column: u32| {
            let here = page == section;
            let group = live.space(page).group(section, self.band);
            let height = group.available(page, column, false, config.col_height);
            let height = group.above(self.cutting.cut.filter(|_| here), height, page, column);
            height - if here { self.top } else { 0. }
        };
        let levels = plan.styles.page.balance && cfg.cols_per_page > 1 && self.replays;
        // The page of a part has one column, and the text goes on from it to
        // pages that a box can leave.
        if !wide
            && let Some(at) = [
                tables::moved(items, &self.output, config, depth).filter(|_| opening.is_none()),
                panels::left(items, &self.output, cfg.cols_per_page).filter(|_| levels),
            ]
            .into_iter()
            .flatten()
            .min()
        {
            // Titles that begin the run stay where the box was reached, with
            // the objects that took their places on the way.
            if items[..at].iter().all(|i| matches!(i.role, Role::Heading(_))) {
                // They can have left the page of the run already.
                let places = self.output.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
                let last = places.iter().rfind(|place| (place[0] as usize) < at);
                let page = last.map_or(section, |place| place[2]);
                *reached.borrow_mut() = Some(events::Reached { block: at, page, found: None });
                solve(limit, &mut self.output, true, &mut live);
            }
            let found = reached.take().and_then(|r| r.found);
            // The text before it is set again without what follows.
            let Some((cursor, there)) = found else {
                live.back(&mark);
                self.live = live;
                self.reentered = hold;
                self.deferred_cap = deferred;
                let run = BodyRun { items, next, turns };
                return self.run_up_to(plan, (run, at), (offset, continuation), config, seats, out);
            };
            live.back(&there);
            let places = self.output.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
            let kept = places.iter().take_while(|place| (place[0] as usize) < at).count();
            self.output.slices_u32.truncate(kept * SLICE_U32_STRIDE);
            self.output.slices_f64.truncate(kept * SLICE_F64_STRIDE);
            self.output.blocks_consumed = at as u32;
            self.output.cursor = cursor;
            (self.heading_follows, self.external_next) = (false, true);
            (self.closing, self.balance) = (false, false);
        }
        if self.output.blocks_consumed == 0 {
            if let Some(t) = turns.as_deref_mut() {
                t.check()?;
            }
            return Err(Error::Layout("flow kernel could not advance".into()));
        }
        if lists::give(plan.styles) {
            lists::part(plan, items, &mut self.output, config.baseline_grid);
        }
        // The page a title opens leaves a level band behind too.
        let ends = self.closing || next.is_some_and(|n| halts(plan, n));
        if !wide
            && opening.is_none()
            && cfg.cols_per_page > 1
            && self.balance
            && plan.levers.caps.is_none()
            && !self.cutting.settled
            && !(plan.levers.open && ends)
            && !plan.levers.asked.contains_key(&(offset + items.len()))
            && !live.shaped(section, self.band)
            && begins.used_height <= 0.
            && (begins.blocks_in_col == 0 || (begins.blocks_in_col == 1 && self.top > 0.))
            && begins.col_index == 0
            && self.output.cursor.page_index == section
            && !items.is_empty()
        {
            let key = (section as usize, self.band);
            let natural =
                self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter().map(|s| s[0] + s[3]).fold(0., f64::max)
                    + self.top;
            self.cutting.settled = true;
            {
                let index = offset + items.len();
                let whole = self.output.blocks_consumed as usize == items.len();
                if whole {
                    live.end_run(seats, index, next, stops, &mut self.output.cursor);
                }
                let mut homes = live.here(seats);
                homes.extend(live.homes(seats, self.output.cursor));
                let heads = live.outcome(seats, &homes, cfg.cols_per_page).heads;
                let short = ends && {
                    let mut columns = vec![balance::End::default(); cfg.cols_per_page as usize];
                    let page = &plan.styles.page;
                    let height = page.writing.depth(page.content_area(section as usize)) - self.top;
                    let group = live.space(section).group(section, self.band);
                    let places = self.output.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
                    for (at, depths) in places.iter().zip(self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0) {
                        let boxed = matches!(items[at[0] as usize].content, Content::Inset(_));
                        let foot = heads[at[3] as usize] + depths[0] + depths[2];
                        let room = height - group.foot(section, at[3]) - foot;
                        columns[at[3] as usize] = balance::End { text: true, boxed, room };
                    }
                    balance::short(&columns, cfg.baseline_grid)
                };
                // The space over titles that went on to the next column counts
                // in the one they left.
                let mut owed = vec![0.; cfg.cols_per_page as usize];
                for event in rewinds.borrow().iter().filter(|e| e.page == section) {
                    owed[event.column as usize] = event.spacing;
                }
                // So does what a column holds of the space before the block that
                // opens the next one.
                {
                    let group = live.space(section).group(section, self.band);
                    let places = self.output.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
                    let depths = self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0;
                    for (i, at) in places.iter().enumerate().skip(1) {
                        let (last, skip) = (places[i - 1], items[at[0] as usize].skip);
                        if skip > 0. && at[4] == 0 && last[2] == section && last[3] != at[3] {
                            let room = group.available(section, last[3], false, cfg.col_height) - self.top;
                            let depth = depths[i - 1];
                            // The space that a title left has it already.
                            let owed = &mut owed[last[3] as usize];
                            *owed = owed.max(skip.min(room - depth[0] - depth[3]));
                        }
                    }
                }
                if ends && let Some(level) = balance::level(&self.output, cfg, (&heads, &owed), live.crowded()) {
                    if let Some(cap) = level {
                        live.cut_at(Some(cap + self.top), false);
                        out.caps.insert(
                            key,
                            Cut {
                                depth: cap + self.top,
                                natural,
                                after_layout: true,
                                closing: true,
                                for_box: false,
                                exit: None,
                                short,
                                opens: self.cutting.opens(),
                            },
                        );
                    }
                } else {
                    let mut reserved =
                        live.space(section).group(section, self.band).closing_occupancy(section, cfg.cols_per_page);
                    reserved.min_height = live.bare_head();
                    reserved.crowded = live.crowded();
                    if reserved.crowded {
                        reserved.foot = seats.foot(section).max(taken);
                    }
                    // Nothing across the page can stand at a cut below it.
                    let across = live.space(section).foot_across(section);
                    reserved.foot = reserved.foot.max(across);
                    // The cut counts from the head of the band.
                    reserved.foot += self.top;
                    let settled = live.mark(seats);
                    let frames = plan.styles.page.frames(section as usize, plan.styles.body.rtl);
                    let widths = frames.iter().map(|f| plan.styles.page.writing.measure(*f)).collect::<Vec<_>>();
                    let widths = Some(widths).filter(|w| w.iter().any(|x| (x - w[0]).abs() > 0.5));
                    let pitch = balance::pitch(&self.output, items, plan.styles, cfg.baseline_grid);
                    let origin = if pitch == cfg.baseline_grid { 0. } else { self.under_title(section, begins, out) };
                    let cap = balance::cap(
                        &self.output,
                        (cfg, pitch, origin),
                        items,
                        &mut |h, probe| {
                            solve(h, &mut probe.run, false, &mut live);
                            let mut cursor = probe.run.cursor;
                            live.end_run(seats, index, next, stops, &mut cursor);
                            probe.outcome = live.outcome(seats, &homes, cfg.cols_per_page);
                        },
                        reserved,
                        balance::Columns {
                            heads: &heads,
                            owed: &owed,
                            titled: self.opener_above && self.opener_keeps && begins.blocks_in_col > 0,
                            first_offset: begins.used_height,
                            widths: widths.as_deref(),
                            added: &|block, piece, before| {
                                let piece = piece + if block == 0 { out.standing(offset) } else { 0 };
                                plan.levers.added(offset + block, piece, before)
                            },
                        },
                        visit,
                    );
                    self.cutting.sought |= cap.is_some();
                    if let Some(cap) = cap {
                        solve(cap, &mut self.output, true, &mut live);
                        live.end_run(seats, index, next, stops, &mut self.output.cursor);
                        out.caps.insert(
                            key,
                            Cut {
                                depth: cap + self.top,
                                natural,
                                after_layout: false,
                                closing: ends,
                                for_box: false,
                                exit: None,
                                short,
                                opens: self.cutting.opens(),
                            },
                        );
                    } else {
                        live.back(&settled);
                    }
                }
            }
        }
        trials.check()?;
        if let Some(t) = turns.as_deref_mut() {
            t.check()?;
        }
        if self.cutting.cut.is_some() && !wide && self.output.cursor.page_index != section {
            // The cut does not hold the band.
            self.live = live;
            self.cursor = self.output.cursor;
            return Ok(self.output.blocks_consumed as usize);
        }
        for event in rewinds.into_inner() {
            let band = if event.page == section { self.band } else { 0 };
            out.heading_space.insert((event.page as usize, band, event.column as usize), event.spacing);
        }
        let consumed = self.output.blocks_consumed as usize;
        if let Some(u) = self.under_opener.as_mut().filter(|u| under.is_some() && !u.placed) {
            u.placed = true;
            if self.output.slices_u32.get(3) != Some(&0) {
                u.level = None;
            }
        }
        self.live = live;
        let mut last_page = section as usize;
        let shrinks = lists::give(plan.styles);
        let mut under = None;
        let slots = self.output.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
        for (at, (loc, geo)) in
            slots.iter().zip(self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter()).enumerate()
        {
            let p = loc[2] as usize;
            if p >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            let start = loc[4] as usize;
            let index = loc[0] as usize;
            let other = turns.as_deref().filter(|_| !wide).and_then(|t| t.chosen(offset + index));
            let item = other.map_or(&items[index], |o| o);
            // Re-enter only the last sheet. A paragraph crossing its
            // boundary keeps the already committed lines and drop cap
            // on the previous sheet. Reconstruct the tail's source
            // ordinals after solving the closing band.
            if !wide
                && self.replays
                && cfg.cols_per_page > 1
                && p != last_page
                && loc[2] == self.output.cursor.page_index
            {
                if start == 0 && index > 0 {
                    self.leaves_space(items[index].skip, (loc[2], loc[3]), (section, wide), config, out);
                }
                // The columns that the block left without a line.
                if start == 0 && matches!(items[index].role, Role::Heading(_)) {
                    let columns = cfg.cols_per_page;
                    let from = if at > 0 { slots[at - 1] } else { [0, 0, section, begins.col_index, 0, 0, 0] };
                    let moves = ((loc[2] - from[2]) * columns + loc[3]).saturating_sub(from[3] + 1);
                    // The last one can be on this page, which is set again.
                    let left = if moves > MOVES { moves } else { moves - loc[3].min(moves) };
                    self.left_short = (offset + index, left.min(MOVES) as u8);
                }
                self.cursor = FlowCursor { page_index: loc[2], ..FlowCursor::default() };
                self.head_page();
                self.live.reopen();
                self.reentered = true;
                self.cutting = self.cutting.reentered();
                let start = if index == 0 { start + continuation } else { start };
                // Discard observations for the sheet being replayed.
                for c in 0..cfg.cols_per_page {
                    out.heading_space.remove(&(p, 0, c as usize));
                }
                // Titles meet the objects of the page before what is under them.
                let titles =
                    matches!(items[index].role, Role::Heading(_)) && items[index].style.break_before == PageBreak::Auto;
                if start == 0 && (titles || !seats.active()) {
                    self.reentered &= seats.active();
                    return Ok(index);
                }
                let count = self.run(
                    plan,
                    BodyRun { items: &items[index..], next, turns },
                    (offset + index, start),
                    config,
                    seats,
                    out,
                )?;
                return Ok(index + count);
            }
            if loc[6] & SLICE_FLAG_FITTED != 0 {
                out.fitted.insert(offset + index, trials.take(index, geo[2])?);
            } else if let Some(other) = other {
                let first = start + if index == 0 { continuation } else { 0 };
                out.pieces.insert((offset + index, first), other.clone());
            }
            let top = if p == section as usize { self.top } else { 0.0 };
            let group = self.live.space(loc[2]).group(section, self.band);
            // The first illustration after an otherwise empty forced break
            // is its own anchor. Keep its float identity and physical height
            // even though the body paginator supplied its sheet.
            let isolated = matches!(&item.content, Content::Display(d)
                if d.floating.is_some() && matches!(d.object.as_deref(), Some(crate::vdt::Object::Image(_) | crate::vdt::Object::Comic(_))));
            if let Content::Inset(frame) = &item.content {
                // Short boxes, including empty and single-child frames,
                // travel through the ordinary column packer.
                let free = group.available(loc[2], loc[3], wide, cfg.col_height);
                let room = free - top - geo[0];
                let natural = frame.depth(0..frame.rows());
                if natural > room + FIT_EPS {
                    out.callout_excess.insert(offset + index, natural - room);
                }
            }
            // What the space of the list below added is no part of a block.
            let above = if shrinks { lists::gap(plan, item, items.get(index + 1)) } else { None };
            let first = loc[6] & SLICE_FLAG_FIRST_IN_COL != 0;
            let last = slots.get(at + 1).is_none_or(|n| (n[2], n[3]) != (loc[2], loc[3]));
            let bare = above.is_some() && !matches!(item.content, Content::Inset(_));
            let own = lists::own(item, geo, config.baseline_grid);
            let foot = if bare || above.is_some() && last { own } else { geo[3] };
            let depth = match &item.content {
                Content::Designed(head) => {
                    // Pagination retains the full claim. Only the
                    // published fragment is tied to this frame's foot.
                    let free = group.available(loc[2], loc[3], wide, cfg.col_height);
                    head.claimed_depth(geo[3], (free - top - geo[0]).max(0.))
                }
                Content::Inset(_) if items[index].style.snap => {
                    let mut free = group.available(loc[2], loc[3], wide, cfg.col_height);
                    if !wide && p == section as usize {
                        // Nor does the padding pass the cut of the band.
                        let cut = out.caps.get(&(p, self.band)).map(|c| c.depth).or(self.cutting.cut);
                        free = group.above(cut, free, loc[2], loc[3]);
                    }
                    // The ink owns its full depth. Only trim grid padding.
                    foot.min((free - top - geo[0]).max(geo[2]))
                }
                _ if isolated => item.height(),
                Content::HeadingAnchor(_) if item.style.opens_band.is_some() => 0.,
                // Text that no column can hold ends with its lines.
                _ if !wide
                    && loc[4] == 0
                    && loc[5] as usize == item.lines()
                    && geo[2] > group.available(loc[2], loc[3], wide, cfg.col_height) + FIT_EPS =>
                {
                    geo[2]
                }
                _ => foot,
            };
            if start == 0 && index > 0 {
                self.leaves_space(items[index].skip, (loc[2], loc[3]), (section, wide), config, out);
            }
            let sunk = if first && matches!(item.content, Content::Inset(_)) && item.wrap().is_some() {
                let band = if p == section as usize { self.band } else { 0 };
                self.live.space(loc[2]).sunk.get(&(loc[2], band, loc[3])).copied().unwrap_or(0.)
            } else {
                0.
            };
            let lent = self.lent.binary_search(&index).is_ok();
            let mut before = geo[1] + std::mem::take(&mut under).filter(|_| start == 0 && !first).unwrap_or(0.);
            // Under a wrapped box at the head of its column a list is still
            // the first block, with what brings the box to the grid above it.
            if shrinks && start == 0 && (at == 0 && !first || first && lent) {
                before = lists::owed(
                    &out.slices,
                    (offset + index, p, loc[3] as usize),
                    before,
                    top + geo[0] + group.offset(loc[2], loc[3], wide),
                );
            }
            out.slices.push(Slice {
                item: offset + index,
                page: p,
                column: loc[3] as usize,
                lines: match &item.content {
                    Content::Inset(frame) => 0..frame.rows(),
                    _ => {
                        let base = if index == 0 { continuation } else { 0 };
                        start + base..loc[5] as usize + base
                    }
                },
                y: {
                    let origin = top + geo[0] + group.offset(loc[2], loc[3], wide) + sunk;
                    if isolated {
                        floats::isolated_foot(&items[index], cfg, plan.styles.page.content_area(p).y)
                            .map_or(origin, |foot| origin.max(foot))
                    } else {
                        origin
                    }
                },
                // Such space stands between the two blocks.
                before,
                grid_end: (loc[6] & SLICE_FLAG_SNAPPED != 0 || above.is_some() && last)
                    && (item.style.snap || !bare)
                    && depth == foot
                    // The end of a list that gave space leaves the grid.
                    && !(self.ints[index * BLOCK_U32_STRIDE + 1] & BLK_FLAG_LIST != 0
                        && lists::raised(top + geo[0] + depth, config.baseline_grid)),
                floating: isolated,
                depth,
                wide,
            });
            under = bare.then(|| geo[3] - own);
            last_page = p;
        }
        self.cursor = self.output.cursor;
        if last_page != section as usize {
            self.head_page();
            // The band began inside this run. Nothing can come back to it.
            self.cutting = self.cutting.unknown((self.cursor.page_index as usize, 0));
        }
        if wide {
            self.band += 1;
            let page = self.cursor.page_index;
            self.top +=
                self.cursor.used_height + self.live.space(page).group(section, self.band - 1).offset(page, 0, true);
            // A spanning embed ends its own flow run. The ordinary
            // before-space collapse in pack() cannot see across runs.
            self.top += embed_gap(plan, &items[0]);
            let designed = matches!(items[0].content, Content::Designed(_));
            self.opener_snaps = items[0].style.snap;
            self.opener_above = designed;
            self.opener_space = 0.;
            self.opener_keeps = designed && items[0].style.keep_next && !items[0].style.hidden;
            let run = designed && (self.heading_follows || self.heading_run);
            let titled = next.is_some_and(|n| matches!(n.role, Role::Heading(_)) && n.style.keep_next && !n.style.span);
            if designed && !run {
                self.top += self.cursor.pending_spacing;
            }
            // The first heading in a run has no bottom grid debit.
            // Keep the following heading on the page grid, and the
            // residual distance only in the first column's cursor.
            let mut residual = 0.;
            if run && config.baseline_grid > 0. {
                let grid = config.baseline_grid;
                let start = ((self.top - 0.01) / grid).ceil() * grid;
                residual = self.top - start;
                self.top = start;
            }
            // The first column holds the heading. The remaining ones
            // have only a reservation. Only an empty column spends
            // one of the four moves allowed before an emergency cut.
            self.cursor = FlowCursor {
                page_index: self.cursor.page_index,
                blocks_in_col: u32::from(designed),
                used_height: residual,
                // An object can stand between the two titles.
                trailing_headings: u32::from(designed && (self.heading_follows || titled)),
                pending_spacing: if run { self.cursor.pending_spacing } else { 0. },
                ..FlowCursor::default()
            };
            self.live.enter(seats, self.cursor.page_index, self.band, self.top, designed);
        }
        Ok(consumed)
    }
}

fn placement(plan: &Geometry<'_>, items: &[Item], job: &Job<'_>) -> Result<Pagination> {
    placement_with(plan, items, &floats::Seats::none(plan), job, None, None)
}

fn run_config(plan: &Geometry<'_>) -> FlowRunConfig {
    let page = &plan.styles.page;
    let frames = page.frames(0, plan.styles.body.rtl);
    let columns = frames.len() as u32;
    let grid = plan.styles.body.text.leading;
    FlowRunConfig {
        col_height: page.writing.depth(frames[0]),
        baseline_grid: grid,
        body_line_height: grid,
        cols_per_page: columns,
    }
}

fn page_embed(item: &Item) -> bool {
    item.style.span && !item.is_strip() && matches!(&item.content, Content::Display(d) if d.floating.is_none())
}

/// A box or a picture across the page, in the text.
fn crosses(item: &Item) -> bool {
    page_embed(item) || item.style.span && (item.is_strip() || matches!(item.content, Content::Inset(_)))
}

/// A resource set in the text, with no lines beside it.
fn inline(item: &Item) -> bool {
    matches!(&item.content, Content::Display(d) if d.floating.is_none() && d.wrap.is_none())
        && !matches!(item.role, Role::Score)
}

/// A resource set in the text, with lines beside it or not. No lever lowers it.
fn embedded(item: &Item) -> bool {
    inline(item) || matches!(&item.content, Content::Display(d) if d.floating.is_none() && d.wrap.is_some())
}

/// The gap under a resource set in the text, if it has one.
fn gap_below(plan: &Geometry<'_>) -> Option<f64> {
    (plan.styles.settings["layout"]["inlineResourceGap"] != "above").then_some(plan.styles.body.text.leading)
}

/// Space due below an item, measured from its foot.
///
/// In one column a picture across the page stands in a box, which has the gap
/// for its margin.
fn owed_below((gap, banded): (Option<f64>, bool), item: &Item) -> Option<f64> {
    gap.filter(|_| inline(item) && (banded || !page_embed(item))).or(item.style.carry_after.then_some(item.style.after))
}

fn embed_gap(plan: &Geometry<'_>, item: &Item) -> f64 {
    if matches!(&item.content, Content::Display(d) if d.floating.is_none())
        && let Some(gap) = gap_below(plan)
    {
        gap
    } else {
        0.
    }
}

fn placement_with(
    plan: &Geometry<'_>,
    items: &[Item],
    seats: &floats::Seats<'_>,
    job: &Job<'_>,
    mut turns: Option<&mut turns::Turns<'_>>,
    kept: Option<&mut kept::Kept>,
) -> Result<Pagination> {
    let page = &plan.styles.page;
    let config = run_config(plan);
    let columns = config.cols_per_page;
    let mut out = Pagination::default();
    if let Some(stays) = seats.stays {
        stays.starts();
    }
    let mut flow = Flow {
        cursor: FlowCursor { page_index: plan.start as u32, ..FlowCursor::default() },
        before: page.before as u32,
        ..Flow::default()
    };
    flow.replays = columns > 1 && cuts::replays(items, page.balance);
    // The page of a part, or a hidden one, owes a break to what follows it.
    let owed = || {
        let after = &plan.styles.settings["parts"]["breakAfter"];
        (after["enabled"] != false).then(|| PageBreak::for_parity(after["parity"].as_str()))
    };
    let opens = plan.start == 0 && plan.styles.start.after_part && plan.styles.settings["parts"]["page"] != false;
    // The break that a part owes, and where the part ends.
    let mut after_part = if opens { owed().map(|target| (target, None)) } else { None };
    let mut skipped = None;
    let mut headed = None;
    let mut i = 0;
    // Where the item resumes when its band is set again.
    let mut again = items.first().filter(|_| plan.joint.line > 0).map(|item| match &item.content {
        Content::Inset(_) => cuts::Row::Part(crate::layout::inset::Cursor::at(plan.joint.line)),
        _ => cuts::Row::Line(plan.joint.line),
    });
    if plan.joint.goes_on || items.first().is_some_and(|i| matches!(i.content, Content::Control(Control::PageFence))) {
        flow.live.bring(seats);
    }
    let mut reuse = kept.map(|kept| seats.reuse(kept));
    loop {
        job.cancel.check()?;
        if flow.escaped() {
            let (at, row) = flow.retry(&mut out);
            (i, again, skipped) = (at, Some(row), None);
        }
        // The space above a block that opens a page belongs to the page before.
        if again.is_none()
            && skipped != Some(i)
            && after_part.is_none()
            && let Some(item) = items.get(i).filter(|n| n.skip > 0. && n.style.break_before != PageBreak::Auto)
        {
            skipped = Some(i);
            flow.skip(item.skip, seats, (i, None), config, &mut out);
        }
        if again.is_none() && items.get(i).map_or(!plan.joint.broken, |n| halts(plan, n)) {
            let verdict = flow.settle(plan, seats, items, (i, cuts::End::Stop), &mut out);
            if matches!(verdict, cuts::Verdict::Again) {
                let (at, row) = flow.restart(&mut out);
                (i, again, skipped) = (at, Some(row), None);
            }
        }
        let passes = |c: &Control| match c {
            // The page that a chapter opens holds nothing yet either.
            Control::Break { .. } | Control::Part(_) | Control::EndPart | Control::Skip(_) | Control::Number(_) => true,
            _ => false,
        };
        let next = items.get(i);
        let goes_on = next.is_some_and(|item| !matches!(&item.content, Content::Control(c) if passes(c)));
        let held = |end: Option<usize>| end.is_some_and(|end| flow.live.holds(seats, end, i));
        if let Some(((target, force), end)) = after_part.take_if(|(_, end)| goes_on || held(*end)) {
            // What stands after the part goes on to the next page.
            if let Some(end) = end {
                flow.close(plan, seats, end)?;
            }
            flow.leave(target, force, columns, &mut out);
        }
        let Some(mut item) = next else { break };
        let resumed = again.take();
        if let Content::Control(c) = &item.content {
            match c {
                Control::Part(sheet) => {
                    let parts = &plan.styles.settings["parts"];
                    let (target, force) = PageBreak::for_parity(parts["breakBefore"]["parity"].as_str());
                    flow.close(plan, seats, i)?;
                    flow.leave(target, force, columns, &mut out);
                    let destination = flow.cursor.page_index as usize;
                    if destination >= plan.max_pages {
                        return Err(Error::Limit("pages"));
                    }
                    out.requested_pages = destination + 1;
                    out.parts.insert(destination, (item.id, sheet.clone()));
                    // No object stands on this page before its text does.
                    flow.live.divide(seats, destination as u32);
                }
                Control::EndPart => {
                    if let Some(target) = owed() {
                        after_part = Some((target, Some(i)));
                    }
                }
                Control::PageFence => {
                    flow.close(plan, seats, i)?;
                    flow.leave(PageBreak::Page, false, columns, &mut out);
                }
                Control::Leaf => {
                    flow.close(plan, seats, i)?;
                    flow.leave(PageBreak::Page, false, columns, &mut out);
                    flow.reserve(&mut out, (i, 0), plan.max_pages)?;
                }
                // Nothing to end in an empty column. A page that the break
                // opened before the sheets changed stays.
                Control::Break { target: PageBreak::Column, .. } if flow.cursor.blocks_in_col == 0 => {
                    if plan.joint.goes_on && out.slices.is_empty() {
                        out.requested_pages = out.requested_pages.max(flow.cursor.page_index as usize + 1);
                    }
                }
                Control::Break { target, force, manual } => {
                    let before = flow.cursor.page_index;
                    if *manual {
                        flow.turn(seats, i, None, &out);
                    } else {
                        flow.close(plan, seats, i)?;
                    }
                    if *target == PageBreak::Column && flow.cursor.blocks_in_col > 0 {
                        flow.parted = Some((before as usize, flow.band));
                    }
                    if *manual {
                        flow.page(*target, *force, columns, &mut out);
                    } else {
                        // A chapter never goes on under the part before it.
                        flow.leave(*target, *force, columns, &mut out);
                    }
                    if *target != PageBreak::Column && flow.cursor.page_index == before {
                        flow.live.refill(seats);
                    }
                    let destination = flow.cursor.page_index as usize;
                    if destination >= plan.max_pages {
                        return Err(Error::Limit("pages"));
                    }
                    // A final explicit page break opens a body page even
                    // when there is no subsequent slice to name it.
                    if *target != PageBreak::Column || *manual && flow.cursor.page_index > before {
                        out.requested_pages = destination + 1;
                    }
                }
                Control::Comic { spread, text, .. } => {
                    flow.close(plan, seats, i)?;
                    flow.leave(PageBreak::Page, false, columns, &mut out);
                    if *spread {
                        flow.pad(PageBreak::Even, &mut out);
                    }
                    for n in 0..1 + usize::from(*spread) {
                        let page = flow.cursor.page_index;
                        flow.reserve(&mut out, (i, n), plan.max_pages)?;
                        if text.is_some() {
                            let style = &plan.styles.page;
                            let depth = style.writing.depth(style.content_area(page as usize));
                            flow.live.compose(seats, page, depth, (i, n));
                        }
                    }
                }
                Control::Sheets(set) => {
                    flow.close(plan, seats, i)?;
                    flow.leave(PageBreak::Page, false, columns, &mut out);
                    for (n, leaf) in set.pages.iter().enumerate() {
                        // A single continuation can itself lead to a facing
                        // pair. Keep the parity page out of the story index.
                        if leaf.info.half == Some(0) {
                            flow.pad(PageBreak::Even, &mut out);
                        }
                        let page = flow.cursor.page_index;
                        flow.reserve(&mut out, (i, n), plan.max_pages)?;
                        let depth = leaf.style.writing.depth(leaf.style.content_area(page as usize));
                        flow.live.compose(seats, page, depth, (i, n));
                    }
                }
                Control::Number(change) => {
                    if change.start.is_none() && change.format.is_none() {
                        i += 1;
                        continue;
                    }
                    let page = flow.cursor.page_index as usize;
                    let occupied = out.slices.last().is_some_and(|s| s.page == page) || out.parts.contains_key(&page);
                    let after = occupied.then_some(item.id.chapter);
                    out.numbers.insert(page + usize::from(occupied), Numbering { after, ..*change });
                }
                Control::Skip(amount) => flow.skip(*amount, seats, (i, None), config, &mut out),
            }
            i += 1;
            continue;
        }
        if resumed.is_none() && item.style.break_before != PageBreak::Auto {
            if item.style.break_before != PageBreak::Column {
                flow.close(plan, seats, i)?;
            }
            flow.page(item.style.break_before, item.style.force_separator, columns, &mut out)
        }
        if resumed.is_none()
            && let Some(reuse) = &mut reuse
        {
            let next = reuse.pass(&mut flow, seats, items, i, &mut out, turns.as_deref_mut());
            if next != i {
                if let Some(stays) = seats.stays {
                    stays.keeps(item.id..items[next].id);
                }
                (i, item, skipped, headed) = (next, &items[next], None, None);
            }
        }
        if resumed.is_none() && plan.opens_page(items, i) {
            flow.live.titled(seats, flow.cursor.page_index);
        }
        if resumed.is_none() {
            flow.enters(items, i);
        }
        let anew = resumed.is_some() && flow.cutting.starts_over(i);
        if let Some(stays) = seats.stays.filter(|_| resumed.is_some()) {
            stays.starts_over(item.id, flow.cursor.page_index);
        }
        if (resumed.is_none() || anew) && item.skip > 0. && skipped != Some(i) {
            skipped = Some(i);
            if !anew {
                // The space is part of the band, so a cut can shorten it.
                flow.open_band(plan, seats, (i, cuts::Row::default()), item.id.chapter, &mut out);
                flow.cutting.over_space(i, &out);
            }
            flow.skip(item.skip, seats, (i, Some(item)), config, &mut out);
        }
        let across = item.style.span && plan.styles.page.banded();
        let barrier = resumed.is_none() && panels::barrier(item);
        if barrier && !across {
            // The page goes on below the objects.
            flow.clear(plan, seats, i, false)?;
        }
        let row = resumed.unwrap_or_default();
        flow.open_band(plan, seats, (i, row), item.id.chapter, &mut out);
        if !across && flow.live.is_open(flow.cursor.page_index) {
            // A replay can restore a cursor on the next page while the desk
            // still holds the previous one. Its pending notes must see the
            // full depth of the box there, never this new band's trial cut.
            flow.live.cut_at(flow.cutting.cut, false);
        }
        // Before the band can be cut: what heads it is not part of the cut.
        let cut = across || panels::can_split(item, config) || tables::any(std::slice::from_ref(item), config);
        let at = (flow.cursor.page_index, flow.cursor.col_index);
        let shown = turns.as_deref().filter(|_| !across).and_then(|t| t.others.at(i, at)).map_or(item, |o| o);
        if !floats::runs(item) {
            if !across {
                flow.live.alongside(seats, (shown, cut), false, &mut flow.cursor);
            }
            flow.live.clear_beside(seats, &mut flow.cursor, Some((shown, cut)));
        }
        flow.turn(seats, i, Some((shown, cut)), &out);
        flow.ground(plan, i);
        let exit = if resumed.is_none() && !across {
            flow.exit(plan, (items, i), config, (seats, turns.as_deref_mut()))
        } else {
            None
        };
        let end = match &item.content {
            // Objects that go to pages of their own leave the band uncut.
            _ if barrier && across && flow.live.leaves(seats, i, flow.cursor) => None,
            _ if across && crosses(item) => Some(cuts::End::Box),
            _ if headed == Some((i, flow.cursor.page_index, flow.band)) => None,
            _ if heading::banded(item).is_some() => Some(cuts::End::Title),
            // One that text runs beside leaves no level columns behind.
            _ if plan.styles.page.balance => {
                exit.filter(|e| e.last && items[e.item].wrap().is_none()).map(cuts::End::Exit)
            }
            _ => None,
        };
        let boxed = matches!(end, Some(cuts::End::Box));
        if boxed && resumed.is_none() {
            flow.figures_at_cut(plan, seats, items, i, false, &mut out);
        }
        match end.map(|end| flow.settle(plan, seats, items, (i, end), &mut out)) {
            Some(cuts::Verdict::Again) => {
                let (at, row) = flow.restart(&mut out);
                (i, again, skipped) = (at, Some(row), None);
                continue;
            }
            Some(cuts::Verdict::Leaves) => {
                if let Some(exit) = &exit {
                    flow.leave_titles(plan, (items, i), exit, config, (seats, turns.as_deref_mut()));
                }
                flow.page(PageBreak::Page, false, columns, &mut out);
                if exit.is_some_and(|e| e.item > i) && item.style.break_before == PageBreak::Auto {
                    // The titles meet the objects of the next page first.
                    continue;
                }
            }
            _ => {
                let heads = flow.cursor.blocks_in_col == 0;
                let leaves = |e: &panels::Exit| e.item > i && (heads || !e.last);
                if let Some(exit) = exit.filter(|e| panels::titled(&items[i..], config) || leaves(e)) {
                    let space = flow.leave_titles(plan, (items, i), &exit, config, (seats, turns.as_deref_mut()));
                    let c = flow.cursor;
                    out.heading_space.insert((c.page_index as usize, flow.band, c.col_index as usize), space);
                    flow.page(PageBreak::Column, false, columns, &mut out);
                    // An object can have made that column short as well.
                    if item.style.break_before == PageBreak::Auto {
                        continue;
                    }
                }
            }
        }
        let band = (flow.cursor.page_index as usize, flow.band);
        if boxed && out.caps.get(&band).is_some_and(|cut| cut.for_box) {
            flow.figures_at_cut(plan, seats, items, i, true, &mut out);
        }
        if barrier && across {
            flow.clear(plan, seats, i, false)?;
        }
        if headed != Some((i, flow.cursor.page_index, flow.band)) {
            let key = (flow.cursor.page_index as usize, flow.band);
            let level = heading::banded(item).and_then(|_| flow.left_level(plan, items, &out));
            flow.heading_band(plan, &items[i..], i, config, (seats, turns.as_deref().map(|t| t.others)), &mut out)?;
            if let Some(level) = &level {
                flow.close_left(plan, level, key, &mut out);
            }
            if flow.band == key.1 + 1 {
                // The band under a hidden title is cut on its own.
                headed = Some((i, flow.cursor.page_index, flow.band));
                continue;
            }
            if key.0 != flow.cursor.page_index as usize {
                // The page it goes on to may begin with pictures.
                continue;
            }
        }
        let wide = item.style.span
            && (plan.styles.page.banded()
                || out.boundaries.contains_key(&(flow.cursor.page_index as usize, flow.band)));
        let titles = resumed
            .is_none()
            .then(|| flow.follow_whole((items, i), config, turns.as_deref().map(|t| t.others), &mut out));
        if let Some(first) = titles.flatten() {
            flow.page(PageBreak::Column, false, columns, &mut out);
            (i, skipped) = (first, None);
            continue;
        }
        let mut end = i + 1;
        if panels::can_split(item, config) {
            let start = if let cuts::Row::Part(at) = row { at } else { Default::default() };
            let next =
                flow.split_panel(plan, (items, i, start), config, seats, &mut out, (job, turns.as_deref_mut()))?;
            if next < i {
                skipped = None;
            }
            i = next;
            continue;
        }
        let start = if let cuts::Row::Line(n) = row { n } else { 0 };
        if !wide && !out.parts.contains_key(&(flow.cursor.page_index as usize)) && {
            let other = turns.as_deref().and_then(|t| t.others.at(i, (flow.cursor.page_index, flow.cursor.col_index)));
            let shown = other.map_or(item, |o| o);
            flow.divides(plan, (shown, i, start), config)
                || flow.pierced((shown, i), seats, turns.as_deref().map(|t| t.others), config)
        } {
            if flow.split_table(
                plan,
                (items, i, start),
                config,
                seats,
                &mut out,
                (job, turns.as_deref().map(|t| t.others)),
            )? {
                i += 1;
            }
            continue;
        }
        // A box across a page of one column is one of its text.
        let plain = |n: &Item, flow: &Flow, out: &Pagination| {
            matches!(n.content, Content::Inset(_))
                && !page.banded()
                && !out.boundaries.contains_key(&(flow.cursor.page_index as usize, flow.band))
        };
        if !wide {
            while end < items.len()
                && !panels::can_split(&items[end], config)
                && !panels::barrier(&items[end])
                && end - i < RUN_LIMIT
                && items[end].style.break_before == PageBreak::Auto
                && (!heading::opens_band(&items[end]) || plain(&items[end], &flow, &out))
                && items[end].lines() > 0
            {
                end += 1;
            }
        }
        if !wide {
            // They may go on with the box.
            end = panels::titles(items, i, end, config);
        }
        if flow.cursor.page_index as usize >= plan.max_pages {
            return Err(Error::Limit("pages"));
        }
        // A manual page or column break freezes the current flow.
        // Generated chapter boundaries still close a balanced band.
        // A manual separator or splittable inset ends this kernel run
        // but counts in a preceding heading's minimum-space test.
        // A span or a forced separator can end a kernel run between
        // adjacent headings. The first heading still belongs to the
        // heading run when computing its grid debit.
        let ahead = heading::ahead(plan, &items[end - 1], items.get(end));
        flow.heading_follows = ahead == Some(true);
        let apart = items.get(end).is_some_and(|n| panels::can_split(n, config) || panels::barrier(n))
            || items[end..]
                .iter()
                .find(|n| !spaces(n))
                .is_some_and(|n| matches!(n.content, Content::Control(Control::Break { manual: true, .. })));
        let broken = plan.joint.broken && items[end..].iter().all(|i| matches!(i.content, Content::Control(_)));
        let apart = apart || broken && end == items.len();
        // A title keeps the room of its text above whatever is next, a box
        // across the page or the page of a part included.
        flow.external_next = apart || ahead.is_some();
        flow.following_space = if matches!(items[end - 1].role, Role::Heading(_)) {
            heading::space_after(plan, &items[end - 1], items.get(end))
        } else {
            0.
        };
        flow.closing = !broken && ends_band(&items[end..]);
        flow.balance = page.balance
            && !apart
            && !items.get(end).is_some_and(|next| {
                panels::titled(&items[end..], config)
                    || crosses(next)
                    // The space is part of what the columns share.
                    || spaces(next)
                    || next.skip > 0.
                    || runs_on(plan, next)
                    || next.style.break_before == PageBreak::Column
                    || end - i == RUN_LIMIT
            })
            && !tables::any(&items[i..end], config);
        let run = BodyRun { items: &items[i..end], next: items.get(end), turns: turns.as_deref_mut() };
        let from = if let cuts::Row::Line(n) = row { n } else { 0 };
        i += flow.run(plan, run, (i, from), config, seats, &mut out)?;
    }
    if plan.joint.broken {
        flow.turn(seats, items.len(), None, &out);
    }
    flow.close(plan, seats, items.len())?;
    if let Some(changes) = seats.changes {
        out.number(items, changes);
    }
    out.space = flow.live.finish_pass(seats);
    if let Some(stays) = seats.stays {
        out.titles = stays.told();
    }
    Ok(out)
}

impl RowOrigin {
    // Cuts and first_line refer to body rows. Other shaped lines belong
    // to their row but never consume a row in the pagination kernel.
    pub(super) fn place_text(
        self,
        lines: &mut Vec<PlacedLine>,
        paragraph: &crate::Paragraph,
        style: &crate::ParagraphStyle,
        range: Range<usize>,
        bounds: Rect,
        kind: LineRole,
    ) -> Option<Arc<crate::Opening>> {
        let writing = style.writing;
        let opening = super::opening::place(lines, paragraph, style, range.clone(), bounds);
        let mut depth = 0.;
        let place = |row: PlacedLine, d| match self {
            // A number set beside a vertical row is a level line of its own.
            Self::Paragraph if !writing.vertical() => row.at_row(bounds.y, d),
            _ => row,
        };
        let reset = writing.vertical() && range.start > 0 && matches!(self, Self::Paragraph) && kind == LineRole::Body;
        let start = range.start;
        for (i, line) in paragraph.lines[range].iter().enumerate() {
            if let Some(label) = line.listing.as_ref().and_then(|s| s.label.as_ref()) {
                let b = writing.physical(bounds, label.offset, depth, label.natural, label.height);
                lines.push(place(PlacedLine::new(b, label.clone(), LineRole::Marker), depth));
            }
            let b = writing.physical(bounds, line.offset, depth, line.natural, line.height);
            let mut placed = place(PlacedLine::new(b, line.clone(), kind), depth);
            if reset {
                placed.reset_vertical_row(start + i);
            }
            lines.push(placed);
            for badge in line.listing.iter().flat_map(|s| s.callouts.iter()) {
                let shift = depth + line.baseline - badge.baseline;
                let b = writing.physical(bounds, badge.offset, shift, badge.natural, badge.height);
                lines.push(place(PlacedLine::new(b, badge.clone(), LineRole::Marker), shift));
            }
            depth += line.height;
        }
        opening
    }
}

fn fragment(plan: &Geometry<'_>, item: &Item, slice: &Slice, frame: Rect) -> Fragment {
    placed_fragment(plan, item, slice, frame, None, None)
}
fn placed_fragment(
    plan: &Geometry<'_>,
    item: &Item,
    slice: &Slice,
    frame: Rect,
    foot: Option<f64>,
    selected: Option<&Span>,
) -> Fragment {
    let rows = || selected.copied().unwrap_or_else(|| slice.lines.clone().into());
    let writing = if matches!(item.content, Content::Text { .. } | Content::Designed(_))
        || matches!(item.role, Role::Figure | Role::Table)
    {
        item.style.writing
    } else {
        plan.styles.page.writing
    };
    let (depth, count) = match &item.content {
        Content::Inset(inset) => (inset.depth(rows()), inset.rows()),
        _ => (slice.depth, item.lines()),
    };
    // The band of a heading ends with its column.
    let room = writing.depth(frame) - slice.y;
    let depth = if item.style.band.is_some() { depth.min(room.max(0.)) } else { depth };
    let mut bounds = writing.physical(frame, 0.0, slice.y, writing.measure(frame), depth);
    if let Content::Inset(inset) = &item.content
        && let Some(width) = inset.narrow()
    {
        let column = writing.measure(frame);
        let rtl = item.style.rtl && !writing.vertical();
        // The share of the column it asked for. A label can take less.
        let (from, room) = match &inset.asked {
            Some(asked) => {
                let share = asked.share(column);
                (if asked.end != plan.styles.page.mirrored_flow { column - share } else { 0. }, share)
            }
            None => (0., column),
        };
        let start = if rtl { from + room - width } else { from };
        bounds = writing.physical(frame, start, slice.y, width, depth);
    }
    let mut transform = Transform::IDENTITY;
    let mut slot_bounds = None;
    let mut caption_background = None;
    let mut callout = None;
    let mut opening = None;
    let mut title_lines = vec![];
    let mut lines = Vec::new();
    let mut object = None;
    match &item.content {
        Content::Text { paragraph, kind, marker, .. } => {
            if let Some(marker) = marker
                && slice.lines.start == 0
            {
                let line = &marker.line;
                // Beside a picture or a hole it goes past it, with the text.
                let own = item.style.inset + item.style.first_indent;
                let across = item.style.rtl && !writing.vertical();
                let past = paragraph.lines.first().map_or(0., |l| {
                    let start = if across { bounds.width - l.offset - l.measure } else { l.offset };
                    start - own
                });
                let past = if matches!(item.role, Role::ListItem(_)) && past > 0.01 { past } else { 0. };
                let start = line.offset + past;
                let start = if across { bounds.width - start - line.natural } else { start };
                let area = writing.physical(bounds, start, marker.shift, line.natural, line.height);
                lines.push(PlacedLine::new(area, line.clone(), LineRole::Marker));
            }
            // A vertical footnote continuation uses the unshifted
            // baseline offset of each placed line, like a fixed frame.
            let origin = if writing.vertical() && slice.floating { RowOrigin::Frame } else { plan.rows };
            // The characters of a heading in whole lines stand in their middle.
            let mut area = item.style.band.map_or(bounds, |(depth, shift)| {
                writing.physical(bounds, 0., shift, writing.measure(bounds), depth - shift)
            });
            // The rest of a poem keeps its distance from the side it starts at.
            if let Some(width) = item.style.poem
                && item.style.rtl
                && slice.lines.start > 0
                && !writing.vertical()
            {
                area.x += writing.measure(frame) - width;
            }
            opening = origin.place_text(&mut lines, paragraph, &item.style, slice.lines.clone(), area, *kind);
        }
        Content::Display(d) => {
            // The inline reservation can include a grid adjustment.
            // That extra space is outside the visible resource box.
            if !slice.floating
                && d.floating.is_none()
                && ((!writing.vertical() && matches!(d.object.as_deref(), Some(crate::vdt::Object::Image(_))))
                    || matches!(d.object.as_deref(), Some(crate::vdt::Object::Comic(_))))
            {
                bounds = writing.physical(frame, 0., slice.y, writing.measure(frame), d.depth);
            }
            match d.frame {
                Some(objects::Frame::Narrow { .. } | objects::Frame::Upright { .. }) => {
                    if matches!(d.frame, Some(objects::Frame::Narrow { full_slot: true, .. })) {
                        slot_bounds = Some(bounds);
                    }
                    bounds = d.in_column(bounds, writing, plan.styles.page.mirrored_flow);
                }
                Some(objects::Frame::Turn { clockwise, height, full_slot, offset, extent }) => {
                    let width = d.depth;
                    let page = &plan.styles.page;
                    let right = page.mirror && page.recto(slice.page) == page.right_binding;
                    let mut band = bounds;
                    if full_slot {
                        band.x += offset;
                        band.width = extent;
                        band.height = width;
                    }
                    let x = if right { band.right() - height } else { band.x };
                    let y = bounds.y;
                    transform = if clockwise {
                        Transform([0., 1., -1., 0., x + height, y])
                    } else {
                        Transform([0., -1., 1., 0., x, y + width])
                    };
                    if full_slot {
                        slot_bounds = transform.inverse().map(|t| t.bounds(band));
                    }
                    bounds = Rect::new(0., 0., width, height);
                }
                // A score is turned like the letters of the lines beside it.
                None if writing.vertical() && matches!(item.role, Role::Score) => {
                    transform = Transform([0., 1., -1., 0., bounds.right(), bounds.y]);
                    bounds = Rect::new(0., 0., bounds.height, bounds.width);
                }
                Some(objects::Frame::Plate(_)) | None => (),
            }
            if let Some(crate::vdt::Object::Comic(board)) = d.object.as_deref() {
                let page = &plan.styles.page;
                let axes = page.page_to_flow(page.trim());
                let map = page.flow_to_page(page.trim());
                let start = axes.bounds(frame).origin();
                let flow = Rect::new(start.x, start.y + slice.y, writing.measure(frame), d.depth);
                let physical = |r: Rect| if map == Transform::IDENTITY { r } else { map.bounds(r) };
                bounds = physical(flow);
                let on_page = |r: Rect| physical(r.translate(flow.origin()));
                // A line is aligned in its whole measure, on a mirrored page too.
                let onto = |line: &PlacedLine| {
                    if writing.vertical() {
                        return on_page(line.bounds);
                    }
                    let whole = on_page(Rect { width: line.line.measure, ..line.bounds });
                    Rect { width: line.bounds.width, ..whole }
                };
                lines.extend(d.lines.iter().map(|line| line.relocated(onto(line))));
                caption_background = d.caption_background.as_deref().map(|&(r, color)| Arc::new((on_page(r), color)));
                object = Some(Arc::new(crate::vdt::Object::Comic(board.on_sheet(flow, bounds.origin()))));
            } else {
                let delta = bounds.origin();
                lines.extend(d.lines.iter().map(|line| line.on_resource(delta, foot)));
                caption_background =
                    d.caption_background.as_deref().map(|&(r, color)| Arc::new((r.translate(delta), color)));
                object = d.object.as_deref().map(|o| Arc::new(objects::translated(o, delta)));
            }
        }
        Content::Inset(frame) => {
            let page = &plan.styles.page;
            let verso = page.mirror && page.recto(slice.page) == page.right_binding;
            callout = Some(Arc::new(frame.placed(writing, bounds, rows(), verso)));
        }
        Content::Designed(design) => {
            let p = &design.paragraph;
            opening = plan.rows.place_text(&mut lines, p, &item.style, 0..p.lines.len(), bounds, LineRole::Body);
        }
        Content::HeadingAnchor(anchor) => {
            for line in &anchor.lines {
                let area = writing.physical(bounds, line.offset, 0., line.natural, 0.);
                title_lines.push(PlacedLine::new(area, line.clone(), LineRole::Body));
            }
        }
        Content::Control(_) => unreachable!("no geometry for a control"),
    }
    Fragment {
        hidden: matches!(item.content, Content::HeadingAnchor(_)),
        title: match &item.content {
            Content::HeadingAnchor(anchor) => Some(anchor.title.clone()),
            _ => None,
        },
        title_lines: title_lines.into(),
        opening,
        parent: None,
        callout,
        generated: match &item.content {
            Content::Text { generated, .. } => generated.clone(),
            _ => None,
        },
        written: (item.style.name.is_some()
            || matches!(&item.content, Content::Text { generated: Some(_), .. } | Content::HeadingAnchor(_)))
        .then(|| item.style.clone()),
        caption_background,
        resource_note: match &item.content {
            Content::Display(d) => d.resource_note.clone(),
            _ => None,
        },
        caption: match &item.content {
            Content::Display(d) => d.caption.clone(),
            _ => None,
        },
        block: item.id,
        // Text runs beside a box as beside one that floats.
        floating: slice.floating || matches!(&item.content, Content::Inset(frame) if frame.wrap.is_some()),
        role: item.role.clone(),
        column: slice.column,
        bounds: slot_bounds.unwrap_or(bounds),
        lines: lines.into(),
        object,
        first_line: slice.lines.start,
        last: item.table_part().map_or(slice.lines.end == count, |part| !part.continues),
        transform,
        language: item.style.text.language.clone(),
        anchor: item.anchor.clone(),
    }
}

fn append(
    plan: &Geometry<'_>,
    item: &Item,
    s: &Slice,
    piece: Fragment,
    ids: &mut Vec<usize>,
    fragments: &mut Vec<Fragment>,
    selected: Option<&Span>,
) {
    let owner = fragments.len();
    ids.push(owner);
    fragments.push(piece);
    if let Some(board) = fragments[owner].comic()
        && let Some(text) = board.panel_text()
        && let Some(strip) = board.strip()
    {
        // The text of a strip goes where the strip does.
        let by = Transform::translation(strip.offset);
        let column = fragments[owner].column;
        for mut f in text.fragments_from(owner + 1) {
            f.transform = f.transform.then(by);
            f.column = column;
            ids.push(fragments.len());
            fragments.push(f);
        }
        return;
    }
    let Content::Inset(inset) = &item.content else { return };
    let body = fragments[owner].callout.as_ref().unwrap().body;
    let mut list = children::Children { plan, owner, ids, fragments, groups: vec![] };
    list.place(item, s, body, selected.copied().unwrap_or_else(|| s.lines.clone().into()));
    let groups = list.groups;
    let end = fragments.len();
    let bounds = fragments[owner].bounds;
    let highlights = fragments[owner + 1..end]
        .iter()
        .filter(|f| f.parent == Some(owner) && f.role == crate::vdt::Role::Code)
        .flat_map(|f| f.lines.iter())
        .filter_map(|line| {
            let color = line.line.listing.as_ref()?.highlight?;
            let band = if line.line.writing.vertical() {
                Rect { y: bounds.y, height: bounds.height, ..line.bounds }
            } else {
                Rect { x: bounds.x, width: bounds.width, ..line.bounds }
            };
            Some((band, color))
        })
        .collect();
    let frame = Arc::make_mut(fragments[owner].callout.as_mut().unwrap());
    frame.children = owner + 1..end;
    frame.highlights = highlights;
    if !groups.is_empty() {
        frame.groups = groups.into();
    }
    if inset.turned {
        let [x, y] = [bounds.x + bounds.width / 2., bounds.y + bounds.height / 2.];
        let turn = Transform([-1., 0., 0., -1., 2. * x, 2. * y]);
        for f in &mut fragments[owner..end] {
            f.transform = f.transform.then(turn);
        }
    }
}

/// A run of sheets of one geometry with its places settled.
struct Settled {
    styles: Arc<crate::Styles>,
    items: Vec<Item>,
    placed: Pagination,
    pages: Range<usize>,
    terminal: Option<crate::BlockId>,
}

/// Place every run before a page is built, since a running head can print
/// the number of pages of the whole book.
pub(super) fn paginate(
    plan: &Plan<'_>,
    worker: &mut Composer,
    runs: Vec<super::Run>,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut super::Working<'_>,
    job: &mut Job<'_>,
) -> Result<Vec<Arc<Page>>> {
    work.influence.clear();
    work.whole = false;
    work.asks = vec![Default::default(); plan.chapters.len()];
    work.steps = [diagnostics.len(); 3];
    let several = runs.len() > 1 || !plan.scopes.uniform();
    let mut settled = Vec::<Settled>::with_capacity(runs.len());
    let mut start = plan.only.map_or(0, |o| o.start);
    let mut left = runs.len();
    let mut follows = None;
    let mut runs = runs.into_iter().peekable();
    while let Some(run) = runs.next() {
        left -= 1;
        let mut chain = vec![run];
        let known = diagnostics.len();
        let (mut set, broken) = loop {
            while let Some(next) = runs.next_if(|run| run.door.is_some()) {
                left -= 1;
                chain.push(next);
            }
            let end = chain.len() - 1;
            let broken = chain[end].broken.then(|| chain[end].styles.clone());
            // The break goes to the text before it if an object waits there.
            let leads = leftover::breaks(runs.peek());
            let set = if chain.len() > 1 {
                let after = runs.peek().and_then(|run| run.items.first()).map(|item| item.id);
                joints::settle(plan, worker, (&chain, after), start, diagnostics, stats, work, job)?
            } else {
                let run = if leads > 0 { chain[0].copy() } else { chain.remove(0) };
                let styles = run.styles.clone();
                let local = Plan { styles: &styles, ..*plan };
                let chapter = |item: Option<&Item>| item.map(|item| item.id.chapter);
                let before = chapter(settled.last().and_then(|set| set.items.last()));
                let after = chapter(runs.peek().and_then(|next| next.items.first()));
                let shares = before.is_some() && before == chapter(run.items.first())
                    || after.is_some() && after == chapter(run.items.last());
                let joint = Joint { broken: run.broken, shares, ..Joint::WHOLE };
                vec![place(&local, worker, run, (start, joint, &|_, _| usize::MAX), diagnostics, stats, work, job)?]
            };
            let next = runs.peek_mut().filter(|_| leads > 0 && set.last().is_some_and(leftover::waits));
            let Some(next) = next else { break (set, broken) };
            chain[end].items.extend(next.items.drain(..leads));
            chain[end].broken = false;
            if !leftover::opens(next) {
                next.door = next.left.take();
            }
            diagnostics.truncate(known);
        };
        for run in &mut set {
            if several {
                work.unreserved = false;
                work.whole = true;
                run.terminal = None;
            }
            work.whole |= !run.placed.fixed.is_empty() || !run.placed.parts.is_empty();
        }
        if left == 0
            && let Some(run) = set.last_mut().filter(|run| run.pages.end == 0)
        {
            // A book without anything to print still has a page.
            run.pages.end = 1;
        }
        if let Some(run) = set.last_mut().filter(|_| left > 0) {
            run.placed.yield_blank(&mut run.pages);
        }
        if let (Some(run), Some(next)) = (set.last_mut(), runs.peek_mut()) {
            let left = leftover::take(plan, worker, run, next, diagnostics, stats, job)?;
            next.items.splice(0..0, left);
        }
        start = set.last().map_or(start, |run| run.pages.end);
        if let (Some(sheet), Some(run)) = (follows, set.first_mut()) {
            settled.extend(run.lead_blanks(sheet));
        }
        follows = broken;
        settled.append(&mut set);
    }
    work.steps[1] = diagnostics.len();
    let kept = work.pages.take();
    let mut pages = if let Some(only) = plan.only {
        // The chapter must fill the same sheets, and none of the others.
        let Some(end) = only.stands(&settled[0], start).filter(|_| !work.whole) else { return Ok(Vec::new()) };
        start = only.total;
        settled[0].pages.end = end;
        only.resume(plan)
    } else {
        kept.unwrap_or_else(|| Pages::new(plan))
    };
    pages.ready.reserve(start.saturating_sub(pages.ready.len()));
    pages.leaves = leaves::Leaves::read(plan, &settled, start);
    if plan.only.is_none() && owners::matter(plan.main) {
        pages.own(owners::of(&settled, start));
    }
    work.restarts.clear();
    settled.iter().for_each(|run| leftover::pin(run, work));
    let mut parts = super::parts::Marks::new(plan);
    let mut terminal = None;
    for run in &settled {
        terminal = run.terminal;
        let local = Plan { styles: &run.styles, ..*plan };
        publish(&local, worker, run, start, (&mut pages, &mut parts), diagnostics, stats, work, job)?;
    }
    work.steps[2] = diagnostics.len();
    diagnostics.append(&mut pages.findings);
    if let Some(only) = plan.only {
        return Ok(only.finish(pages, &settled[0], work));
    }
    work.tail = terminal.map(|start| Tail::new(start, pages.heading));
    Ok(pages.ready)
}

/// Place a run. Where the columns differ, a box can stay in the text of one
/// and float from another, and a stanza can leave the sheet. The text may then
/// have to be placed again.
#[allow(clippy::too_many_arguments)]
fn place(
    plan: &Plan<'_>,
    worker: &mut Composer,
    run: super::Run,
    joint: (usize, Joint, joints::Until<'_>),
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut super::Working<'_>,
    job: &mut Job<'_>,
) -> Result<Settled> {
    let mut stays = Rc::new(floats::stays::Stays::new(plan, work, &run, joint.1.carried));
    if stays.is_empty() {
        return place_with(plan, worker, run, joint, &stays, diagnostics, stats, work, job);
    }
    let known = (diagnostics.len(), work.influence.clone(), work.asks.clone(), work.whole);
    loop {
        let set = place_with(plan, worker, run.copy(), joint, &stays, diagnostics, stats, work, job)?;
        if !Rc::get_mut(&mut stays).is_some_and(|stays| stays.turn(&set) | stays.read(&set)) {
            // How many placements it takes depends on the balancing of the
            // whole book. A chapter alone could stop at another answer.
            work.whole |= stays.weighed();
            return Ok(set);
        }
        diagnostics.truncate(known.0);
        (work.influence, work.asks, work.whole) = (known.1.clone(), known.2.clone(), known.3);
    }
}

/// `until` tells the first page that another run will set.
#[allow(clippy::too_many_arguments)]
fn place_with(
    plan: &Plan<'_>,
    worker: &mut Composer,
    run: super::Run,
    (start, joint, until): (usize, Joint, joints::Until<'_>),
    stays: &Rc<floats::stays::Stays>,
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut super::Working<'_>,
    job: &mut Job<'_>,
) -> Result<Settled> {
    let super::Run { styles, mut items, wide, parted, .. } = run;
    let mut geometry = Geometry {
        rows: RowOrigin::Paragraph,
        chapters: plan.chapters,
        exercises: Some(plan.exercises),
        styles: plan.styles,
        start,
        max_pages: plan.max_pages,
        levers: &stretch::NONE,
        joint,
        left: None,
    };
    let mut floats = floats::Floats::collect(&mut items, stays, plan);
    let mut others = others::Others::new(plan, work, &items, wide, parted);
    others.turn_poems(&mut items, &stays.turned);
    floats.measure(plan, worker, &items, &others)?;
    let mut widths = floats::widths::Widths::default();
    let mut original = BTreeMap::new();
    let asks = std::mem::take(&mut work.asks);
    let mut trace = turns::Trace { asks, ..Default::default() };
    let fit = turns::Fitting {
        plan,
        worker,
        work,
        figures: &mut widths,
        others: &others,
        stats,
        original: &mut original,
        trace: &mut trace,
        keep: Default::default(),
        kept: None,
    };
    let mut fit = fit;
    let mut levers = stretch::Levers::none();
    let mut placed = floats.place(&geometry, &mut items, job, diagnostics, Some(fit.again()))?;
    if floats.levels {
        for _ in 0..floats::PAD_ROUNDS {
            let pads = floats.level(&items, &placed, &levers.pads);
            if floats::same_pads(&pads, &levers.pads) {
                break;
            }
            levers.pads = pads;
            let plan = Geometry { levers: &levers, ..geometry };
            placed = floats.place(&plan, &mut items, job, diagnostics, Some(fit.again()))?;
        }
    }
    // A figure that may head the page that names it is found past it, and
    // the text is placed again under it.
    let mut shared = false;
    for round in 0.. {
        let mut changed = floats.drop_heads(&items, &placed);
        if round < floats::HEAD_ROUNDS {
            changed |= floats.propose_heads(plan, &items, &placed, &mut shared);
        }
        if !changed {
            break;
        }
        let plan = Geometry { levers: &levers, ..geometry };
        placed = floats.place(&plan, &mut items, job, diagnostics, Some(fit.again()))?;
    }
    geometry.joint.until = until(&items, &placed);
    let mut influence = BTreeMap::new();
    let mut round = stretch::Round {
        plan: &geometry,
        floats: &floats,
        items: &mut items,
        job,
        fit,
        pulled: pull::Pulled::default(),
    };
    round.pull(&mut placed, &mut levers, &mut influence)?;
    let mut balanced = stretch::Outcome::default();
    if plan.styles.settings["headings"]["balancing"]["enabled"] != false {
        balanced = stretch::balance(&mut round, &levers, &mut placed, diagnostics, &mut influence)?;
    }
    round.settle(&mut placed, balanced.levers.take().unwrap_or(levers))?;
    diagnostics.extend(floats.missed_pins(plan, &items, &placed));
    // A trial at another measure counts too, although it leaves no trace.
    let turns::Trace { mut tried, asks, whole } = trace;
    tried.extend(original.keys().copied());
    influence.extend(tried.iter().map(|&i| (items[i].id, Influence::Pinned)));
    others.words(&items, |id| {
        influence.insert(id, Influence::Pinned);
    });
    // Beside an object and in a side column, a trial that leaves no trace
    // may have broken the lines of any of these again.
    if !original.is_empty() || floats.alongside || plan.styles.page.side.is_some() {
        influence.values_mut().for_each(|h| *h = Influence::Pinned);
    }
    work.unreserved = floats.is_empty() && !balanced.moved;
    work.whole |= balanced.exhausted || whole || shared;
    work.asks = asks;
    work.influence.append(&mut influence);
    let terminal = resume::eligible(plan, work, &items);
    let count = placed
        .slices
        .last()
        .map_or(start, |s| s.page + 1)
        .max(placed.fixed.last_key_value().map_or(0, |(&k, _)| k + 1))
        .max(placed.requested_pages);
    placed.apply_boundaries(&items);
    Ok(Settled { styles, items, placed, pages: start..count, terminal })
}

/// The styles that draw the designs of a page, when its part or its
/// section changes a colour of the palette.
fn coloured(plan: &Plan<'_>, page: &mut Page) -> Result<Option<Arc<crate::Styles>>> {
    let palette = super::scopes::page_palette(plan.styles, page);
    if palette.is_empty() {
        return Ok(None);
    }
    let chapter = page
        .fragments
        .first()
        .map(|f| f.block.chapter)
        .or_else(|| page.section.as_ref().map(|s| s.block.chapter))
        .or_else(|| page.part.as_ref().map(|p| p.block.chapter).filter(|c| *c < plan.chapters.len()))
        .unwrap_or(0);
    let design = plan.scopes.coloured(plan.doc, chapter, page.section.as_ref().map(|s| s.index), palette)?.design;
    page.background = design.page.background;
    Ok(Some(design))
}

#[allow(clippy::too_many_arguments)]
fn publish(
    plan: &Plan<'_>,
    worker: &mut Composer,
    run: &Settled,
    count: usize,
    (pages, parts): (&mut Pages, &mut super::parts::Marks),
    diagnostics: &mut Vec<Diagnostic>,
    stats: &mut Statistics,
    work: &mut super::Working<'_>,
    job: &mut Job<'_>,
) -> Result<()> {
    let Settled { items, placed, pages: span, .. } = run;
    let style = &plan.styles.page;
    let geometry = Geometry {
        rows: RowOrigin::Paragraph,
        chapters: plan.chapters,
        exercises: Some(plan.exercises),
        styles: plan.styles,
        start: span.start,
        max_pages: plan.max_pages,
        levers: &stretch::NONE,
        joint: Joint::WHOLE,
        left: None,
    };
    let first = pages.ready.len();
    if first > span.end
        || plan.only.is_none() && placed.slices.first().is_some_and(|s| s.page < first)
        || placed.numbers.first_key_value().is_some_and(|(&p, _)| p < first)
    {
        return Err(Error::Layout("invalidated template prefix".into()));
    }
    let labels = placed.printed_labels(items, plan, job)?;
    let mut changes = placed.numbers.iter().peekable();
    let mut padding = placed.blanks.iter().peekable();
    let mut from = placed.slices.partition_point(|s| s.page < first);
    job.send(Stage::Paginate, items.len(), Some(items.len()))?;
    let mut facing = None;
    for index in first..span.end {
        job.cancel.check()?;
        let extent = pages.extent(index, count);
        if let Some((_, change)) = changes.next_if(|(at, _)| **at == index) {
            pages.change(change, plan.styles.numerals);
            if change.start.is_some() {
                work.restarts.push(index)
            }
        }
        let leaf = |i: usize| matches!(items[i].content, Content::Control(Control::Leaf));
        if let Some(&(i, n)) = placed.fixed.get(&index).filter(|(i, _)| !leaf(*i)) {
            let mut titles = Vec::new();
            let mut page = match &items[i].content {
                Content::Control(Control::Sheets(set)) => {
                    let leaf = &set.pages[n];
                    titles = leaf.titles();
                    pages.compose_sheet(leaf, leaf.resolve_marks(&labels, worker, stats, job)?)
                }
                Content::Control(Control::Comic { fence, text, .. }) => {
                    let id = items[i].id;
                    let board = if n == 0 {
                        let (first, second) = comic::compose(
                            plan,
                            worker,
                            id,
                            *fence,
                            comic::Target::Page(index),
                            job.cancel,
                            diagnostics,
                        )?;
                        facing = second;
                        first
                    } else {
                        facing.take().ok_or(Error::InvalidPosition)?
                    };
                    let board = board.with_text(text.as_ref().and_then(|t| t.get(n)?.clone()));
                    comic::page(pages, plan.styles, id, board, facing.is_none())
                }
                _ => return Err(Error::InvalidPosition),
            };
            let begin = from;
            while placed.slices.get(from).is_some_and(|s| s.page == index) {
                from += 1
            }
            if begin < from {
                notes::on_sheet(&geometry, &mut page, items, &placed.slices[begin..from], &placed.space)?;
            }
            parts.apply(plan, &mut page, None)?;
            super::sections::apply(plan, &mut page);
            let paint = coloured(plan, &mut page)?;
            let plan = &Plan { styles: paint.as_deref().unwrap_or(plan.styles), ..*plan };
            super::headings::publish(plan, &titles, &mut page, extent, worker, work, diagnostics)?;
            super::parts::design_rows(plan, worker, &mut page, &pages.heading, extent, diagnostics)?;
            pages.deliver(plan, worker, page, Some(extent), job)?;
            continue;
        }
        let opening = placed.parts.get(&index);
        let style = opening.map_or(style, |(_, sheet)| sheet.as_ref());
        let frames = style.slots(index, plan.styles.body.rtl);
        let mut fragments = vec![];
        let mut divider = None;
        if let Some((id, _)) = opening {
            let mut page = pages.build(style, Arc::default(), Arc::default());
            parts.apply(plan, &mut page, Some((index, *id)))?;
            let layout = super::parts::Opening { page: &page, total: extent, chapter: &pages.heading, plan, row: None };
            let (heading, band) = layout.compose(worker, diagnostics)?;
            page.part_band = Some(band);
            fragments.push(heading);
            divider = Some(page);
        }
        let content = style.content_area(index);
        let mut titles = Vec::new();
        let mut bands = bands::Bands::new(placed, index, content, style, frames);
        let begin = from;
        while from < placed.slices.len() && placed.slices[from].page == index {
            let s = &placed.slices[from];
            from += 1;
            let item = placed.shown(items, s);
            if matches!(item.role, Role::Heading(1))
                && let Some(chapter) = plan.outline.chapters.get(&item.id)
            {
                pages.heading = chapter.clone();
            }
            let frame = bands.rect(s, item);
            let mut piece = bands.fragment(&geometry, item, s, frame);
            if let Content::Display(d) = &item.content
                && let Some(objects::Frame::Plate(area)) = d.frame
            {
                piece.spread_plate(area, style, index);
            }
            if let Content::Display(d) = &item.content
                && let Some(objects::Frame::Upright { ignored, .. }) = d.frame
            {
                let code = if ignored {
                    Some(("rotateIgnoredVertical", "an upright resource in vertical flow cannot turn again"))
                } else if d.floating.is_none()
                    && s.page > 0
                    && s.item > 0
                    && items[s.item - 1].lines() != 0
                    && s.y < FIT_EPS
                    && fragments.is_empty()
                {
                    Some(("resourceMoved", "the inline resource moved to a fresh frame"))
                } else {
                    None
                };
                if let Some((code, message)) = code {
                    let mut finding = Diagnostic::warning(code, message);
                    finding.source = crate::vdt::placement_source(
                        plan.doc,
                        &plan.chapters[item.id.chapter],
                        item.id.index,
                        &item.role,
                        item.anchor.as_deref(),
                    );
                    finding.page = Some(index);
                    if let Some(key) = &item.anchor {
                        work.media.push((diagnostics.len(), key.clone()));
                    }
                    diagnostics.push(finding);
                }
            }
            unwrapped::tell(plan, (placed, from - 1), items, &piece, diagnostics);
            if let Content::Inset(inset) = &item.content {
                if s.lines.end == inset.rows()
                    && let Some(overflow_px) = placed.callout_excess.get(&s.item).copied().or_else(|| {
                        // Floats bypass the inline cutter. Measure the actual
                        // slice in its final slot, including a bottom float
                        // whose top can be above the head of the column.
                        if !s.floating || inset.floating.is_none() {
                            return None;
                        }
                        let depth = style.writing.depth(piece.bounds);
                        let excess = (s.y + depth - style.writing.depth(frame)).max(-s.y);
                        (excess > FIT_EPS).then_some(excess)
                    })
                {
                    let mut d = Diagnostic::warning(
                        "calloutOverflow",
                        format!("Callout extends {overflow_px} px beyond column {}", s.column),
                    );
                    d.page = Some(index);
                    d.source = authored(plan, item);
                    let detail = crate::vdt::CalloutOverflow { column: s.column, overflow_px };
                    work.callout_overflows.push((diagnostics.len(), detail));
                    diagnostics.push(d);
                }
            } else if let Content::Display(crate::layout::Display { adjust, .. }) = &item.content
                && let Some((share, row)) = adjust.crop
                && s.floating
            {
                let mut d = Diagnostic::warning("floatCropped", "a picture is cropped within its safe area");
                d.page = Some(index);
                d.source = authored(plan, item);
                d = d.with("resourceId", item.anchor.as_deref()).with("share", (share * 1000.).round() / 1000.);
                diagnostics.push(if row { d.with("reason", "row") } else { d });
            } else if let Content::Display(crate::layout::Display { adjust, .. }) = &item.content
                && let Some(scale) = adjust.scale
                && s.floating
            {
                let mut d = Diagnostic::warning("floatShrunk", "a picture is smaller to fit the room of its slot");
                d.page = Some(index);
                d.source = authored(plan, item);
                d = d.with("resourceId", item.anchor.as_deref()).with("scale", (scale * 1000.).round() / 1000.);
                let over = (s.y + s.depth - style.writing.depth(frame)).round();
                diagnostics.push(if over > 0. { d.with("overflowPx", over) } else { d });
            } else if (s.floating && s.y < -FIT_EPS)
                || s.y + lists::inked(plan.styles, item, s) > style.writing.depth(frame) + FIT_EPS
            {
                // An object across the page is told of as a box is.
                let own =
                    if style.writing.vertical() { style.writing.depth(piece.bounds) } else { piece.drawn_depth() };
                let over = s.y + own - style.writing.depth(frame);
                let wide = item.style.span && !s.floating && matches!(item.role, Role::Figure | Role::Table);
                let mut d = if wide && over > 0.5 {
                    let detail = crate::vdt::CalloutOverflow { column: 0, overflow_px: over };
                    work.callout_overflows.push((diagnostics.len(), detail));
                    Diagnostic::warning("calloutOverflow", format!("block extends {over} px beyond the page"))
                } else {
                    Diagnostic::warning("frame-overflow", format!("block extends beyond frame {}", s.column))
                };
                d.page = Some(index);
                d.source = crate::vdt::placement_source(
                    plan.doc,
                    &plan.chapters[item.id.chapter],
                    item.id.index,
                    &item.role,
                    item.anchor.as_deref(),
                );
                diagnostics.push(d)
            }
            let first = fragments.len();
            bands.push(&geometry, item, s, piece, &mut fragments);
            item.titles(&fragments, first, &mut titles);
        }
        if placed.slices[begin..from].iter().all(|s| s.floating) {
            let after = |s: &&Slice| placed.space.after.get(&s.item) == Some(&index);
            for s in placed.slices[begin..from].iter().filter(after) {
                let mut d = beside(plan, &items[s.item], "afterText", "an object stands beside no text");
                d.page = Some(index);
                diagnostics.push(d);
            }
        }
        let mut columns = bands.finish();
        notes::uncap(plan.styles, &mut columns, &fragments, |column, depth| {
            let (top, free) = placed.space.area(index as u32, column as u32, depth);
            top + free
        });
        let areas = notes::finish(plan.styles, &columns, &mut fragments, 0);
        let mut page = if let Some(mut page) = divider {
            page.columns = columns;
            page.fragments = fragments.into();
            page
        } else {
            pages.build(style, columns, fragments.into())
        };
        if !areas.is_empty() {
            page.note_areas = areas.into();
        }
        while padding.peek().is_some_and(|p| p.pages.end <= index) {
            padding.next();
        }
        let mut mark = None;
        // The page of a part can also be the one that a break pads.
        if (page.fragments.is_empty() || opening.is_some())
            && let Some(pad) = padding.peek().filter(|p| p.pages.contains(&index))
        {
            page.role = PageRole::Blank;
            page.blank_reason = Some(pad.reason);
            if pad.reason == BlankReason::Parity {
                mark = placed.parts.get(&pad.pages.end).map(|(id, _)| (pad.pages.end, *id));
            }
            if pad.reason == BlankReason::Parity && index == pad.pages.start {
                placed.inherit_on(&mut page, pad.pages.end, from, items, plan, &mut pages.heading);
            }
        }
        if opening.is_none() {
            parts.apply(plan, &mut page, mark)?;
        }
        super::sections::apply(plan, &mut page);
        let paint = coloured(plan, &mut page)?;
        let plan = &Plan { styles: paint.as_deref().unwrap_or(plan.styles), ..*plan };
        super::headings::publish(plan, &titles, &mut page, extent, worker, work, diagnostics)?;
        super::parts::design_rows(plan, worker, &mut page, &pages.heading, extent, diagnostics)?;
        pages.deliver(plan, worker, page, Some(extent), job)?;
    }
    if !placed.space.lost.is_empty() {
        let set: std::collections::BTreeSet<_> = placed.slices.iter().map(|s| s.item).collect();
        for &item in placed.space.lost.difference(&set) {
            diagnostics.push(beside(plan, &items[item], "unplaced", "an object found no place on any page"));
        }
    }
    Ok(())
}

/// The source of an object: a box with its closing fence, or the block that
/// calls for a figure.
fn authored(plan: &Plan<'_>, item: &Item) -> Option<crate::SourceRange> {
    let chapter = &plan.chapters[item.id.chapter];
    match &item.content {
        Content::Inset(inset) => chapter.range(item.id.index).map(|range| {
            // An exercise goes on to the fence that closes it.
            let exercise = plan.exercises.at(item.id).filter(|e| e.start == item.id);
            let last = chapter.range(exercise.map_or(inset.end, |e| e.end - 1));
            crate::SourceRange { end: last.map_or(range.end, |r| r.end), ..range }
        }),
        _ => crate::vdt::placement_source(plan.doc, chapter, item.id.index, &item.role, item.anchor.as_deref()),
    }
}

/// A finding about an object that stands apart from the text.
fn beside(plan: &Plan<'_>, item: &Item, code: &'static str, message: &str) -> Diagnostic {
    let mut d = Diagnostic::warning(code, message);
    d.source = authored(plan, item);
    match (&item.content, &item.anchor) {
        (Content::Display(_), Some(id)) => d.with("resourceId", id.as_ref()),
        _ => d,
    }
}
