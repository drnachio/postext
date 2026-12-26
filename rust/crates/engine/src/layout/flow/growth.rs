//! Grow protected pictures into spare rows before stretching ordinary
//! paragraphs. Only a settled placement tells us which frame owns a gap.
use super::{Content, Control, Geometry, Item, PageBreak, Pagination, Slice, floats::Floats};
use crate::{Result, Stage, runtime::Job};

fn forced(last: &Slice, next: &Slice, items: &[Item]) -> bool {
    if last.item >= next.item {
        return false;
    }
    let following = &items[next.item];
    items[last.item].id.chapter != following.id.chapter
        || following.style.break_before != PageBreak::Auto
        || items[last.item + 1..next.item].iter().any(|it| {
            matches!(
                &it.content,
                Content::Control(
                    Control::Break { .. } | Control::PageFence | Control::Comic { .. } | Control::Sheets(_)
                )
            )
        })
}

fn candidate(s: &Slice, items: &[Item]) -> bool {
    !s.wide
        && matches!(&items[s.item].content,Content::Display(d)
        if d.columns==1 && (d.adjust.whole.is_none() || d.adjust.crop.is_some() && d.adjust.below == 0.) && d.picture_fit.as_ref().is_some_and(|fit|fit.flexible()))
}

fn same_breaks(before: &Pagination, after: &Pagination) -> bool {
    before.slices.len() == after.slices.len()
        && before.slices.iter().zip(&after.slices).all(|(a, b)| {
            a.item == b.item
                && a.page == b.page
                && a.column == b.column
                && a.lines == b.lines
                && a.floating == b.floating
                && a.wide == b.wide
        })
}

pub(super) fn fill(
    plan: &Geometry<'_>,
    floats: &Floats,
    items: &mut [Item],
    flow: &mut Pagination,
    job: &mut Job<'_>,
) -> Result<()> {
    let grid = plan.styles.body.text.leading;
    let style = &plan.styles.page;
    let depth = style.writing.depth(style.content_area(0));
    let mut changes = Vec::new();
    let mut start = 0;
    while start < flow.slices.len() {
        job.cancel.check()?;
        let page = flow.slices[start].page;
        let end = start + flow.slices[start..].partition_point(|s| s.page == page);
        let first = start;
        let all = &flow.slices[start..end];
        start = end;
        if !all.iter().any(|s| candidate(s, items))
            || all.iter().any(|s| s.wide && !s.floating)
            || flow.parts.contains_key(&page)
        {
            continue;
        }
        let Some(last) = all.iter().rfind(|s| !s.floating) else { continue };
        let more = flow.slices[end..].iter().find(|s| !s.floating).is_some_and(|next| !forced(last, next, items));
        let cut = flow.caps.get(&(page, 0)).map(|cut| cut.depth);
        let bottom = |c| {
            all.iter()
                .filter(|s| !s.floating && s.column == c)
                .map(|s| s.y + s.depth)
                .reduce(f64::max)
                .map(|y| y + flow.heading_space.get(&(page, 0, c)).copied().unwrap_or_default())
        };
        let tallest = (0..=last.column).filter_map(bottom).fold(0., f64::max);
        for col in 0..=last.column {
            if col == last.column && !more && cut.is_none() {
                continue;
            }
            let Some(used) = bottom(col) else { continue };
            let in_col = |(_, s): &(usize, &Slice)| s.column == col;
            let tail = all.iter().rfind(|s| !s.floating && s.column == col).unwrap();
            if let Some(next) = all.iter().find(|s| !s.floating && s.column > col)
                && forced(tail, next, items)
            {
                continue;
            }
            let (top, free) = flow.space.area(page as u32, col as u32, depth);
            let mut limit = (top + free).min(cut.unwrap_or(depth));
            if cut.is_some() || !more {
                limit = limit.min(tallest);
            }
            let mut spare = limit - used;
            if spare < grid - 0.01 {
                continue;
            }
            // Floats are offered the gap before inline illustrations.
            // A closing band keeps its column heads aligned.
            let column = all.iter().enumerate().filter(in_col);
            let eligible = column
                .clone()
                .filter(|(_, s)| {
                    s.floating && (s.y >= limit - 0.5 || (more && cut.is_none() && s.y + s.depth <= top + 0.5))
                })
                .chain(column.filter(|(_, s)| !s.floating));
            for (index, s) in eligible {
                if !candidate(s, items) || flow.fitted.contains_key(&s.item) {
                    continue;
                }
                let Content::Display(d) = &mut items[s.item].content else { continue };
                if let Some((new, delta)) = d.picture_fit.as_ref().and_then(|fit| fit.grow(d, spare, grid)) {
                    // A foot completely below the proposed closing cut
                    // leaves exactly the same gap. If it crosses the cut,
                    // recompute the capacity against the new reservation.
                    if s.floating && cut.is_some_and(|cap| top + free - delta >= cap - 0.01) {
                        continue;
                    }
                    let local = if s.floating
                        && cut.is_none()
                        && more
                        && !all
                            .iter()
                            .any(|other| other.floating && other.item != s.item && (other.column == col || other.wide))
                    {
                        flow.space.grow_foot(plan, s, &new, used)
                    } else {
                        None
                    };
                    changes.push((first + index, std::mem::replace(d, new), local));
                    spare -= delta;
                    if spare < grid - 0.01 {
                        break;
                    }
                }
            }
        }
    }
    if changes.is_empty() {
        return Ok(());
    }
    job.send(Stage::Paginate, 0, Some(items.len()))?;
    if changes.iter().any(|(_, _, local)| local.is_none()) {
        let mut warnings = Vec::new();
        // A growth trial preserves the chosen measures. Discard it
        // below if a picture would switch to a different receiver.
        let mut trial = floats.place(plan, items, job, &mut warnings, None)?;
        if warnings.is_empty() && same_breaks(flow, &trial) {
            // The accepted cuts precede the stretch pass. With unchanged
            // text assignments the extra ink cannot create a new cut.
            trial.caps.retain(|key, _| flow.caps.contains_key(key));
            *flow = trial;
            return Ok(());
        }
    }
    // A dependent trial can fail without invalidating the isolated
    // footers on other sheets. No second pagination for those sheets.
    for (index, previous, local) in changes {
        let s = &mut flow.slices[index];
        if let Some(change) = local {
            flow.space.commit_foot(s, change);
        } else {
            items[s.item].content = Content::Display(previous);
        }
    }
    Ok(())
}
