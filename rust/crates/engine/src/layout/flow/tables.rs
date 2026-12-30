//! A table in the text that its column does not hold is cut between rows.
//! The rest opens the next column, before the text that follows.
use super::{
    BodyRun, Content, Error, FIT_EPS, Flow, FlowRunConfig, FlowRunOutput, Geometry, Item, PageBreak, Pagination,
    Result, SLICE_F64_STRIDE, SLICE_U32_STRIDE, cuts::Row, floats, heading, others::Others, panels,
};
use crate::{
    layout::objects::divide::{Divided, Excess, Part, Search},
    runtime::Job,
    vdt::Role,
};
use std::sync::Arc;

/// Columns that are let by before the least part is set anyway.
const MOVES: usize = 4;

/// The rows of a table in the text that may be cut. One that clips or hides
/// does so only when no column holds it.
fn divided(item: &Item, config: FlowRunConfig) -> Option<&Arc<Divided>> {
    let Content::Display(d) = &item.content else { return None };
    let table = d.divided.as_ref().filter(|t| t.inline && t.worth())?;
    (d.floating.is_none()
        && !item.style.span
        && (table.excess == Excess::Continue || item.height() > config.col_height + FIT_EPS))
        .then_some(table)
}

pub(super) fn any(items: &[Item], config: FlowRunConfig) -> bool {
    items.iter().any(|i| divided(i, config).is_some())
}

/// The first table after the first item that did not stay in the column it
/// was reached in.
pub(super) fn moved(
    items: &[Item],
    out: &FlowRunOutput,
    config: FlowRunConfig,
    depth: impl Fn(u32, u32) -> f64,
) -> Option<usize> {
    let places = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
    let depths = out.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0;
    places.windows(2).zip(&depths[1.min(depths.len())..]).find_map(|(pair, geo)| {
        let (before, at) = (&pair[0], &pair[1]);
        let index = at[0] as usize;
        divided(items.get(index)?, config)?;
        let left = (before[2], before[3]) != (at[2], at[3]);
        (left || geo[0] + geo[2] > depth(at[2], at[3]) + FIT_EPS).then_some(index)
    })
}

impl Flow {
    fn column_foot(&self, config: FlowRunConfig) -> f64 {
        let c = &self.cursor;
        self.group(c.page_index).available(c.page_index, c.col_index, false, config.col_height)
    }

    /// Room for `item` at the cursor, and whether it opens the column.
    fn room_for(&self, snaps: bool, item: &Item, lever: f64, config: FlowRunConfig) -> (f64, bool, f64) {
        let c = &self.cursor;
        let height = self.column_foot(config);
        let height = self.above_cut(height, c.page_index, c.col_index) - self.top;
        let snaps = item.style.snap_top.unwrap_or(snaps);
        let mut y = if self.live.unread(c.col_index) {
            c.used_height
        } else {
            panels::origin(*c, item.style.before, snaps, config.baseline_grid)
        };
        let opens = c.blocks_in_col == 0;
        y += if opens && self.live.headed(c.col_index) { lever } else { 0. };
        (height - y, opens, height)
    }

    /// Whether the table at the cursor has to be cut, from row `start` on.
    pub(super) fn divides(
        &self,
        plan: &Geometry<'_>,
        (item, index, start): (&Item, usize, usize),
        config: FlowRunConfig,
    ) -> bool {
        divided(item, config).is_some()
            && (start > 0
                || item.height()
                    > self
                        .room_for(
                            plan.styles.settings["bodyText"]["snapTopToGrid"] == true,
                            item,
                            plan.levers.above(index),
                            config,
                        )
                        .0
                        + FIT_EPS)
    }

    /// Whether a table that fits its column is cut all the same, because a
    /// hole of the die stands in its way there and in every other column.
    pub(super) fn pierced(
        &self,
        (item, index): (&Item, usize),
        seats: &floats::Seats<'_>,
        others: Option<&Others>,
        config: FlowRunConfig,
    ) -> bool {
        let table = divided(item, config).filter(|t| t.excess == Excess::Continue);
        let other = |_, at| others.and_then(|o| o.at(index, at)).cloned();
        table.is_some() && self.live.obstructed(seats, (index, item), &self.cursor, other)
    }

    /// Set a table part by part. The result is whether the last one stands.
    /// The band it stands in may have to be set again first.
    pub(super) fn split_table(
        &mut self,
        plan: &Geometry<'_>,
        (items, index, start): (&[Item], usize, usize),
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
        (job, others): (&Job<'_>, Option<&Others>),
    ) -> Result<bool> {
        let table = divided(&items[index], config).expect("a table that can be cut");
        if table.excess == Excess::Hide {
            return Ok(true);
        }
        let mut start = start;
        let mut moves = 0;
        loop {
            job.cancel.check()?;
            if self.escaped() {
                return Ok(false);
            }
            self.open_band(plan, seats, (index, Row::Line(start)), items[index].id.chapter, out);
            let other = others.and_then(|o| o.at(index, (self.cursor.page_index, self.cursor.col_index)));
            let item = other.map_or(&items[index], |o| o);
            let table = divided(item, config).unwrap_or(table);
            if self.cursor.page_index as usize >= plan.max_pages {
                return Err(Error::Limit("pages"));
            }
            let least = table.least(start);
            let hold = || {
                let end = least.min(table.len());
                let continues = end < table.len() && table.excess == Excess::Continue;
                table.piece(item, Part { start, end, continues }).height()
            };
            let page = self.cursor.page_index;
            let hold = (!self.live.is_open(page)).then(hold);
            self.live.open(seats, page, false, hold);
            self.live.enter(seats, page, self.band, self.top, false);
            self.live.follow(&self.cursor);
            let (mut room, opens, height) = self.room_for(
                plan.styles.settings["bodyText"]["snapTopToGrid"] == true,
                item,
                plan.levers.piece(index, out.standing(index)),
                config,
            );
            if table.excess == Excess::Drop && self.cutting.cut.is_some() {
                // No row is left out to make the columns level.
                let foot = self.column_foot(config);
                room += foot - self.above_cut(foot, self.cursor.page_index, self.cursor.col_index);
            }
            let rest = (start > 0).then(|| table.rest(item, start));
            let rest = rest.as_ref().unwrap_or(item);
            // A hole of the die parts the table: the rows above it stay there.
            let (y, column) = (height - room, self.cursor.col_index);
            let area = (y, y + rest.height().min(room));
            let hole = (table.excess == Excess::Continue)
                .then(|| self.live.parting(seats, (index, rest), column, area))
                .flatten();
            if let Some([from, foot]) = hole {
                let under = height - foot;
                let rows = |room: f64| {
                    let search = Search { start, room, least, force: false };
                    table.cut(item, &search, |part| part.height() <= room + FIT_EPS).is_some()
                };
                if rest.height() > under + FIT_EPS && rows(from - y) {
                    room = from - y;
                } else if rest.height() <= under + FIT_EPS || opens && rows(under) {
                    (self.cursor.used_height, self.cursor.pending_spacing) = (foot, 0.);
                    self.cursor.exact_spacing = None;
                    continue;
                } else if !opens && moves < MOVES {
                    moves += 1;
                    self.page(PageBreak::Column, false, config.cols_per_page, out);
                    continue;
                }
            }
            if rest.height() <= room + FIT_EPS {
                self.set_part(plan, (items, index), rest, start..table.len(), config, seats, out)?;
                return Ok(!self.escaped());
            }
            let found = if table.excess == Excess::Drop && !opens && moves < MOVES {
                None
            } else {
                let force = opens && (height >= config.col_height - config.baseline_grid || moves >= MOVES);
                let search = Search { start, room, least, force };
                table.cut(item, &search, |part| part.height() <= room + FIT_EPS)
            };
            if let Some((part, piece)) = found {
                self.set_part(plan, (items, index), &piece, start..part.end, config, seats, out)?;
                if self.escaped() {
                    return Ok(false);
                }
                if !part.continues {
                    return Ok(true);
                }
                (start, moves) = (part.end, 0);
            } else {
                moves += 1;
            }
            self.page(PageBreak::Column, false, config.cols_per_page, out);
        }
    }

    /// Set some rows as a block of their own.
    #[allow(clippy::too_many_arguments)]
    fn set_part(
        &mut self,
        plan: &Geometry<'_>,
        (items, index): (&[Item], usize),
        piece: &Item,
        rows: std::ops::Range<usize>,
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
    ) -> Result<()> {
        self.heading_follows = false;
        self.external_next = items.get(index + 1).is_some();
        self.following_space = 0.;
        (self.closing, self.balance) = (false, false);
        let before = out.slices.len();
        let run = BodyRun { items: std::slice::from_ref(piece), next: items.get(index + 1), turns: None };
        self.run(plan, run, (index, 0), config, seats, out)?;
        if out.slices.len() > before
            && let Some(s) = out.slices.last_mut()
            && let Some(part) = piece.table_part()
        {
            s.lines = rows;
            if part.continues {
                // Nothing follows in the column that needs the grid.
                (s.depth, s.grid_end) = (piece.height(), false);
            }
            out.pieces.insert(s.key(), Arc::new(piece.clone()));
        }
        Ok(())
    }
}

impl Flow {
    /// Set the text before the table `at` again, up to it.
    pub(super) fn run_up_to(
        &mut self,
        plan: &Geometry<'_>,
        (run, at): (BodyRun<'_, '_>, usize),
        from: (usize, usize),
        config: FlowRunConfig,
        seats: &floats::Seats<'_>,
        out: &mut Pagination,
    ) -> Result<usize> {
        self.heading_follows = false;
        self.external_next = true;
        let (text, rest) = run.items.split_at(at);
        let last = &text[at - 1];
        self.following_space =
            if matches!(last.role, Role::Heading(_)) { heading::space_after(plan, last, rest.first()) } else { 0. };
        (self.closing, self.balance) = (false, false);
        self.run(plan, BodyRun { items: text, next: rest.first(), turns: run.turns }, from, config, seats, out)
    }
}
