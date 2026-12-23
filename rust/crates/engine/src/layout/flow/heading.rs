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
    items
        .iter()
        .map_while(|item| match &item.content {
            Content::Control(Control::Skip(amount)) => Some(*amount),
            Content::Control(Control::Break { manual: true, .. } | Control::Number(_)) => Some(0.),
            _ => None,
        })
        .sum()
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
        cfg: FlowRunConfig,
        room: f64,
        extras: &[f64],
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
        self.external_next = false;
        self.following_space = 0.;
        self.pack(plan, &following[..following.len().min(count + 1)], cfg.baseline_grid);
        // The spanning title lives in the preceding run. Pass its keep
        // to the first body block just as pack does within a run.
        if count == 0 {
            self.ints[1] |= super::BLK_FLAG_KEEP_WITH_NEXT;
        }
        for (i, &extra) in extras.iter().take(count).enumerate() {
            let before = &mut self.dimensions[i * BLOCK_F64_STRIDE + 1];
            *before = before.max(items[i].style.after) + extra;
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
        cfg: FlowRunConfig,
        space: &floats::Space,
        out: &mut Pagination,
    ) {
        let item = &items[0];
        let Content::Designed(head) = &item.content else { return };
        let page = self.cursor.page_index;
        if !item.style.span || head.start_page || out.parts.contains_key(&(page as usize)) {
            return;
        }
        let mut last = None::<f64>;
        for s in out.slices.iter().rev().take_while(|s| s.page == page as usize) {
            if s.wide && !s.floating && last.is_none() && self.cursor.blocks_in_col == 0 {
                // A fresh band after a spanning figure has no text to close.
                return;
            }
            last = Some(last.unwrap_or(0.).max(s.y + s.depth + out.gap(s)));
            if s.wide && !s.floating {
                break;
            }
        }
        let Some(last) = last else { return };
        let grid = cfg.baseline_grid;
        let snap = |y: f64| ((y - 0.01) / grid).ceil() * grid;
        let group = space.group(page, self.band);
        let offset = group.offset(page, 0, true);
        let bottom = snap(last.max(self.top + offset));
        let top = snap(bottom + self.cursor.pending_spacing.max(item.style.before));
        let limit = offset + group.available(page, 0, true, cfg.col_height);
        let body = &plan.styles.body;
        let title = head.depth + item.style.after;
        let min_lines = body.widows.max(1);
        let waiting = self.balance
            && out.slices.last().is_some_and(|s| space.pending_after(s.item))
            && !self.level(out, cfg.cols_per_page, space, grid + 0.5);
        if waiting || top + title + min_lines as f64 * grid > limit + FIT_EPS {
            self.after_drain = waiting && self.would_shorten;
            if waiting || limit < cfg.col_height {
                out.closed_before_heading.insert(page as usize, bottom);
            }
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            return;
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
            let at = snap(snap(previous.natural) + self.cursor.pending_spacing.max(item.style.before));
            prior = Some(at);
            self.deferred_cap = at + title + min_lines as f64 * grid > limit + FIT_EPS
                || self.keep_headings(plan, items, cfg, limit - at, &[]).is_some();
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
                    self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                    return;
                }
            }
            if top + below + min_lines as f64 * grid + gap > limit + FIT_EPS {
                self.page(PageBreak::Page, false, cfg.cols_per_page, out);
                return;
            }
        }
        // First check the minimum against the snapped title. Only
        // a title that entered its band can leave a reservation behind.
        if item.style.keep_next
            && let Some(spacing) = self.keep_headings(plan, items, cfg, limit - top, &[])
        {
            if let Some(band) = out.boundaries.get_mut(&key) {
                band.reservation = Some(snap(top + head.depth).min(cfg.col_height));
            }
            if spacing > 0. {
                out.heading_space.insert((key.0, key.1 + 1, 0), spacing);
            }
            self.page(PageBreak::Page, false, cfg.cols_per_page, out);
            return;
        }
        self.top = top - offset;
        self.cursor = FlowCursor { page_index: page, ..FlowCursor::default() };
    }
}

impl Flow {
    /// An uninterrupted run below an opener can absorb whole lines
    /// above the interior headings. With no intervening floats or
    /// adjustable paragraphs, this translation preserves all breaks.
    pub(super) fn balance_heading_runs(
        &mut self,
        plan: &Geometry<'_>,
        items: &[Item],
        cfg: FlowRunConfig,
        space: &floats::Space,
        out: &mut Pagination,
    ) {
        let policy = &plan.styles.settings["headings"]["balancing"];
        let grid = cfg.baseline_grid;
        let max = policy["maxLinesPerHeading"].as_u64().unwrap_or(4) as usize;
        if max == 0
            || cfg.cols_per_page != 1
            || grid <= 0.
            || policy["enabled"] == false
            || plan.styles.page.writing.vertical()
        {
            return;
        }
        for end in 1..out.slices.len() {
            let last = &out.slices[end - 1];
            let next = &out.slices[end];
            if last.page + 1 != next.page
                || last.item + 1 != next.item
                || !matches!(items[last.item].role, Role::Heading(_))
                || items[next.item].style.break_before != PageBreak::Auto
                || !matches!(items[next.item].content, Content::Text { .. })
                || space.available(last.page as u32, 0, false, cfg.col_height) != cfg.col_height
            {
                continue;
            }
            let spare = ((cfg.col_height - last.y - last.depth + FIT_EPS) / grid).floor() as usize;
            if spare == 0 {
                continue;
            }
            let mut first = end - 1;
            while first > 0
                && out.slices[first - 1].page == last.page
                && out.slices[first - 1].item + 1 == out.slices[first].item
                && matches!(items[out.slices[first - 1].item].role, Role::Heading(_))
            {
                first -= 1;
            }
            let run = &out.slices[first..end];
            let head = &run[0];
            if run.len() < 3
                || head.y != 0.
                || !items[head.item].style.span
                || !matches!(items[head.item].content, Content::Designed(_))
                || run[1..].iter().any(|s| {
                    s.wide
                        || s.floating
                        || items[s.item].style.hidden
                        || !matches!(items[s.item].content, Content::Text { .. })
                })
            {
                continue;
            }
            // One line per candidate per round, higher headings first.
            // The final heading cannot take a line above itself.
            let mut order: Vec<_> = (1..run.len() - 1).collect();
            order.sort_unstable_by_key(|&i| {
                let Role::Heading(level) = items[run[i].item].role else { unreachable!() };
                (level, i)
            });
            let mut extra = vec![0.; order.len()];
            for (rank, &i) in order.iter().enumerate() {
                let lines = spare.saturating_sub(rank).div_ceil(order.len()).min(max);
                extra[i - 1] = lines as f64 * grid;
            }
            if head.page > 0
                && let Some((&(page, band), b)) =
                    out.boundaries.range((head.page - 1, 0)..=(head.page - 1, usize::MAX)).next_back()
                && b.reservation.is_some()
            {
                // A stretched heading may leave the preceding frame
                // sooner. Re-run just that keep before changing ink.
                let Some(spacing) = self.keep_headings(plan, &items[head.item..], cfg, cfg.col_height - b.top, &extra)
                else {
                    continue;
                };
                out.heading_space.insert((page, band + 1, 0), spacing);
            }
            let mut shift = 0.;
            for (i, s) in out.slices[first + 1..end].iter_mut().enumerate() {
                let gap = extra.get(i).copied().unwrap_or(0.);
                s.before += gap;
                shift += gap;
                s.y += shift;
            }
        }
    }
}
