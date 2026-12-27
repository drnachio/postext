//! Mid-page page-wide headings close the preceding band above their
//! top margin. Keep the two edges distinct through physical placement.
use super::{
    Content, Control, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Role, Slice,
    floats,
};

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
}

pub(super) fn space_after(items: &[Item]) -> f64 {
    let mut sum = 0.;
    for item in items {
        match &item.content {
            Content::Control(Control::Skip(amount)) => sum += *amount,
            Content::Control(Control::Break { manual: true, .. } | Control::Number(_)) => (),
            _ => return sum + item.skip,
        }
    }
    sum
}

/// Whether something follows `last` in the text, and whether it is a title.
/// The text of a part or of a composed page counts, as does a directive.
pub(super) fn ahead(plan: &Geometry<'_>, last: &Item, next: Option<&Item>) -> Option<bool> {
    let Some(next) = next else { return parted(plan, last) };
    match &next.content {
        Content::Control(Control::Part(_) | Control::EndPart | Control::PageFence | Control::Sheets(_)) => {
            written_next(plan, last).map(titles)
        }
        Content::Control(Control::Break { manual: false, .. }) => parted(plan, last),
        Content::Control(_) => Some(false),
        _ => Some(meets(plan, last, next)),
    }
}

/// The block written after that of an item. A fence is none.
pub(super) fn written_next<'a>(plan: &Geometry<'a>, item: &Item) -> Option<&'a crate::Block> {
    let chapter = plan.chapters.get(item.id.chapter)?;
    let mut rest = (item.id.index + 1..).map_while(|i| chapter.block(i));
    rest.find(|b| !matches!(b.kind, crate::BlockKind::Begin(_) | crate::BlockKind::End(_)))
}

pub(super) fn titles(b: &crate::Block) -> bool {
    matches!(b.kind, crate::BlockKind::Heading(_))
}

/// Whether the next item is a title. A space written between two titles
/// parts them, though it goes with the second one.
pub(super) fn meets(plan: &Geometry<'_>, item: &Item, next: &Item) -> bool {
    let space = |b: &crate::Block| matches!(&b.kind, crate::BlockKind::Directive(name) if &**name == "space");
    matches!(next.role, Role::Heading(_))
        && !(matches!(item.role, Role::Heading(_)) && written_next(plan, item).is_some_and(space))
}

/// The title that ends a chapter keeps the room of a text when its source goes
/// on, as with an object that floats. A note is no part of the text.
fn parted(plan: &Geometry<'_>, last: &Item) -> Option<bool> {
    if !matches!(last.role, Role::Heading(_)) {
        return None;
    }
    let chapter = plan.chapters.get(last.id.chapter)?;
    let mut rest = (last.id.index + 1..).map_while(|i| chapter.block(i));
    let block = rest
        .find(|b| !matches!(b.kind, crate::BlockKind::Begin(_) | crate::BlockKind::End(_)) && b.footnote.is_none())?;
    (!matches!(block.kind, crate::BlockKind::Heading(_))).then_some(false)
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
        room: f64,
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
        let start = FlowCursor {
            used_height: title.height(),
            pending_spacing: title.style.after,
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
        self.pack(plan, &following[..following.len().min(count + 1)], first + 1, cfg);
        // The spanning title lives in the preceding run. Pass its keep
        // to the first body block just as pack does within a run.
        if count == 0 {
            self.ints[1] |= super::BLK_FLAG_KEEP_WITH_NEXT;
        }
        for (i, title) in items.iter().take(count).enumerate() {
            let extra = plan.levers.above(first + 1 + i) + items[1 + i].skip;
            if extra > 0. {
                let before = &mut self.dimensions[i * BLOCK_F64_STRIDE + 1];
                *before = before.max(title.style.after) + extra;
            }
        }
        paginate_flow_run(
            probe,
            &self.ints,
            &self.dimensions,
            FlowRunConfig { col_height: room, cols_per_page: 1, ..cfg },
            start,
            &mut self.output,
        );
        (self.output.blocks_consumed < probe as u32)
            .then(|| self.output.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter().map(|s| s[1]).sum())
    }

    pub(super) fn heading_band(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        first: usize,
        cfg: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
    ) -> crate::Result<()> {
        let item = &items[0];
        let Some(Banded { depth, before, after }) = banded(item) else { return Ok(()) };
        let page = self.cursor.page_index;
        if out.parts.contains_key(&(page as usize)) {
            return Ok(());
        }
        let mut last = None::<f64>;
        for s in out.slices.iter().rev().take_while(|s| s.page == page as usize) {
            if s.wide && !s.floating && last.is_none() && self.cursor.blocks_in_col == 0 {
                // A fresh band after a spanning figure has no text to close.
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
            if offset > 0.
                && item.style.keep_next
                && self.keep_headings(plan, items, first, cfg, limit - self.top - offset).is_some()
            {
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
                || self.keep_headings(plan, items, first, cfg, limit - at).is_some();
        }
        if item.style.keep_next
            && let Some(next) = items.get(1)
            && !matches!(next.role, Role::Heading(_))
        {
            let title = item.height() + item.style.after;
            let below = if item.style.snap || plan.styles.settings["bodyText"]["snapTopToGrid"] == true {
                snap(title)
            } else {
                title
            };
            let min_lines = min_lines.max(next.initial().map_or(1, |cap| cap.sink));
            let gap = space_after(&items[1..]);
            if let Content::Inset(frame) = &next.content
                && !next.style.span
                && next.style.break_before == PageBreak::Auto
            {
                // A box starts a separate run. Ask the same cut solver
                // for the first fragment before committing the title.
                if let Some(old) = prior
                    && super::panels::can_split(next, cfg)
                {
                    let never_entered = old + title + min_lines as f64 * grid > limit + FIT_EPS;
                    let first = if never_entered { 0. } else { old };
                    let old_room = limit - first - below;
                    let gap = if frame.snap_top { snap(next.style.before) } else { next.style.before };
                    self.deferred_cap =
                        !never_entered && frame.cut(Default::default(), old_room - gap, cfg.col_height).is_none();
                }
                let at = top + below + next.style.before;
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
            if top + below + min_lines as f64 * grid + gap > limit + FIT_EPS {
                self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                return Ok(());
            }
        }
        // First check the minimum against the snapped title. Only
        // a title that entered its band can leave a reservation behind.
        if item.style.keep_next
            && let Some(spacing) = self.keep_headings(plan, items, first, cfg, limit - top)
        {
            if let Some(band) = out.boundaries.get_mut(&key) {
                band.reservation = Some(snap(top + item.height()).min(cfg.col_height));
            }
            if spacing > 0. {
                out.heading_space.insert((key.0, key.1 + 1, 0), spacing);
            }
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
