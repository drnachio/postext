use super::{Content, FlowRunConfig, FlowRunOutput, Item, Role, SLICE_F64_STRIDE, floats};

// A trailing band already within one line of level closes on the grid
// *after* placement. No second solve or cursor adjustment is needed.
// Slices in this run are ordered by column. An unused column ends at the
// head that an object left it.
//
// Level text without a grid line above the foot of the page keeps its
// columns whole: no other cut is tried.
pub(super) fn level(
    initial: &FlowRunOutput,
    cfg: FlowRunConfig,
    (heads, owed): (&[f64], &[f64]),
    crowded: bool,
) -> Option<Option<f64>> {
    let grid = cfg.baseline_grid;
    if grid <= 0. {
        return None;
    }
    let mut bottoms = heads.to_vec();
    let mut painted = 0_f64;
    for (loc, depths) in initial
        .slices_u32
        .as_chunks::<{ super::SLICE_U32_STRIDE }>()
        .0
        .iter()
        .zip(initial.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0)
    {
        let column = loc[3] as usize;
        let y = heads[column] + depths[0];
        bottoms[column] = bottoms[column].max(y + depths[3]);
        painted = painted.max(y + depths[2]);
    }
    bottoms.iter_mut().zip(owed).for_each(|(b, o)| *b += o);
    let tallest = bottoms.iter().copied().fold(0., f64::max);
    let smallest = bottoms.iter().copied().fold(f64::INFINITY, f64::min);
    let cut = ((painted.max(tallest) - 0.01) / grid).ceil() * grid;
    let cut = cut.max(0.);
    // A page with nothing but hidden titles closes at its head.
    let bare = initial.blocks_consumed > 0;
    (tallest - smallest <= grid + 0.5 && (cut > 0. || bare))
        .then(|| Some(cut).filter(|c| crowded || *c < cfg.col_height - 0.01))
}

/// A column of a band as its text leaves it before any cut.
#[derive(Clone, Copy, Default)]
pub(super) struct End {
    pub text: bool,
    /// A box is the last thing in it.
    pub boxed: bool,
    /// What is empty under it.
    pub room: f64,
}

/// Whether balancing has something to fill in the columns of a band that is
/// still whole. A box takes any room, and the last column has no other.
pub(super) fn short(ends: &[End], grid: f64) -> bool {
    let last = ends.iter().rposition(|e| e.text);
    ends.iter().enumerate().any(|(at, e)| {
        let lines = Some(at) != last && e.room > grid - 0.02;
        e.text && (lines || e.boxed && e.room > grid * 0.1)
    })
}

/// One trial of a closing depth.
#[derive(Default)]
pub(super) struct Probe {
    pub run: FlowRunOutput,
    pub outcome: floats::Outcome,
}

pub(super) enum Visit {
    First,
    Late,
}

const RETRIES: usize = 3;

// A trial depth cannot strand the first heading of an otherwise empty
// column. A paragraph too short for its orphans and widows parts under a cut
// as it does at the foot of a page.
pub(super) fn protects(item: &Item) -> bool {
    matches!(item.role, Role::Heading(_)) && item.style.keep_next && !item.style.hidden
}

// What the columns of a run hold before its text, and their measures
// when these differ.
pub(super) struct Columns<'a> {
    pub heads: &'a [f64],
    /// The space each column keeps over titles that left it.
    pub owed: &'a [f64],
    /// A title across the page stands over the first column.
    pub titled: bool,
    pub first_offset: f64,
    pub widths: Option<&'a [f64]>,
    /// What balancing added to a block, from its index, the pieces that
    /// stand before this one and the white above it.
    pub added: &'a dyn Fn(usize, u32, f64) -> f64,
}

/// The leading that a closing band is cut by. An index or a list of
/// references set on a leading of its own is cut by whole lines of it, when
/// more than half of the lines share it and stand on its lattice.
pub(super) fn pitch(initial: &FlowRunOutput, items: &[Item], styles: &crate::Styles, grid: f64) -> f64 {
    if grid <= 0. || !items.iter().any(|i| pitched(i) && (i.height() - grid).abs() > 0.01) {
        return grid;
    }
    let slices = || {
        let positions = initial.slices_u32.as_chunks::<{ super::SLICE_U32_STRIDE }>().0;
        let depths = initial.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0;
        positions.iter().zip(depths).filter_map(|(at, d)| {
            let item = &items[at[0] as usize];
            pitched(item).then(|| (at[3], at[5].saturating_sub(at[4]) as usize, d[0], item.height()))
        })
    };
    shared_pitch(slices, styles, grid)
}

/// Lines that count for the leading of a band. A figure or a table in the
/// text, or a part of one, is a line of its own depth: alone in its band, it
/// is not divided to make the columns level.
pub(super) fn pitched(i: &Item) -> bool {
    match &i.content {
        Content::Text { .. } => !matches!(i.role, Role::Heading(_)) && !i.style.hidden,
        Content::Display(d) => d.floating.is_none() && !d.aside && !i.style.hidden,
        _ => false,
    }
}

/// The leading of a band, from the column, the number of lines, the top and
/// the line height of each piece of text in it.
pub(super) fn shared_pitch<I>(slices: impl Fn() -> I, styles: &crate::Styles, grid: f64) -> f64
where
    I: Iterator<Item = (u32, usize, f64, f64)>,
{
    if styles.settings["headings"]["balancing"]["trailingStep"] == "grid" {
        return grid;
    }
    let mut heights: Vec<(f64, usize)> = vec![];
    let mut total = 0;
    for (_, lines, _, height) in slices() {
        total += lines;
        match heights.iter_mut().find(|(h, _)| (h - height).abs() < 0.005) {
            Some((_, n)) => *n += lines,
            None => heights.push((height, lines)),
        }
    }
    let Some(&(pitch, most)) = heights.iter().rev().max_by_key(|(_, n)| *n) else { return grid };
    if most * 2 <= total || (pitch - grid).abs() <= 0.01 {
        return grid;
    }
    let mut standing = 0;
    let mut column = None;
    let mut phases: Vec<(i64, usize)> = vec![];
    let best = |phases: &[(i64, usize)]| phases.iter().map(|(_, n)| *n).max().unwrap_or(0);
    for (col, lines, y, height) in slices() {
        let first = match column {
            Some((c, first)) if c == col => first,
            _ => {
                standing += best(&phases);
                phases.clear();
                column = Some((col, y));
                y
            }
        };
        for line in 0..lines {
            // Half a line in, clear of the seam of the remainder. A phase
            // between two quarters of a pixel counts in both.
            let phase = (y + line as f64 * height - first + pitch / 2.).rem_euclid(pitch) / LATTICE;
            let low = phase.floor();
            let near = if low + 0.5 > phase { low - 1. } else { low + 1. };
            for k in [low as i64, near as i64] {
                match phases.iter_mut().find(|(p, _)| *p == k) {
                    Some((_, n)) => *n += 1,
                    None => phases.push((k, 1)),
                }
            }
        }
    }
    standing += best(&phases);
    if standing as f64 >= total as f64 * 0.8 { pitch } else { grid }
}

/// Two lines are on one lattice within this many pixels.
const LATTICE: f64 = 0.25;

/// How often a cut may move down a line. Finer steps take more of them to
/// reach as far.
pub(super) fn tries(pitch: f64, grid: f64) -> usize {
    if pitch > 0. && pitch < grid - 0.01 {
        ((RETRIES as f64 * grid / pitch - 0.01).ceil() as usize).min(2 * RETRIES)
    } else {
        RETRIES
    }
}

pub(super) fn cap(
    initial: &FlowRunOutput,
    (config, grid, origin): (FlowRunConfig, f64, f64),
    items: &[Item],
    solve: &mut impl FnMut(f64, &mut Probe),
    reservations: floats::Reservations,
    columns_at: Columns,
    visit: Visit,
) -> Option<f64> {
    let Columns { heads: initial_heads, owed, titled, first_offset, widths, added } = columns_at;
    let page = initial.cursor.page_index;
    let reserved = reservations.extra;
    let depth = |lines: usize| lines as f64 * grid - origin;
    let count = |depth: f64| ((depth + origin - 0.01) / grid).ceil().max(0.) as usize;
    let tries = tries(grid, config.baseline_grid);
    let columns = config.cols_per_page as usize;
    // Each slice starts *after* its collapsed before-space. Include
    // that space in the first estimate, just as the flow cursor does.
    // The title ends between grid lines only in the first column.
    let occupied =
        first_offset + initial.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter().map(|d| d[1] + d[3]).sum::<f64>();
    let occupied = occupied + owed.iter().sum::<f64>();
    // A trailing cut must leave the entire foot reservation
    // below it, even in a column with room left under the last line.
    let max = ((config.col_height - reservations.foot + origin + 0.01) / grid).floor() as usize;
    // Text that goes on in a wider column takes fewer lines there. The cut
    // shares it out by area.
    let area = widths.map(|widths| {
        let mut used = initial_heads.to_vec();
        used[0] += first_offset;
        for (loc, d) in initial
            .slices_u32
            .as_chunks::<{ super::SLICE_U32_STRIDE }>()
            .0
            .iter()
            .zip(initial.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0)
        {
            let c = loc[3] as usize;
            used[c] = used[c].max(initial_heads[c] + d[0] + d[3]);
        }
        used.iter_mut().zip(owed).for_each(|(u, o)| *u += o);
        let feet = (reserved - initial_heads.iter().sum::<f64>()).max(0.);
        used.iter().zip(widths).map(|(u, w)| u * w).sum::<f64>() / widths.iter().sum::<f64>() + feet / columns as f64
    });
    let mean = |total: f64| area.unwrap_or(total / columns as f64);
    let mut lo = count(mean(occupied)).max(1);
    lo = lo.max(count(reservations.min_height));
    // Even the last grid line can be short of the physical edge.
    // Probe it when the initial estimate consumes every full row.
    if lo > max || grid <= 0.0 {
        return None;
    }
    let mut hi = max;
    let mut selected = None;
    let mut probe = Probe::default();
    let fits_depth = |probe: &Probe, cap: f64| {
        let Probe { run: buf, outcome } = probe;
        if outcome.displaced {
            return false;
        }
        let slices = buf.slices_u32.as_chunks::<{ super::SLICE_U32_STRIDE }>().0;
        // An object under the title follows it there.
        let followed = outcome.heads.first().is_some_and(|&head| head > 0.);
        if titled && !followed && slices.first().is_some_and(|s| s[3] != 0) {
            return false;
        }
        // The trailing-band coordinator counts only visible text
        // columns after seating the pictures. A cut with a single
        // remaining receiver cannot be delivered.
        if outcome.heads.iter().filter(|&&head| cap - head > 0.5).nth(1).is_none() {
            return false;
        }
        if slices.windows(2).any(|pair| pair[0][3] != pair[1][3] && protects(&items[pair[0][0] as usize])) {
            return false;
        }
        // The last block of a column ends at its ink. Its margin and its
        // grid line belong to nothing there.
        buf.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter().zip(slices).enumerate().all(|(i, (s, entry))| {
            let item = &items[entry[0] as usize];
            let ends = slices.get(i + 1).is_none_or(|next| next[3] != entry[3]);
            let inked = (matches!(item.role, Role::ListItem(_))
                || matches!(item.role, Role::Paragraph | Role::Quote | Role::Note(_))
                    && (item.style.snap || entry[6] & super::SLICE_FLAG_SNAPPED != 0)
                || matches!(item.content, Content::Display(_)))
                && ends
                || matches!(item.content, Content::Inset(_))
                || matches!(item.role, Role::Heading(_) | Role::Formula | Role::Score);
            outcome.heads[entry[3] as usize] + s[0] + if inked { s[2] } else { s[3] } <= cap + 0.01
        })
    };
    // A delivered first cut gets one attempt to reclaim the whole lines
    // that its columns leave empty, below their ink.
    let raise = |lines: usize, probe: &mut Probe, solve: &mut dyn FnMut(f64, &mut Probe)| {
        let target = depth(lines);
        let positions = probe.run.slices_u32.as_chunks::<{ super::SLICE_U32_STRIDE }>().0;
        let sizes = probe.run.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0;
        let heads = &probe.outcome.heads;
        let mut bottoms = heads.clone();
        let mut room = vec![0.; heads.len()];
        let mut last = (u32::MAX, 0);
        for (pos, g) in positions.iter().zip(sizes) {
            let c = pos[3] as usize;
            bottoms[c] = bottoms[c].max(heads[c] + g[0] + g[2]);
            last = (pos[0], if pos[0] == last.0 { last.1 + 1 } else { 0 });
            room[c] += added(last.0 as usize, last.1, g[1]);
        }
        // The room that balancing added is not content.
        bottoms.iter_mut().zip(room).for_each(|(b, r)| *b -= r);
        // A column that an object takes down to the cut is not read.
        let open = heads.iter().zip(&bottoms).zip(&probe.outcome.floors).filter(|((h, _), _)| target - **h > 0.5);
        let empty = open.map(|((_, b), floor)| ((target.min(*floor) - b + 0.01) / grid).floor() as usize);
        let (free, open) = empty.fold((0, 0), |(free, n), lines| (free + lines, n + 1));
        let slack = free / open.max(1);
        if slack == 0 || slack >= lines {
            return target;
        }
        let tighter = depth(lines - slack);
        solve(tighter, probe);
        let whole = probe.run.cursor.page_index == page && probe.run.blocks_consumed as usize == items.len();
        if whole && fits_depth(probe, tighter) { tighter } else { target }
    };
    if items.iter().any(Item::is_strip)
        || reserved == 0.
            && items
                .iter()
                .any(|i| i.skip > 0. || matches!(i.role, Role::Heading(_) | Role::Table | Role::Figure | Role::Callout))
    {
        // Heading keeps, unsplit objects and written spaces make fit non-monotone. As in the trailing-band
        // coordinator, retry at most three grid rows below the mean.
        // Leave the original flow intact when no legal cut is found.
        let lo = lo.max(count(mean(occupied + reserved)));
        // A cap proposed in a different band needs one pass to
        // acquire its new origin before it can be tried there.
        let retries = match visit {
            Visit::First => tries,
            Visit::Late => tries - 1,
        };
        for lines in lo..=max.min(lo.saturating_add(retries)) {
            let target = depth(lines);
            solve(target, &mut probe);
            if probe.run.cursor.page_index == initial.cursor.page_index
                && probe.run.blocks_consumed as usize == items.len()
                && fits_depth(&probe, target)
            {
                return Some(if lines == lo { raise(lines, &mut probe, solve) } else { target });
            }
        }
        return None;
    }
    if reserved > 0.0 {
        // Include asymmetric reservations in the first closing-band cut.
        // A tighter trial is kept only when it holds all source slices.
        let mut lines = lo.max(count(mean(occupied + reserved)));
        // A trailing cut under an already occupied column head
        // has the same retry budget as any other proposed band.
        let max = if reservations.crowded { max.min(lines.saturating_add(tries)) } else { max };
        let mut fits = |trial: usize, buf: &mut Probe| {
            let cap = depth(trial);
            solve(cap, buf);
            buf.run.cursor.page_index == initial.cursor.page_index
                && buf.run.blocks_consumed as usize == items.len()
                && fits_depth(buf, cap)
        };
        let first = lines;
        while lines <= max && !fits(lines, &mut probe) {
            lines += 1
        }
        if lines > max {
            return None;
        }
        return Some(if lines == first { raise(lines, &mut probe, solve) } else { depth(lines) });
    }
    let first = lo;
    while lo <= hi {
        let mid = lo + (hi - lo) / 2;
        let target = depth(mid);
        solve(target, &mut probe);
        let fits = probe.run.cursor.page_index == initial.cursor.page_index
            && probe.run.blocks_consumed as usize == items.len()
            && fits_depth(&probe, target);
        if fits {
            selected = Some(mid);
            hi = mid - 1;
        } else {
            lo = mid + 1;
        }
    }
    let lines = selected?;
    if lines > first {
        return Some(depth(lines));
    }
    solve(depth(lines), &mut probe);
    Some(raise(lines, &mut probe, solve))
}

/// Which paragraphs balancing can set a line longer or shorter.
#[derive(Clone, Copy)]
pub(super) struct Adjustable {
    any: bool,
    ragged: bool,
}
impl Adjustable {
    pub fn read(styles: &crate::Styles) -> Self {
        let settings = &styles.settings["headings"]["balancing"];
        Self {
            any: settings["enabled"] != false && settings["looseParagraphs"] != false && styles.body.optimal,
            ragged: settings["fillShortColumns"] == true && styles.settings["bodyText"]["optimalRagged"] != false,
        }
    }
    pub fn takes(self, style: &crate::ParagraphStyle) -> bool {
        use crate::Alignment::{Center, Justify};
        self.any && style.optimal && (style.align == Justify || self.ragged && style.align != Center)
    }
}
