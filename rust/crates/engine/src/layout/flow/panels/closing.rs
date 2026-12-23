//! Try one closing depth for the ordinary text and its last inset.
//! Only the winning prefix is committed to the pagination. Inset trials
//! advance measured cursor ranges without placing fragments or glyphs.
use super::super::{Cut, FlowRunOutput, SLICE_F64_STRIDE, SLICE_U32_STRIDE, balance::protects};
use super::{Content, Cursor, FIT_EPS, FlowCursor, FlowRunConfig, Item, Offer, Span, snap};

#[derive(Default)]
struct Prefix {
    // The completed columns before the inset's candidate column.
    total: f64,
    tallest: f64,
    spare: f64,
    cursor: FlowCursor,
    keep: bool,
    y: f64,
}

impl Prefix {
    fn charge(&mut self, ink: f64, used: f64, limit: f64, grid: f64) {
        self.total += used;
        self.tallest = self.tallest.max(used);
        self.spare += ((limit - ink + FIT_EPS) / grid).floor().max(0.);
    }
}

pub(super) fn origin(cursor: FlowCursor, before: f64, snap_top: bool, grid: f64) -> f64 {
    if cursor.blocks_in_col == 0 {
        return cursor.used_height;
    }
    let y = cursor.used_height + cursor.pending_spacing.max(before);
    if snap_top || cursor.regains_under { snap(y, grid) } else { y }
}

pub(in crate::layout::flow) fn after_text(
    item: &Item,
    body: &[Item],
    initial: &FlowRunOutput,
    cfg: FlowRunConfig,
    solve: &mut impl FnMut(f64, &mut FlowRunOutput) -> u32,
    deferred: bool,
) -> Option<Cut> {
    let Content::Inset(frame) = &item.content else { return None };
    let mut trial = FlowRunOutput::default();
    let prefix = |limit: f64| {
        let placed = if limit == cfg.col_height {
            initial
        } else {
            solve(limit, &mut trial);
            &trial
        };
        let cursor = placed.cursor;
        if cursor.page_index != initial.cursor.page_index || placed.blocks_consumed as usize != body.len() {
            return None;
        }
        let rows = placed.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
        let sizes = placed.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0;
        let mut lead = Prefix {
            cursor,
            keep: protects(body.last()?, false, true),
            y: origin(cursor, item.style.before, frame.snap_top, cfg.baseline_grid),
            ..Prefix::default()
        };
        for (i, (row, d)) in rows.iter().zip(sizes).enumerate() {
            let block = &body[row[0] as usize];
            let bottom = d[0] + d[3];
            if bottom > limit + FIT_EPS {
                return None;
            }
            if let Some(next) = rows.get(i + 1)
                && row[3] != next[3]
            {
                if protects(block, next[0] == row[0], true) {
                    return None;
                }
                lead.charge(d[0] + d[2], bottom, limit, cfg.baseline_grid);
            }
        }
        Some(lead)
    };
    find(item, Cursor::default(), prefix, cfg.col_height, cfg, &mut None, deferred)
}

pub(super) fn standalone(
    item: &Item,
    start: Cursor,
    y: f64,
    room: f64,
    cfg: FlowRunConfig,
    earlier: &mut Option<Offer>,
    deferred: bool,
) -> Option<Cut> {
    find(item, start, |_| Some(Prefix { y, ..Prefix::default() }), room, cfg, earlier, deferred)
}

struct Fit {
    cursor: Cursor,
    mean: f64,
    tallest: f64,
    slack: f64,
}

fn find(
    item: &Item,
    start: Cursor,
    mut prefix: impl FnMut(f64) -> Option<Prefix>,
    room: f64,
    cfg: FlowRunConfig,
    earlier: &mut Option<Offer>,
    deferred: bool,
) -> Option<Cut> {
    let Content::Inset(frame) = &item.content else { return None };
    let grid = cfg.baseline_grid;
    let columns = f64::from(cfg.cols_per_page);
    let mut try_columns = |mut row: Cursor, limit: f64| -> Option<Fit> {
        let mut lead = prefix(limit)?;
        for c in lead.cursor.col_index..cfg.cols_per_page {
            let first = c == lead.cursor.col_index;
            let at = if first { lead.y } else { 0. };
            let Some(end) = frame.cut(row, limit - at, cfg.col_height) else {
                if first && lead.cursor.blocks_in_col > 0 && !lead.keep {
                    // Moving the whole group to a fresh column drops
                    // the margin it would owe below preceding text.
                    let used = lead.cursor.used_height;
                    lead.charge(used, used, limit, grid);
                    continue;
                }
                return None;
            };
            let natural = at + frame.depth(Span { start: row, end });
            let spent = if item.style.snap { snap(natural + item.style.after, grid).min(limit) } else { natural };
            lead.charge(natural, spent, limit, grid);
            row = end;
            if end.row == frame.rows() {
                lead.spare += f64::from(cfg.cols_per_page - c - 1) * ((limit + FIT_EPS) / grid).floor();
                break;
            }
        }
        Some(Fit {
            cursor: row,
            mean: snap(lead.total / columns, grid).max(grid),
            tallest: lead.tallest,
            slack: (lead.spare / columns).floor() * grid,
        })
    };
    let previous = earlier.take().and_then(|b| try_columns(b.cursor, b.room));
    let current = try_columns(start, room)?;
    if current.cursor.row != frame.rows() {
        if let Some(old) = previous
            && old.cursor.row < frame.rows()
        {
            *earlier = Some(Offer { cursor: old.cursor, room: cfg.col_height });
        }
        return None;
    }
    let prior = previous.as_ref().filter(|v| !deferred && v.cursor.row == frame.rows() && v.mean < room - FIT_EPS);
    let lo = prior.map_or(current.mean, |v| v.mean);
    let delayed = deferred || previous.is_some() && prior.is_none();
    for step in 0..=3 - u32::from(delayed) {
        let mut depth = lo + f64::from(step) * grid;
        if depth >= room - FIT_EPS {
            break;
        }
        if let Some(fit) = try_columns(start, depth)
            && fit.cursor.row == frame.rows()
        {
            // A delivered first proposal can reclaim spare lines once.
            // If that fails, restore the actual delivered cut.
            if step == 0
                && fit.slack > 0.
                && fit.slack < depth
                && try_columns(start, depth - fit.slack).is_some_and(|t| t.cursor.row == frame.rows())
            {
                depth -= fit.slack;
            }
            return Some(Cut { depth, natural: current.tallest, after_layout: false });
        }
    }
    None
}
