//! Mid-page page-wide headings close the preceding band above their
//! top margin. Keep the two edges distinct through physical placement.
use super::{
    Content, Control, FIT_EPS, Flow, FlowCursor, FlowRunConfig, Geometry, Item, PageBreak, Pagination, Role, floats,
};

use postext_layout::paginate::{BLOCK_F64_STRIDE, SLICE_F64_STRIDE, paginate_flow_run};

#[derive(Clone, Copy)]
pub(super) struct Boundary {
    pub bottom: f64,
    pub top: f64,
    pub reservation: Option<f64>,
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
                matches!(n.role, Role::Heading(_)) && !n.style.span && n.style.break_before == PageBreak::Auto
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
                    && !next.style.span
                    && next.style.break_before == PageBreak::Auto
                    && next.lines() < next.style.widows.saturating_add(next.style.orphans)
            }));
        if probe == 0 {
            return None;
        }
        self.heading_follows = false;
        self.inset_follows = false;
        self.external_next = false;
        self.following_space = 0.;
        self.pack(plan, &following[..following.len().min(count + 1)], first + 1, cfg.baseline_grid);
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
        let Content::Designed(head) = &item.content else { return Ok(()) };
        let page = self.cursor.page_index;
        if !item.style.span || head.start_page || out.parts.contains_key(&(page as usize)) {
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
        let Some(last) = last else { return Ok(()) };
        let grid = cfg.baseline_grid;
        let snap = |y: f64| ((y - 0.01) / grid).ceil() * grid;
        let group = self.group(page);
        let offset = group.offset(page, 0, true);
        let bottom = snap(last.max(self.top + offset));
        let top = snap(bottom + self.cursor.owed(true).max(item.style.before));
        let limit = offset + group.available(page, 0, true, cfg.col_height);
        let body = &plan.styles.body;
        let title = head.depth + item.style.after;
        let min_lines = body.widows.max(1);
        let waiting = self.balance
            && self.live.waiting()
            && !out.caps.contains_key(&(page as usize, self.band))
            && !self.level(out, cfg.cols_per_page, grid + 0.5);
        if waiting || top + title + min_lines as f64 * grid > limit + FIT_EPS {
            self.close(plan, seats, first, out)?;
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            return Ok(());
        }
        // A later keep can remove the heading from the band it just
        // opened. The closed columns and empty receivers remain visible.
        let key = (page as usize, self.band);
        out.boundaries.insert(key, Boundary { bottom, top, reservation: None });
        // A cap is offered at a visit to a particular band. If the
        // preceding cut brings the title onto this sheet, the first
        // trial belonged to a different visit and cannot be reused.
        let mut prior = None;
        if self.balance
            && item.style.keep_next
            && let Some(previous) = out.caps.get(&key)
            && previous.natural > bottom + FIT_EPS
        {
            let at = snap(snap(previous.natural) + self.cursor.owed(true).max(item.style.before));
            prior = Some(at);
            self.deferred_cap = at + title + min_lines as f64 * grid > limit + FIT_EPS
                || self.keep_headings(plan, items, first, cfg, limit - at).is_some();
        }
        if item.style.keep_next
            && let Some(next) = items.get(1)
            && !matches!(next.role, Role::Heading(_))
        {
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
                    // Rewinding the title changes this visit. A later
                    // continuation still owns its own first visit.
                    let available = if self.deferred_cap { cfg.col_height - below } else { old_room };
                    self.earlier_panel = Some(super::panels::Offer::first(available));
                }
                let at = top + below + next.style.before;
                let room = limit - if frame.snap_top { snap(at) } else { at };
                if next.height() > room + FIT_EPS
                    && (!super::panels::can_split(next, cfg)
                        || frame.cut(Default::default(), room, cfg.col_height).is_none())
                {
                    self.earlier_panel = None;
                    self.deferred_cap = false;
                    if let Some(band) = out.boundaries.get_mut(&key) {
                        band.reservation = Some(snap(top + head.depth).min(cfg.col_height));
                    }
                    self.close(plan, seats, first, out)?;
                    self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                    return Ok(());
                }
            }
            if top + below + min_lines as f64 * grid + gap > limit + FIT_EPS {
                self.close(plan, seats, first, out)?;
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
                band.reservation = Some(snap(top + head.depth).min(cfg.col_height));
            }
            if spacing > 0. {
                out.heading_space.insert((key.0, key.1 + 1, 0), spacing);
            }
            self.close(plan, seats, first, out)?;
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            return Ok(());
        }
        self.top = top - offset;
        self.cursor = FlowCursor { page_index: page, ..FlowCursor::default() };
        Ok(())
    }
}
