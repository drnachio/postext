use super::{Content, FlowRunConfig, FlowRunOutput, Item, Pagination, Plan, Role, SLICE_F64_STRIDE};
use crate::{Composer, Measures, Result, Statistics, runtime::Job};
use std::collections::BTreeSet;

// A trailing band already within one line of level closes on the grid
// *after* placement. No second solve or cursor adjustment is needed.
// Slices in this run are ordered by column. An unused column ends at 0.
pub(super) fn level(initial: &FlowRunOutput, cfg: FlowRunConfig, space: super::floats::Group<'_>) -> Option<f64> {
    let grid = cfg.baseline_grid;
    let page = initial.cursor.page_index;
    if grid <= 0. || space.available(page, 0, true, cfg.col_height) != cfg.col_height {
        return None;
    }
    let mut smallest = f64::INFINITY;
    let mut tallest = 0_f64;
    let mut painted = 0_f64;
    let mut bottom = 0_f64;
    let mut column = 0;
    for (loc, depths) in initial
        .slices_u32
        .as_chunks::<{ super::SLICE_U32_STRIDE }>()
        .0
        .iter()
        .zip(initial.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0)
    {
        if loc[3] != column {
            smallest = smallest.min(bottom);
            if loc[3] > column + 1 {
                smallest = 0.;
            }
            column = loc[3];
            bottom = 0.;
        }
        let y = depths[0];
        bottom = bottom.max(y + depths[3]);
        tallest = tallest.max(bottom);
        painted = painted.max(y + depths[2]);
    }
    smallest = smallest.min(if column + 1 < cfg.cols_per_page { 0. } else { bottom });
    let cut = ((painted.max(tallest) - 0.01) / grid).ceil() * grid;
    (tallest - smallest <= grid + 0.5 && cut > 0. && cut < cfg.col_height - 0.01).then_some(cut)
}

pub(super) enum Visit {
    First,
    Late,
    AfterDrain,
}

const RETRIES: usize = 3;

pub(super) fn cap(
    initial: &FlowRunOutput,
    config: FlowRunConfig,
    items: &[Item],
    solve: &mut impl FnMut(f64, &mut FlowRunOutput) -> u32,
    space: super::floats::Group<'_>,
    first_offset: f64,
    visit: Visit,
) -> Option<f64> {
    let page = initial.cursor.page_index;
    let reservations = space.occupancy(page, config.cols_per_page);
    let reserved = reservations.extra;
    let grid = config.baseline_grid;
    let columns = config.cols_per_page as usize;
    // Each slice starts *after* its collapsed before-space. Include
    // that space in the first estimate, just as the flow cursor does.
    // The title ends between grid lines only in the first column.
    let occupied =
        first_offset + initial.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter().map(|d| d[1] + d[3]).sum::<f64>();
    // A trailing cut must leave the entire foot reservation
    // below it, even in a column with room left under the last line.
    let max = ((config.col_height - reservations.foot + 0.01) / grid).floor() as usize;
    let mut lo = ((occupied / columns as f64 - 0.01) / grid).ceil().max(1.0) as usize;
    // When the preceding cap would displace a waiting wide picture,
    // the two proposals advance together on each retry. The title
    // starts on a new sheet with the last proposal still in effect.
    if matches!(visit, Visit::AfterDrain) {
        lo = lo.saturating_add(RETRIES);
    }
    lo = lo.max(((reservations.min_height - 0.01) / grid).ceil() as usize);
    // Even the last grid line can be short of the physical edge.
    // Probe it when the initial estimate consumes every full row.
    if lo > max || grid <= 0.0 {
        return None;
    }
    let mut hi = max;
    let mut selected = None;
    let mut probe = FlowRunOutput::default();
    let fits_depth = |buf: &FlowRunOutput, cap: f64| {
        let slices = buf.slices_u32.as_chunks::<{ super::SLICE_U32_STRIDE }>().0;
        if slices.last().is_some_and(|last| !space.keeps_slot(last[3], config.cols_per_page)) {
            return false;
        }
        // The trailing-band coordinator counts only visible text
        // columns after seating the pictures. A cut with a single
        // remaining receiver cannot be delivered.
        if reservations.min_height > 0.
            && (0..config.cols_per_page).filter(|&c| cap - space.top(page, c) > 0.5).nth(1).is_none()
        {
            return false;
        }
        // A temporary cap is not an empty full-height column. Never
        // force an emergency split of a paragraph too short to leave
        // both its protected head and its protected tail.
        if slices.windows(2).any(|s| {
            let item = &items[s[0][0] as usize];
            s[0][0] == s[1][0]
                && item.splittable()
                && item.lines() < item.style.orphans.saturating_add(item.style.widows)
        }) {
            return false;
        }
        // A shorter closing band must not evict the opening text from
        // its column. Otherwise every following float moves with that
        // text and alternating reservations can undo each other.
        if !reservations.free_start && slices.first().map(|s| s[3]) != initial.slices_u32.get(3).copied() {
            return false;
        }
        // A cap can force the first heading of an otherwise empty
        // column to stay there. Reject the cut if text follows it in
        // another column. An explicit break starts a new flow run.
        if slices.windows(2).any(|pair| {
            let item = &items[pair[0][0] as usize];
            pair[0][3] != pair[1][3]
                && matches!(item.role, Role::Heading(_))
                && item.style.keep_next
                && !item.style.hidden
        }) {
            return false;
        }
        buf.slices_f64
            .as_chunks::<SLICE_F64_STRIDE>()
            .0
            .iter()
            .zip(buf.slices_u32.as_chunks::<{ super::SLICE_U32_STRIDE }>().0)
            .all(|(s, entry)| {
                let item = &items[entry[0] as usize];
                let depth = match &item.content {
                    Content::Inset(_) => s[2],
                    _ if matches!(item.role, Role::Heading(_)) => s[2],
                    _ => s[3],
                };
                space.top(page, entry[3]) + s[0] + depth <= cap + 0.01
            })
    };
    if items.iter().any(Item::is_strip)
        || reserved == 0.
            && items.iter().any(|i| matches!(i.role, Role::Heading(_) | Role::Table | Role::Figure | Role::Callout))
    {
        // Heading keeps and unsplit objects make fit non-monotone. As in the trailing-band
        // coordinator, retry at most three grid rows below the mean.
        // Leave the original flow intact when no legal cut is found.
        let lo = lo.max((((occupied + reserved) / columns as f64 - 0.01) / grid).ceil() as usize);
        // A cap proposed in a different band needs one pass to
        // acquire its new origin before it can be tried there.
        let retries = match visit {
            Visit::First => RETRIES,
            Visit::Late => RETRIES - 1,
            Visit::AfterDrain => 0,
        };
        for lines in lo..=max.min(lo.saturating_add(retries)) {
            let target = lines as f64 * grid;
            solve(target, &mut probe);
            if probe.cursor.page_index == initial.cursor.page_index
                && probe.blocks_consumed as usize == items.len()
                && fits_depth(&probe, target)
            {
                if lines == lo && reserved > 0. {
                    // A delivered first cap gets one attempt to reclaim
                    // whole spare lines. Test it against actual ink-bearing
                    // block bottoms, before trailing grid padding.
                    let positions = probe.slices_u32.as_chunks::<{ super::SLICE_U32_STRIDE }>().0;
                    let sizes = probe.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0;
                    let mut bottoms = (0..config.cols_per_page).map(|c| space.top(page, c)).collect::<Vec<_>>();
                    for (pos, g) in positions.iter().zip(sizes) {
                        let y = space.top(page, pos[3]) + g[0] + g[2];
                        let b = &mut bottoms[pos[3] as usize];
                        *b = b.max(y);
                    }
                    let slack =
                        bottoms.iter().map(|b| ((target - b + 0.01) / grid).floor() as usize).sum::<usize>() / columns;
                    if slack > 0 && slack < lines {
                        let tighter = (lines - slack) as f64 * grid;
                        solve(tighter, &mut probe);
                        if probe.cursor.page_index == page
                            && probe.blocks_consumed as usize == items.len()
                            && fits_depth(&probe, tighter)
                        {
                            return Some(tighter);
                        }
                    }
                }
                return Some(target);
            }
        }
        return None;
    }
    if reserved > 0.0 {
        // Include asymmetric reservations in the first closing-band cut.
        // A tighter trial is kept only when it holds all source slices.
        let mut lines = lo.max((((occupied + reserved) / columns as f64 - 0.01) / grid).ceil() as usize);
        // A trailing cut under an already occupied column head
        // has the same retry budget as any other proposed band.
        let max = if reservations.opening || space.has_slot() { max.min(lines.saturating_add(RETRIES)) } else { max };
        let mut fits = |trial: usize, buf: &mut FlowRunOutput| {
            let cap = trial as f64 * grid;
            solve(cap, buf);
            buf.cursor.page_index == initial.cursor.page_index
                && buf.blocks_consumed as usize == items.len()
                && fits_depth(buf, cap)
        };
        while lines <= max && !fits(lines, &mut probe) {
            lines += 1
        }
        if lines > max {
            return None;
        }
        if lo < lines && fits(lo, &mut probe) {
            lines = lo;
        }
        return Some(lines as f64 * grid);
    }
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        let target = mid as f64 * grid;
        solve(target, &mut probe);
        let fits = probe.cursor.page_index == initial.cursor.page_index
            && probe.blocks_consumed as usize == items.len()
            && fits_depth(&probe, target);
        if fits {
            selected = Some(target);
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    selected
}

pub(super) fn adjustable(styles: &crate::Styles, style: &crate::ParagraphStyle) -> bool {
    let settings = &styles.settings["headings"]["balancing"];
    let ragged = settings["fillShortColumns"] == true && styles.settings["bodyText"]["optimalRagged"] != false;
    settings["enabled"] != false
        && settings["looseParagraphs"] != false
        && styles.body.optimal
        && style.optimal
        && (style.align == crate::Alignment::Justify || (ragged && style.align != crate::Alignment::Center))
}

pub(super) fn loosen(
    plan: &Plan<'_>,
    worker: &mut Composer,
    items: &mut [Item],
    placed: &Pagination,
    stats: &mut Statistics,
    sensitive: &mut BTreeSet<crate::BlockId>,
    job: &Job<'_>,
) -> Result<bool> {
    let settings = &plan.styles.settings["headings"]["balancing"];
    if settings["looseParagraphs"] == false || !plan.styles.body.optimal {
        return Ok(false);
    }
    let mut changed = false;
    let frames = plan.styles.page.frames(0, plan.styles.body.rtl);
    let mode = plan.styles.page.writing;
    let grid = plan.styles.body.text.leading;
    let max = if settings["trackParagraphs"] == false {
        0.0
    } else {
        settings["maxTracking"].as_f64().unwrap_or(10.0).clamp(0.0, 100.0)
    };
    let slices = &placed.slices;
    let mut start = 0;
    let mut modified = BTreeSet::new();
    while start < slices.len() {
        let page = slices[start].page;
        let col = slices[start].column;
        let mut end = start + 1;
        while end < slices.len() && slices[end].page == page && slices[end].column == col {
            end += 1
        }
        let from = start;
        start = end;
        if end == slices.len()
            || matches!(&items[slices[end].item].content,Content::Display(d) if d.floating.is_some())
            || matches!(&items[slices[end-1].item].content,Content::Display(d) if d.floating.is_some())
            || slices[end].item > slices[end - 1].item + 1
            || slices[end].wide
            || items[slices[end].item].style.break_before != crate::style::PageBreak::Auto
        {
            continue;
        }
        let used = slices[end - 1].y + slices[end - 1].depth;
        let frame = frames[col];
        let need = ((mode.depth(frame) - used + 0.01) / grid).floor() as usize;
        if need == 0 || need > settings["maxLooseParagraphs"].as_u64().unwrap_or(2) as usize {
            continue;
        }
        let mut candidates = slices[from..end]
            .iter()
            .filter_map(|s| {
                let item = &items[s.item];
                if s.lines.start != 0
                    || s.lines.end != item.lines()
                    || item.lines() < 2
                    || item.role != Role::Paragraph
                    || item.style.span
                    || !adjustable(plan.styles, &item.style)
                    || matches!(&item.content,Content::Text{paragraph,..} if paragraph.opening.is_some())
                    || modified.contains(&s.item)
                {
                    return None;
                }
                Some(s.item)
            })
            .collect::<Vec<_>>();
        candidates.sort_by_key(|&i| std::cmp::Reverse(items[i].lines()));
        let mut budget = need;
        for i in candidates {
            let item = &mut items[i];
            sensitive.insert(item.id);
            let b = plan.chapters[item.id.chapter].block(item.id.index).unwrap();
            let Content::Text { paragraph, generated: None, .. } = &mut item.content else { continue };
            let text = plan.outline.text(item.id, b, plan.labels, plan.exercises, &mut vec![]);
            let width = mode.measure(frame);
            let mut measures = Measures::uniform(&width);
            measures.looseness = 1;
            let mut rung = 0.0;
            loop {
                job.cancel.check()?;
                let mut style = item.style.as_ref().clone();
                style.text.tracking += rung / 1000.0 * style.text.size;
                let candidate = worker.text(&text, b.length.utf16, &style, &measures)?;
                stats.measured += 1;
                if candidate.lines.len() == paragraph.lines.len() + 1
                    && !candidate.runt
                    && candidate.lines.iter().all(|l| {
                        !l.overfull && (l.last || l.required_space_ratio().is_none_or(|r| r <= style.max_space + 1e-9))
                    })
                {
                    *paragraph = candidate;
                    modified.insert(i);
                    changed = true;
                    budget -= 1;
                    break;
                }
                if rung >= max || style.rtl {
                    break;
                }
                rung = (rung + 5.0).min(max);
            }
            if budget == 0 {
                break;
            }
        }
        // Later columns need fresh space budgets after a change upstream.
        if changed {
            break;
        }
    }
    Ok(changed)
}
