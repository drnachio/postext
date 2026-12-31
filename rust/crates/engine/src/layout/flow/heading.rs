//! Mid-page page-wide headings close the preceding band above their
//! top margin. Keep the two edges distinct through physical placement.
use super::{
    Content, Control, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Role, Slice,
    floats, others::Others,
};
use crate::BlockKind;

use postext_layout::paginate::{BLOCK_F64_STRIDE, FlowRemainder, SLICE_F64_STRIDE, paginate_flow_run};

#[derive(Clone, Copy)]
pub(super) struct Boundary {
    pub bottom: f64,
    pub top: f64,
    pub reservation: Option<f64>,
    /// The hidden title that opens the band below.
    pub hidden: Option<usize>,
}

impl Pagination {
    /// The boundary that this slice stands under, when it is a hidden title.
    pub(super) fn opened(&self, s: &Slice) -> Option<&Boundary> {
        let mut here = self.boundaries.range((s.page, 0)..(s.page + 1, 0)).map(|(_, b)| b);
        here.find(|b| b.hidden == Some(s.item) && (b.top - s.y).abs() < 0.02)
    }
    /// Whether the slice begins a band of its page.
    pub(super) fn opens(&self, s: &Slice) -> bool {
        s.wide && !s.floating || self.opened(s).is_some()
    }
    /// Whether this part of an item comes first in the columns of a band.
    pub(super) fn heads(&self, (item, piece, _): super::cuts::Opens) -> bool {
        let text = || self.slices.iter().filter(|s| !s.floating);
        let part = text().enumerate().filter(|(_, s)| s.item == item).nth(piece as usize);
        let before = |n: usize| n.checked_sub(1).and_then(|n| text().nth(n));
        part.is_some_and(|(n, s)| before(n).is_none_or(|b| b.page != s.page || b.wide || self.opened(s).is_some()))
    }
}

/// The room that a title keeps for the spaces written under it, up to the next
/// block with text of its own. Text in an object that floats is such a block.
pub(super) fn space_after(plan: &Geometry<'_>, title: &Item, next: Option<&Item>) -> f64 {
    let Some(chapter) = plan.chapters.get(title.id.chapter) else { return 0. };
    let blocks = (title.id.index + 1..).map_while(|i| Some((i, chapter.block(i)?)));
    // The lines of a list that the book makes are items of its block.
    let own = next.filter(|n| n.id.chapter == title.id.chapter).map(|n| n.id.index);
    let mut lines = 0.;
    for (i, b) in blocks.filter(|(_, b)| b.footnote.is_none()) {
        match &b.kind {
            BlockKind::Begin(_) | BlockKind::End(_) => (),
            BlockKind::Directive(name) if &**name == "space" => {
                lines += crate::markup::space::lines(b.attrs.get("lines").map(String::as_str));
            }
            BlockKind::Directive(name) if own != Some(i) || !LISTS.contains(&name.as_ref()) => (),
            _ => break,
        }
    }
    lines * plan.styles.body.text.leading
}

/// Whether something follows `last` in the text, and whether it is a title.
/// The text of a part or of a composed page counts, as does a directive.
pub(super) fn ahead(plan: &Geometry<'_>, last: &Item, next: Option<&Item>) -> Option<bool> {
    let Some(next) = next else { return parted(plan, last) };
    match &next.content {
        Content::Control(Control::Part(_) | Control::EndPart | Control::PageFence | Control::Sheets(_)) => {
            written_next(plan, last, Some(next)).map(titles)
        }
        Content::Control(Control::Break { manual: false, .. }) => parted(plan, last),
        Content::Control(_) => Some(false),
        _ => Some(meets(plan, last, next)),
    }
}

/// The block written after that of an item. `next` is the item set after it.
pub(super) fn written_next<'a>(plan: &Geometry<'a>, item: &Item, next: Option<&Item>) -> Option<&'a crate::Block> {
    let chapter = plan.chapters.get(item.id.chapter)?;
    let own = next.filter(|n| n.id.chapter == item.id.chapter).map(|n| n.id.index);
    let mut rest = (item.id.index + 1..).map_while(|i| Some((i, chapter.block(i)?)));
    let shown = |(i, b): &(usize, &crate::Block)| matches!(b.kind, BlockKind::Directive(_)) && own == Some(*i);
    rest.find(|at| shown(at) || !quiet(at.1)).map(|(_, b)| b)
}

/// The lists that the book makes.
const LISTS: [&str; 6] = ["toc", "index", "glossary", "bibliography", "references", "solutions"];

/// Whether a block is no text of its own: a fence, a note, or a list that the
/// book makes. The lines of such a list are items, and one without lines
/// prints nothing. An instruction, such as `:::terms`, is none of these.
fn quiet(b: &crate::Block) -> bool {
    b.footnote.is_some()
        || match &b.kind {
            BlockKind::Begin(_) | BlockKind::End(_) => true,
            BlockKind::Directive(name) => LISTS.contains(&name.as_ref()),
            _ => false,
        }
}

pub(super) fn titles(b: &crate::Block) -> bool {
    matches!(b.kind, BlockKind::Heading(_))
}

/// Whether the next item is a title. What is written between two titles, a
/// space or an object that floats, parts them.
pub(super) fn meets(plan: &Geometry<'_>, item: &Item, next: &Item) -> bool {
    let written = |i: &Item| plan.chapters.get(i.id.chapter).and_then(|c| c.block(i.id.index)).is_some_and(titles);
    let between = |b: &crate::Block| !titles(b) && written(next);
    matches!(next.role, Role::Heading(_))
        && !(matches!(item.role, Role::Heading(_)) && written_next(plan, item, Some(next)).is_some_and(between))
}

/// Whether an item is a title in a run of them, `follows` being whether the
/// next item is one too. The grid then waits for the last title.
pub(super) fn runs(plan: &Geometry<'_>, item: &Item, next: Option<&Item>, follows: bool) -> bool {
    matches!(item.role, Role::Heading(_)) && (follows || written_next(plan, item, next).is_some_and(titles))
}

/// The title that ends a chapter keeps the room of a text when its source goes
/// on, as with an object that floats. A note is no part of the text.
fn parted(plan: &Geometry<'_>, last: &Item) -> Option<bool> {
    if !matches!(last.role, Role::Heading(_)) {
        return None;
    }
    (!titles(written_next(plan, last, None)?)).then_some(false)
}

/// A title across the page that may stand under the text of its page. A
/// hidden one takes no room there once the band is open.
pub(super) struct Banded {
    depth: f64,
    before: f64,
    after: f64,
}

pub(super) fn banded(item: &Item) -> Option<Banded> {
    match &item.content {
        Content::Designed(head) if item.style.span && !head.start_page => {
            Some(Banded { depth: head.depth, before: item.style.before, after: item.style.after })
        }
        Content::HeadingAnchor(anchor) => {
            item.style.opens_band.map(|(before, after)| Banded { depth: anchor.depth, before, after })
        }
        _ => None,
    }
}

/// The objects of the pages, and the blocks as other columns measure them.
type Placed<'a, 'b> = (&'a floats::Seats<'b>, Option<&'a Others>);

/// An item that leaves the columns above it to go across the page.
pub(super) fn opens_band(item: &Item) -> bool {
    item.style.span || item.style.opens_band.is_some()
}

impl Flow {
    /// A page-wide title and the following column headings belong to
    /// separate solver runs. Probe the latter with the former already
    /// placed. A request to rewind past this run is the signal to move
    /// the spanning title too. Reuse the solver's spacing decisions.
    fn keep_headings(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        first: usize,
        cfg: FlowRunConfig,
        ((seats, others), top, room): (Placed<'_, '_>, f64, f64),
        boxes: bool,
    ) -> Option<f64> {
        let following = &items[1..];
        let count = following
            .iter()
            .take(4096)
            .take_while(|n| {
                matches!(n.role, Role::Heading(_)) && !opens_band(n) && n.style.break_before == PageBreak::Auto
            })
            .count();
        let title = &items[0];
        let room = self.room_for_titles(seats, items, first, (top, room))?;
        // Over text its band closes on the grid, and the space above the text
        // goes under that. The next title only leaves the wider space.
        let (used_height, pending_spacing) = if count == 0 && on_grid(plan, title) {
            (super::panels::snap(title.height() + title.style.after, cfg.baseline_grid), 0.)
        } else {
            (title.height(), title.style.after)
        };
        let start = FlowCursor {
            used_height,
            pending_spacing,
            // The previous band gives this run somewhere to move from.
            blocks_in_col: 2,
            trailing_headings: 1,
            ..FlowCursor::default()
        };
        // A short paragraph can pass lookahead yet have no valid
        // split. Probe the actual lines when the protected head and
        // tail overlap. Long paragraphs stay in lookahead only.
        let probe = count
            + usize::from(following.get(count).is_some_and(|next| {
                next.splittable()
                    && !opens_band(next)
                    && next.style.break_before == PageBreak::Auto
                    && next.lines() < next.style.widows.saturating_add(next.style.orphans)
            }));
        if probe == 0 {
            return None;
        }
        self.heading_follows = false;
        self.external_next = false;
        self.following_space = 0.;
        let n = following.len().min(count + 1);
        self.pack(plan, &following[..n], first + 1, cfg, following.get(n));
        // The spanning title lives in the preceding run. Pass its keep
        // to the first body block just as pack does within a run.
        if count == 0 {
            self.ints[1] |= super::BLK_FLAG_KEEP_WITH_NEXT;
        }
        for (i, title) in items.iter().take(count).enumerate() {
            let extra = plan.levers.above(first + 1 + i) + items[1 + i].skip;
            if extra > 0. {
                let before = &mut self.dimensions[i * BLOCK_F64_STRIDE + 1];
                *before = if i == 0 && items[1].skip > 0. && on_grid(plan, title) {
                    // The band of the title closes over a written space.
                    let foot = super::panels::snap(title.height() + title.style.after, cfg.baseline_grid);
                    foot - title.height() + *before + extra
                } else {
                    before.max(title.style.after) + extra
                };
            }
        }
        // The space written over the text counts with its first lines.
        let text = |n: &&Item| count > 0 && matches!(n.content, Content::Text { .. });
        let gap = following.get(count).filter(text).map_or(0., |n| space_after(plan, &following[count - 1], Some(n)));
        paginate_flow_run(
            probe,
            &self.ints,
            &self.dimensions,
            FlowRunConfig { col_height: room - gap, cols_per_page: 1, ..cfg },
            start,
            &mut self.output,
        );
        let mut under = self.output.cursor;
        let below = following.get(count).filter(|n| count > 0 && matches!(n.content, Content::Inset(_)));
        under.used_height += below.map_or(0., |n| n.skip);
        // A space over the box needs its room, and the first lines theirs.
        let least = plan.styles.body.widows.max(1) as f64 * cfg.baseline_grid;
        let spaced = below.is_some_and(|n| n.skip > 0.) && under.used_height + least > room + FIT_EPS;
        // The titles leave with a box that finds no room under the last one.
        // At the head of the page they stay, and the box leaves alone.
        let boxed = below.filter(|_| boxes).is_some_and(|next| {
            // As the first column measures it.
            let next = others.and_then(|o| o.at(first + 1 + count, (self.cursor.page_index, 0))).map_or(next, |o| o);
            let Content::Inset(frame) = &next.content else { return false };
            let at = super::panels::origin(under, next.style.before, frame.snap_top, cfg.baseline_grid);
            frame.floating.is_none()
                && !next.style.span
                && next.style.break_before == PageBreak::Auto
                && next.height() > room - at + FIT_EPS
                && (!super::panels::can_split(next, cfg)
                    || frame.cut(Default::default(), room - at, cfg.col_height).is_none())
        });
        (boxed || spaced || self.output.blocks_consumed < probe as u32)
            .then(|| self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter().map(|s| s[1]).sum())
    }

    /// The depth of the notes that the first lines under a title at `top` call
    /// for in the first column.
    fn notes_under(&mut self, seats: &floats::Seats<'_>, items: &[Item], first: usize, top: f64) -> f64 {
        let Some(next) = items.first().filter(|i| i.splittable()) else { return 0. };
        let lines = super::events::lines(items, first, None);
        let least = (super::events::begins(next) / next.height().max(0.01)).round() as usize;
        let mark = self.live.mark(seats);
        // The band that ends over the title has nothing to do with it.
        self.live.cut_at(None, false);
        self.live.enter(seats, self.cursor.page_index, self.band + 1, top, false);
        let notes = if self.live.divides(seats, 0, (first, 0), next.height(), &lines) {
            0.
        } else {
            self.live.owed(seats, 0, first, (first, least), &lines)
        };
        self.live.back(&mark);
        notes
    }

    pub(super) fn heading_band(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        first: usize,
        cfg: FlowRunConfig,
        (seats, others): Placed<'_, '_>,
        out: &mut Pagination,
    ) -> crate::Result<()> {
        let item = &items[0];
        let page = self.cursor.page_index;
        let Some(Banded { depth, before, after }) = banded(item) else {
            // A title that starts its page leaves it too, with the titles after
            // it, when the objects between them take the room of what follows.
            let opens = matches!(&item.content, Content::Designed(head) if item.style.span && head.start_page);
            if cfg.cols_per_page > 1
                && opens
                && item.style.keep_next
                && self.top == 0.
                && self.cursor.blocks_in_col == 0
            {
                let limit = self.group(page).available(page, 0, true, cfg.col_height);
                let at = ((seats, others), 0., limit);
                let left = self.room_for_titles(seats, items, first, (0., limit));
                if left.is_some_and(|left| left < cfg.col_height - cfg.baseline_grid)
                    && let Some(spacing) = self.keep_headings(plan, items, first, cfg, at, false)
                {
                    // So does the space written over the title after it.
                    let spacing = spacing.max(items[1].skip);
                    if spacing > 0. {
                        out.heading_space.insert((page as usize, self.band + 1, 0), spacing);
                    }
                    let foot = super::panels::snap(item.height() + item.style.after, cfg.baseline_grid);
                    let left = Boundary { bottom: 0., top: 0., reservation: Some(foot), hidden: None };
                    out.boundaries.insert((page as usize, self.band), left);
                    self.pass_titles(seats, items, first, foot);
                    self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                }
            }
            return Ok(());
        };
        if out.parts.contains_key(&(page as usize)) {
            return Ok(());
        }
        let mut last = None::<f64>;
        for s in out.slices.iter().rev().take_while(|s| s.page == page as usize) {
            if s.wide && !s.floating && last.is_none() && self.cursor.blocks_in_col == 0 {
                // A fresh band after a spanning figure has no text to close.
                let room = self.group(page).available(page, 0, true, cfg.col_height) - self.top;
                let titles = items.get(1).is_some_and(|n| matches!(n.role, Role::Heading(_)));
                if titles
                    && item.style.keep_next
                    && self.keep_headings(plan, items, first, cfg, ((seats, others), self.top, room), true).is_some()
                {
                    self.pass_titles(
                        seats,
                        items,
                        first,
                        self.top + super::panels::snap(depth + after, cfg.baseline_grid),
                    );
                    self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                }
                return Ok(());
            }
            last = Some(last.unwrap_or(0.).max(s.y + s.depth + out.gap(s)));
            if s.wide && !s.floating {
                break;
            }
        }
        let grid = cfg.baseline_grid;
        let snap = |y: f64| ((y - 0.01) / grid).ceil() * grid;
        let group = self.group(page);
        let offset = group.offset(page, 0, true);
        let Some(last) = last else {
            // Only pictures stand above it. It leaves them if its text does.
            let limit = offset + group.available(page, 0, true, cfg.col_height);
            let room = limit - self.top - offset;
            let noted = |flow: &mut Self| {
                let next = items.get(1).filter(|n| !matches!(n.role, Role::Heading(_)));
                let notes = flow.notes_under(seats, &items[1..], first + 1, flow.top);
                notes > 0.
                    && next.is_some_and(|n| snap(depth + after) + super::events::begins(n) + notes > room + FIT_EPS)
            };
            // An object written under it can leave the page no room as well.
            let short = |flow: &mut Self| {
                let left = flow.room_for_titles(seats, items, first, (flow.top, room));
                left.is_some_and(|left| left < cfg.col_height - grid)
            };
            let kept = item.style.keep_next
                && (offset > 0. || short(self))
                && self.keep_headings(plan, items, first, cfg, ((seats, others), self.top, room), false).is_some();
            if kept && cfg.cols_per_page > 1 {
                let foot = self.top + snap(depth + after);
                let left = Boundary { bottom: self.top, top: self.top, reservation: Some(foot), hidden: None };
                out.boundaries.insert((page as usize, self.band), left);
                self.pass_titles(seats, items, first, foot);
            }
            if kept || item.style.keep_next && (offset > 0. || short(self)) && noted(self) {
                self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            }
            return Ok(());
        };
        let bottom = snap(last.max(self.top + offset));
        let top = snap(bottom + self.cursor.owed(true).max(before));
        let limit = offset + group.available(page, 0, true, cfg.col_height);
        let body = &plan.styles.body;
        let title = depth + after;
        let min_lines = body.widows.max(1);
        let waiting = self.balance
            && self.live.waiting()
            && !out.caps.contains_key(&(page as usize, self.band))
            && !self.level(out, cfg.cols_per_page, grid + 0.5);
        if waiting || top + title + min_lines as f64 * grid > limit + FIT_EPS {
            self.close(plan, seats, first)?;
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            self.live.titled(seats, self.cursor.page_index);
            return Ok(());
        }
        // A later keep can remove the heading from the band it just
        // opened. The closed columns and empty receivers remain visible.
        let key = (page as usize, self.band);
        out.boundaries
            .insert(key, Boundary { bottom, top, reservation: None, hidden: (!item.style.span).then_some(first) });
        // A cap is offered at a visit to a particular band. If the
        // preceding cut brings the title onto this sheet, the first
        // trial belonged to a different visit and cannot be reused.
        let mut prior = None;
        if self.balance
            && item.style.keep_next
            && let Some(previous) = out.caps.get(&key)
            && previous.natural > bottom + FIT_EPS
        {
            let at = snap(snap(previous.natural) + self.cursor.owed(true).max(before));
            prior = Some(at);
            self.deferred_cap = at + title + min_lines as f64 * grid > limit + FIT_EPS
                || self.keep_headings(plan, items, first, cfg, ((seats, others), at, limit - at), true).is_some();
        }
        // Under a written space, the next title or box needs that space and the
        // first lines of a text. Without them the title does not enter.
        if item.style.keep_next
            && let Some(next) = items.get(1).filter(|n| n.skip > 0. && n.style.break_before == PageBreak::Auto)
            && matches!((&next.role, &next.content), (Role::Heading(_), _) | (_, Content::Inset(_)))
        {
            let below = if on_grid(plan, item) { snap(title) } else { title };
            if top + below + min_lines as f64 * grid + next.skip > limit + FIT_EPS {
                self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                return Ok(());
            }
        }
        if item.style.keep_next
            && let Some(next) = items.get(1)
            && !matches!(next.role, Role::Heading(_))
        {
            let title = item.height() + item.style.after;
            let below = if on_grid(plan, item) { snap(title) } else { title };
            let min_lines = min_lines.max(next.initial().map_or(1, |cap| cap.sink));
            let gap = space_after(plan, &items[0], items.get(1));
            // Where only spaces follow it on the page, they end at the cut
            // that closes its own band, and it needs no more than that. A box
            // that would stand under it on a page of its own is in the cut too.
            let silent = |i: &&Item| matches!(i.content, Content::Control(Control::Skip(_) | Control::Number(_)));
            let spaces = items[1..].iter().take_while(silent).count();
            let ends = items
                .get(1 + spaces)
                .is_none_or(|i| matches!(i.content, Content::Control(_)) || i.style.break_before == PageBreak::Page);
            let lines = ((below + gap / f64::from(cfg.cols_per_page) - 0.01) / grid).ceil();
            let held = self.balance
                && cfg.cols_per_page > 1
                && gap > 0.
                && ends
                && top + lines * grid <= limit + 0.5
                && !seats.shares_page(first..first + 1 + spaces, below);
            if let Content::Inset(frame) = &next.content
                && !(next.style.span && cfg.cols_per_page > 1)
                && next.style.break_before == PageBreak::Auto
            {
                // A box starts a separate run. Ask the same cut solver
                // for the first fragment before committing the title.
                if let Some(old) = prior
                    && super::panels::can_split(next, cfg)
                {
                    let never_entered = old + title + min_lines as f64 * grid > limit + FIT_EPS;
                    let first = if never_entered { 0. } else { old };
                    let old_room = limit - first - below - gap;
                    let above = if frame.snap_top { snap(next.style.before) } else { next.style.before };
                    self.deferred_cap =
                        !never_entered && frame.cut(Default::default(), old_room - above, cfg.col_height).is_none();
                }
                let at = top + below + gap + next.style.before;
                let room = limit - if frame.snap_top { snap(at) } else { at };
                if next.height() > room + FIT_EPS
                    && (!super::panels::can_split(next, cfg)
                        || frame.cut(Default::default(), room, cfg.col_height).is_none())
                {
                    self.deferred_cap = false;
                    if let Some(band) = out.boundaries.get_mut(&key) {
                        band.reservation = Some(snap(top + item.height()).min(cfg.col_height));
                    }
                    self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                    return Ok(());
                }
            }
            let notes = self.notes_under(seats, &items[1..], first + 1, top);
            let noted = notes > 0. && top + below + super::events::begins(next) + gap + notes > limit + FIT_EPS;
            let short = !held && top + below + min_lines as f64 * grid + gap > limit + FIT_EPS;
            if noted
                && !short
                && let Some(band) = out.boundaries.get_mut(&key)
            {
                band.reservation = Some(snap(top + below).min(cfg.col_height));
            }
            if short || noted {
                self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                return Ok(());
            }
        }
        // First check the minimum against the snapped title. Only
        // a title that entered its band can leave a reservation behind.
        if item.style.keep_next
            && let Some(spacing) =
                self.keep_headings(plan, items, first, cfg, ((seats, others), top, limit - top), true)
        {
            // The space under the title closes its band where text follows it.
            let titles = items.get(1).is_some_and(|n| matches!(n.role, Role::Heading(_)));
            let foot = if titles || !on_grid(plan, item) { item.height() } else { item.height() + item.style.after };
            if let Some(band) = out.boundaries.get_mut(&key) {
                band.reservation = Some(snap(top + foot).min(cfg.col_height));
            }
            if spacing > 0. {
                out.heading_space.insert((key.0, key.1 + 1, 0), spacing);
            }
            self.pass_titles(seats, items, first, snap(top + title));
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            return Ok(());
        }
        self.cursor = FlowCursor { page_index: page, ..FlowCursor::default() };
        self.top = top - offset;
        if !item.style.span {
            // Nothing is drawn across the page. The columns go on here.
            self.top = top;
            self.band += 1;
            (self.opener_above, self.opener_keeps) = (false, false);
            self.live.enter(seats, page, self.band, self.top, false);
        }
        Ok(())
    }
}

/// Whether the band of a title ends on the grid.
fn on_grid(plan: &Geometry<'_>, title: &Item) -> bool {
    title.style.snap || plan.styles.settings["bodyText"]["snapTopToGrid"] == true
}

/// The part of the space above a heading that a column head keeps when it
/// may drop whole grid lines only. A run of headings counts as one box,
/// down to the margin of the last one.
pub(super) fn remainder(
    plan: &Geometry<'_>,
    items: &[Item],
    at: usize,
    (run, follows): (bool, bool),
) -> Option<FlowRemainder> {
    let plain = |item: &Item| {
        matches!((&item.role, &item.content), (Role::Heading(_), Content::Text { .. }))
            && !item.style.span
            && !item.style.hidden
            && item.style.band.is_none()
    };
    let first = &items[at];
    if !plain(first) || !first.style.snap {
        return None;
    }
    let above = plan.styles.body.after.max(first.style.before);
    let mut depth = first.height() * first.lines() as f64;
    let mut last = first;
    if run {
        for item in items[at + 1..].iter().take_while(|i| matches!(i.role, Role::Heading(_))) {
            if !plain(item) {
                return None;
            }
            depth += last.style.after.max(item.style.before) + item.height() * item.lines() as f64;
            last = item;
        }
        // The run goes on in a page-wide title.
        if follows && items[at + 1..].iter().all(|i| matches!(i.role, Role::Heading(_))) {
            return None;
        }
    }
    last.style.snap.then_some(FlowRemainder { above, depth: depth + last.style.after })
}
