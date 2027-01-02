//! Core flow pagination, orphan/widow splitting, and multi-column balancing
//! kernels (#2408).
//!
//! Pure IEEE-754 f64 arithmetic matching `packages/postext/src/pipeline/blocks/`
//! (`orphanWidow.ts`, `placement.ts`, `lineFit.ts`, `lineSplit.ts`).

/// Fit tolerance in pixels (`FIT_EPS` in `placement.ts`).
pub const FIT_EPS: f64 = 0.01;

/// Number of whole definition lines payable from this frame. The first
/// piece can owe a line of body text. Continuations and empty terminal
/// frames can use the full depth. `before` includes the separator, any
/// prior note lines and the gap before this definition, all in pixels.
pub fn note_rows(available: f64, keep: f64, before: f64, leading: f64, remaining: usize) -> usize {
    if !available.is_finite() || !(leading.is_finite() && leading > 0.) || !keep.is_finite() || !before.is_finite() {
        return 0;
    }
    // Compare the entire charge with the tolerated frame edge.
    // Subtracting the separator before adding the tolerance would
    // reject a 19.49 px frame with a 9.5 px head and a 10 px line.
    let free = available + FIT_EPS - keep.max(0.) - before.max(0.);
    remaining.min((free / leading) as usize)
}

/// Configuration for orphan/widow-aware paragraph splitting.
#[derive(Clone, Copy, Debug)]
pub struct OrphanWidowConfig {
    pub avoid_orphans: bool,
    pub orphan_min_lines: u32,
    pub orphan_penalty: f64,
    pub avoid_widows: bool,
    pub widow_min_lines: u32,
    pub widow_penalty: f64,
    pub slack_weight: f64,
}

/// Result of scoring every candidate split `0..=min(space_remaining, total_lines)`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SplitChoice {
    pub split_at: u32,
    pub demerit: f64,
}

/// Exact port of `chooseParagraphSplit` in `orphanWidow.ts`.
#[inline]
pub fn choose_paragraph_split(total_lines: u32, space_remaining: u32, cfg: OrphanWidowConfig) -> SplitChoice {
    if total_lines == 0 {
        return SplitChoice { split_at: 0, demerit: 0.0 };
    }
    let max_fit = space_remaining.min(total_lines);
    if max_fit == 0 {
        return SplitChoice { split_at: 0, demerit: 0.0 };
    }

    let mut best_split = if max_fit >= total_lines { total_lines } else { max_fit.max(1) };
    let mut best_demerit = f64::INFINITY;

    for k in 0..=max_fit {
        let tail_lines = total_lines - k;
        let mut demerit = 0.0_f64;

        if k < space_remaining {
            let slack = (space_remaining - k) as f64;
            demerit += cfg.slack_weight * slack * slack;
        }

        // Widow: too few lines at BOTTOM of current column after a split.
        if cfg.avoid_widows && k > 0 && k < cfg.widow_min_lines && tail_lines > 0 {
            demerit += cfg.widow_penalty;
        }

        // Orphan: too few lines at TOP of next column after a split.
        if cfg.avoid_orphans && tail_lines > 0 && tail_lines < cfg.orphan_min_lines && k > 0 {
            demerit += cfg.orphan_penalty;
        }

        if demerit < best_demerit {
            best_demerit = demerit;
            best_split = k;
        }
    }

    SplitChoice { split_at: best_split, demerit: best_demerit }
}

// ---------------------------------------------------------------------------
// Batch contiguous flow pagination engine
// ---------------------------------------------------------------------------

/// Block flag bits packed into `blocks_u32[i * BLOCK_U32_STRIDE + 1]`.
pub const BLK_FLAG_CAN_SPLIT: u32 = 1 << 0;
pub const BLK_FLAG_AVOID_WIDOWS: u32 = 1 << 1;
pub const BLK_FLAG_AVOID_ORPHANS: u32 = 1 << 2;
pub const BLK_FLAG_IS_HEADING: u32 = 1 << 3;
pub const BLK_FLAG_KEEP_WITH_NEXT: u32 = 1 << 4;
pub const BLK_FLAG_SNAP_TO_GRID: u32 = 1 << 5;
pub const BLK_FLAG_SNAP_TOP_TO_GRID: u32 = 1 << 6;
pub const BLK_FLAG_REGAIN_GRID: u32 = 1 << 7;
pub const BLK_FLAG_NEXT_IS_HEADING: u32 = 1 << 8;
pub const BLK_FLAG_HAS_NEXT: u32 = 1 << 9;
pub const BLK_FLAG_NEXT_SNAPS_TOP: u32 = 1 << 10;
pub const BLK_FLAG_KEEP_WITH_NEXT_RULES: u32 = 1 << 11;
pub const BLK_FLAG_COLLAPSE_TOP_MARGIN: u32 = 1 << 12;
pub const BLK_FLAG_HOST_FALLBACK: u32 = 1 << 13;
/// An atomic block may accept a smaller height in this particular frame.
/// Only used with the native trial callback in `paginate_with_fitting`.
pub const BLK_FLAG_TRY_FIT: u32 = 1 << 14;
/// The block collapses its own margin with the exact space owed by the
/// block above, not with the whole grid lines that running text takes.
pub const BLK_FLAG_EXACT_GAP: u32 = 1 << 15;
/// This block has an entry in [FlowEdges::spaces].
pub const BLK_FLAG_SPACED: u32 = 1 << 16;
/// Text at the head of a column under a spanning opener starts at
/// [FlowEdges::text_start].
pub const BLK_FLAG_BAND_TEXT: u32 = 1 << 17;
/// Like a heading, stands level with the first heading below a spanning
/// opener when it heads another column of that sheet.
pub const BLK_FLAG_BAND_LEVEL: u32 = 1 << 18;
/// Repeats the head of a group whose rows go on in another column. It
/// stands only at the top of a column that the row after it opens.
pub const BLK_FLAG_REPEAT: u32 = 1 << 19;
/// An item of a list whose space may be taken back so that one more of
/// its lines stays in the column.
pub const BLK_FLAG_LIST: u32 = 1 << 20;
/// The item opens its list. The space above it is the margin of the list.
pub const BLK_FLAG_LIST_OPENS: u32 = 1 << 21;
/// The item can give and cannot ask, because its lines cite notes.
pub const BLK_FLAG_LIST_GIVES: u32 = 1 << 22;

/// Per-block `u32` stride in flat staging buffer:
/// `[0] line_count, [1] flags, [2] widow_min, [3] orphan_min, [4] min_next_lines, [5] space_after_lines`.
pub const BLOCK_U32_STRIDE: usize = 6;

/// Per-block `f64` stride in flat staging buffer:
/// `[0] line_height, [1] margin_top, [2] margin_bottom, [3] widow_penalty, [4] orphan_penalty, [5] slack_weight`.
pub const BLOCK_F64_STRIDE: usize = 6;

/// Per-emitted-slice `u32` stride:
/// `[0] block_index, [1] part_index, [2] page_index, [3] col_index, [4] start_line, [5] end_line, [6] slice_flags`.
pub const SLICE_U32_STRIDE: usize = 7;

/// Per-emitted-slice `f64` stride:
/// `[0] y, [1] spacing_before, [2] block_height, [3] snapped_height`.
pub const SLICE_F64_STRIDE: usize = 4;

/// Slice flag bits.
pub const SLICE_FLAG_WHOLE: u32 = 1 << 0;
pub const SLICE_FLAG_SNAPPED: u32 = 1 << 1;
pub const SLICE_FLAG_FIRST_IN_COL: u32 = 1 << 2;
pub const SLICE_FLAG_FORCE_EMPTY_COL: u32 = 1 << 3;
/// The block accepted the available space. Field 2 in the floating
/// slice stores its actual height before grid adjustment.
pub const SLICE_FLAG_FITTED: u32 = 1 << 4;

/// Mutable cursor state carried across flow pagination runs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowCursor {
    pub page_index: u32,
    pub col_index: u32,
    pub used_height: f64,
    pub pending_spacing: f64,
    pub blocks_in_col: u32,
    pub trailing_headings: u32,
    pub regains_under: bool,
    /// The part of `pending_spacing` really owed, where that field was
    /// rounded up to whole grid lines. None means it was not rounded.
    pub exact_spacing: Option<f64>,
    /// Depth that balancing gave to the blocks above in this column.
    pub balanced: f64,
}

impl FlowCursor {
    /// Space owed to the next block. A heading, formula or box returns
    /// to the grid by itself and takes only the exact remainder.
    pub fn owed(&self, exact: bool) -> f64 {
        self.exact_spacing.filter(|_| exact).unwrap_or(self.pending_spacing)
    }
}

/// Geometry parameters constant across a contiguous flow run.
#[derive(Clone, Copy, Debug)]
pub struct FlowRunConfig {
    pub col_height: f64,
    pub baseline_grid: f64,
    pub body_line_height: f64,
    pub cols_per_page: u32,
}

/// Output arena for `paginate_flow_run`.
#[derive(Default)]
pub struct FlowRunOutput {
    pub slices_u32: Vec<u32>,
    pub slices_f64: Vec<f64>,
    pub blocks_consumed: u32,
    pub cursor: FlowCursor,
}

impl Default for FlowCursor {
    fn default() -> Self {
        Self {
            page_index: 0,
            col_index: 0,
            used_height: 0.0,
            pending_spacing: 0.0,
            blocks_in_col: 0,
            trailing_headings: 0,
            regains_under: false,
            exact_spacing: None,
            balanced: 0.0,
        }
    }
}

#[inline]
fn snap_up(value: f64, grid: f64) -> f64 {
    if grid <= 0.0 {
        return value;
    }
    ((value - 0.01) / grid).ceil() * grid
}

#[inline]
fn advance_col(cursor: &mut FlowCursor, cols_per_page: u32) {
    cursor.col_index += 1;
    if cursor.col_index >= cols_per_page.max(1) {
        cursor.col_index = 0;
        cursor.page_index += 1;
    }
    cursor.used_height = 0.0;
    cursor.pending_spacing = 0.0;
    cursor.blocks_in_col = 0;
    cursor.trailing_headings = 0;
    cursor.regains_under = false;
    cursor.exact_spacing = None;
    cursor.balanced = 0.0;
}

/// The space a finished block takes and leaves to the next one.
struct Close {
    height: f64,
    snapped: bool,
    pending: f64,
    exact: Option<f64>,
}

impl Close {
    fn at(y: f64, ink: f64, margin: f64, snap: bool, grid: f64, carry: Option<f64>, foot: Option<f64>) -> Self {
        let mut out = Self { height: ink, snapped: snap, pending: margin, exact: None };
        if snap {
            let bottom = snap_up(y + ink + margin, grid);
            // A negative margin can return above the text, but never
            // above the top of its own block.
            out.height = (bottom - y).max(0.0);
            out.pending = 0.0;
            // The grid line below the foot is outside the column. End
            // the block at the foot and drop the space it still owed.
            if let Some(room) = foot.map(|v| v - y)
                && out.height > room + FIT_EPS
                && ink <= room + FIT_EPS
            {
                out.height = ink.max(room);
                out.snapped = false;
                return out;
            }
        } else if carry.is_some() {
            out.height += margin;
            out.pending = 0.0;
        }
        if let Some(gap) = carry {
            let owed = gap - (out.height - ink);
            if owed > 0.01 {
                out.pending = snap_up(owed, grid);
                out.exact = Some(owed);
            }
        }
        out
    }
}

/// Paginates a contiguous run of standard flow blocks into exact column slices.
///
/// Stops and yields cleanly if a block has `BLK_FLAG_HOST_FALLBACK` set or
/// requires rolling back headings placed before the start of this run.
pub fn paginate_flow_run(
    block_count: usize,
    blocks_u32: &[u32],
    blocks_f64: &[f64],
    cfg: FlowRunConfig,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
) -> u32 {
    paginate_in_frames(block_count, blocks_u32, blocks_f64, cfg, initial, out, &[])
}

/// Usable height in a single frame, after reserving float or footnote space.
/// Provide entries in ascending (page, column) order. A zero height skips
/// the frame. Frames without an entry use the ordinary column height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowFrame {
    pub page: u32,
    pub column: u32,
    pub height: f64,
}

/// The same line, widow, orphan and keep rules, with sparse frame-specific
/// limits. Existing buffer callers use an empty slice without allocation.
pub fn paginate_in_frames(
    block_count: usize,
    blocks_u32: &[u32],
    blocks_f64: &[f64],
    cfg: FlowRunConfig,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    frames: &[FlowFrame],
) -> u32 {
    paginate_with_limits(
        block_count,
        blocks_u32,
        blocks_f64,
        cfg,
        initial,
        out,
        FlowLimits { frames, ..Default::default() },
    )
}

/// A paragraph opening consumes space only beside its first lines.
/// All dimensions are local to the same flow as the block metrics.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowOpening {
    /// Index in the block buffers for this run.
    pub block: usize,
    /// The height of the raised part before snapping to the baseline grid.
    pub rise: f64,
    /// Keep this many opening lines together, unless even an empty column
    /// cannot hold them.
    pub sink: u32,
    /// Minimum depth, measured in body lines of this paragraph.
    pub reserve: u32,
}

/// A paragraph that introduces the next block, a list or a poem, whose
/// first lines must be able to stand under it. Otherwise its last line
/// goes on with them, or the whole paragraph if it would leave too few.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowLead {
    /// Index of the paragraph in the block buffers for this run.
    pub block: usize,
    /// Space between the paragraph and the block it introduces.
    pub gap: f64,
    /// Whether that block opens on a line of the baseline grid.
    pub snap: bool,
    /// Room that the first lines of that block need.
    pub need: f64,
    /// Whether the rule only holds for an unbroken paragraph that has
    /// something above it in its column.
    pub whole: bool,
}

/// Consecutive rows of a list that keep together where they can.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowGroup {
    /// Its first block in the buffers for this run.
    pub first: usize,
    /// The block after its last one.
    pub end: usize,
    /// What it asks for.
    pub rule: FlowGroupRule,
}

/// How a group of rows may part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FlowGroupRule {
    /// At least this many rows on each side of a column break.
    Edges(u32),
    /// This much room in the column where it begins, unless it opens it.
    Room(f64),
}

/// Optional limits outside the packed kernel ABI. Each list must be
/// sorted, with one entry per affected frame or paragraph.
#[derive(Clone, Copy, Debug, Default)]
pub struct FlowLimits<'a> {
    /// Frame-specific caps in ascending (page, column) order.
    pub frames: &'a [FlowFrame],
    /// Raised or sunk initials in ascending block order.
    pub openings: &'a [FlowOpening],
    /// Paragraphs kept with the start of the next block, in block order.
    pub leads: &'a [FlowLead],
    /// Lines, as (block, line), that no column break may precede unless
    /// a full column would stay empty. In ascending order.
    pub joined: &'a [(usize, u32)],
    /// Rows kept together, in block order and apart from one another.
    pub groups: &'a [FlowGroup],
}

/// Rows of a group that leave their column together.
struct Taken {
    rows: usize,
    first: usize,
    /// Headings right above them, when none of the group stays behind.
    headings: u32,
}

/// The rows of a group to move on with its row `at`, which does not fit.
/// None when the break leaves enough of them on both sides or when no
/// other break would do better.
fn rows_to_move(
    g: FlowGroup,
    (at, min): (usize, u32),
    blocks: &[u32],
    out: &FlowRunOutput,
    cursor: FlowCursor,
) -> Option<Taken> {
    let min = min as usize;
    let slices = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
    let here = |s: &&[u32; SLICE_U32_STRIDE]| (s[2], s[3]) == (cursor.page_index, cursor.col_index);
    let above = slices.iter().rev().take_while(here).take_while(|s| s[0] as usize >= g.first).count();
    let left = g.end - at;
    let rows = if above < min {
        above
    } else if left < min {
        if above + left < 2 * min { above } else { min - left }
    } else {
        0
    };
    if rows == 0 {
        return None;
    }
    let first = slices[slices.len() - rows];
    let mut headings = 0;
    if rows == above {
        let heads =
            |s: &&[u32; SLICE_U32_STRIDE]| blocks[s[0] as usize * BLOCK_U32_STRIDE + 1] & BLK_FLAG_IS_HEADING != 0;
        headings = slices.iter().rev().take_while(here).skip(rows).take_while(heads).count() as u32;
        // Under nothing but headings it opens its column already.
        if headings + rows as u32 >= cursor.blocks_in_col {
            return None;
        }
    }
    (first[1] == 0).then_some(Taken { rows, first: first[0] as usize, headings })
}

/// The space of a list that lets its item keep one more line, taken from
/// the margin above the list first and then evenly from between its items.
/// Moves up what `out` holds in the column and returns the space above the
/// item, or None when nothing changes.
fn shrink_list(
    (block, lines, spacing): (usize, u32, f64),
    line: f64,
    height: f64,
    kept: impl Fn(u32) -> u32,
    blocks: &[u32],
    out: &mut FlowRunOutput,
    cursor: &mut FlowCursor,
) -> Option<f64> {
    let flags = |i: usize| blocks[i * BLOCK_U32_STRIDE + 1];
    let own = flags(block);
    let room = height - cursor.used_height - spacing;
    let fit = ((room + FIT_EPS) / line).floor().max(0.) as u32;
    let need = f64::from(fit + 1) * line - room;
    if lines <= fit || need <= FIT_EPS || kept(fit + 1) <= kept(fit) {
        return None;
    }
    let snapped = own & BLK_FLAG_SNAP_TOP_TO_GRID != 0;
    let slices = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
    let sizes = out.slices_f64.as_chunks_mut::<SLICE_F64_STRIDE>().0;
    let here = |s: &&[u32; SLICE_U32_STRIDE]| (s[2], s[3]) == (cursor.page_index, cursor.col_index);
    let items = slices.iter().rev().take_while(here).take_while(|s| flags(s[0] as usize) & BLK_FLAG_LIST != 0);
    let start = slices.len() - items.count();
    // Position in the output (the item itself has none), space, and
    // whether that space is the margin above the list.
    let mut givers: Vec<(usize, f64, bool)> = (start..slices.len())
        .filter(|&at| slices[at][1] == 0 && slices[at][6] & SLICE_FLAG_FIRST_IN_COL == 0 && sizes[at][1] > FIT_EPS)
        .map(|at| (at, sizes[at][1], at == start))
        .collect();
    if spacing > FIT_EPS {
        givers.push((slices.len(), spacing, own & BLK_FLAG_LIST_OPENS != 0));
    }
    givers.retain(|g| !(g.2 && snapped));
    if givers.iter().map(|g| g.1).sum::<f64>() + FIT_EPS < need {
        return None;
    }
    let mut left = need;
    let mut taken = vec![0.; slices.len() + 1 - start];
    for &(at, gap, _) in givers.iter().filter(|g| g.2) {
        let px = gap.min(left);
        taken[at - start] = px;
        left -= px;
    }
    givers.retain(|g| !g.2);
    givers.sort_by(|a, b| a.1.total_cmp(&b.1));
    // A smaller gap gives all it has and the others share the rest.
    let mut rest = givers.as_slice();
    while left > FIT_EPS / 10.
        && let Some((&(at, gap, _), others)) = rest.split_first()
    {
        let share = left / rest.len() as f64;
        if gap > share {
            for &(at, ..) in rest {
                taken[at - start] = share;
            }
            break;
        }
        taken[at - start] = gap;
        left -= gap;
        rest = others;
    }
    let mut moved = 0.;
    for (size, px) in sizes[start..].iter_mut().zip(&taken) {
        moved += px;
        size[0] -= moved;
        size[1] -= px;
    }
    cursor.used_height -= moved;
    Some(spacing - taken[slices.len() - start])
}

/// Paginate with local page reservations and paragraph openings.
/// The y coordinate of a slice describes its body, after any rise.
/// A continued slice incurs neither rise nor a second minimum height.
pub fn paginate_with_limits(
    block_count: usize,
    blocks_u32: &[u32],
    blocks_f64: &[f64],
    cfg: FlowRunConfig,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    limits: FlowLimits<'_>,
) -> u32 {
    paginate_across_pages(block_count, blocks_u32, blocks_f64, FlowPages::uniform(cfg), initial, out, limits)
}

/// Geometry at the initial cursor and on all following sheets. A divider
/// can have one deeper or shallower frame while later leaves keep the
/// ordinary number of columns. Both configurations use the same units.
#[derive(Clone, Copy, Debug)]
pub struct FlowPages {
    /// Configuration used while the cursor is still on its initial page.
    pub first: FlowRunConfig,
    /// Configuration after the first page break, even mid-paragraph.
    pub following: FlowRunConfig,
}

impl FlowPages {
    /// All sheets have the same maximum depth and column count.
    pub fn uniform(config: FlowRunConfig) -> Self {
        Self { first: config, following: config }
    }
}

/// Paginate a run whose first sheet can differ from its continuation.
/// Frame reservations are keyed by absolute physical page and column.
/// The packed slice and cursor formats are identical to [paginate_with_limits].
pub fn paginate_across_pages(
    block_count: usize,
    blocks_u32: &[u32],
    blocks_f64: &[f64],
    pages: FlowPages,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    limits: FlowLimits<'_>,
) -> u32 {
    paginate_with_fitting(
        block_count,
        blocks_u32,
        blocks_f64,
        pages,
        initial,
        out,
        FlowTrial { limits, measure: &mut |_, _| None },
    )
}

/// An optional measurement step for atomic objects. The callback
/// receives a zero-based block index and the exact available depth
/// after spacing, float reservations and column caps. A trial can be
/// repeated or discarded by a heading rewind or balancing pass. Keep
/// the natural block inputs immutable for the next column.
pub struct FlowTrial<'a> {
    /// The same reservations and openings as in `paginate_across_pages`.
    pub limits: FlowLimits<'a>,
    /// Return the candidate height, or `None` to keep the natural one.
    pub measure: &'a mut dyn FnMut(usize, f64) -> Option<f64>,
}

/// Paginate with a local fitting opportunity for flagged, indivisible
/// blocks. Ordinary paragraphs use the same path as `paginate_across_pages`.
pub fn paginate_with_fitting(
    block_count: usize,
    blocks_u32: &[u32],
    blocks_f64: &[f64],
    pages: FlowPages,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    trial: FlowTrial<'_>,
) -> u32 {
    paginate_observed(
        FlowBlocks { count: block_count, ints: blocks_u32, dimensions: blocks_f64 },
        pages,
        initial,
        out,
        trial,
        |_| {},
    )
}

/// Parallel, borrowed staging buffers for one flow run.
#[derive(Clone, Copy)]
pub struct FlowBlocks<'a> {
    /// Number of initialized block records.
    pub count: usize,
    /// Integer records of stride [BLOCK_U32_STRIDE].
    pub ints: &'a [u32],
    /// Measurements of stride [BLOCK_F64_STRIDE].
    pub dimensions: &'a [f64],
}

/// A heading group moved out of a previously occupied column.
/// The refunded boxes exclude their collapsed preceding spaces.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HeadingRewind {
    /// Page from which the headings were removed.
    pub page: u32,
    /// Column from which the headings were removed.
    pub column: u32,
    /// Total before-space left behind by the removed boxes.
    pub spacing: f64,
}

/// Like [paginate_with_fitting], reporting heading refunds in the
/// current trial only. Discard these events with a rejected trial.
/// The regular slice buffers and their wire strides are unchanged.
pub fn paginate_observed(
    blocks: FlowBlocks<'_>,
    pages: FlowPages,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    trial: FlowTrial<'_>,
    rewind: impl FnMut(HeadingRewind),
) -> u32 {
    paginate_in_band(blocks, pages, initial, out, trial, FlowEdges::default(), rewind)
}

/// Context that lives just outside the current contiguous block run.
/// Keeping it separate leaves all packed block and slice strides intact.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowEdges<'a> {
    /// Position of the first visible heading below a spanning opener,
    /// relative to the grid origin. Align heading starts in the other
    /// columns of this sheet when the first heading was placed here.
    pub heading_start: Option<f64>,
    /// Where text starts at the head of the other columns of this sheet:
    /// the foot of the spanning opener and the margin it leaves.
    pub text_start: Option<f64>,
    /// An earlier run placed that first heading. Otherwise it is the
    /// first block of this run.
    pub heading_placed: bool,
    /// Additional space in layout units between the last heading and
    /// the first text in the next run. This may be a fraction of a line.
    pub following_space: f64,
    /// Sorted by block. Read only for blocks with [BLK_FLAG_SPACED].
    pub spaces: &'a [FlowSpace],
    /// Space above a piece of a block that opens a column under an object.
    /// Sorted by block and piece.
    pub heads: &'a [FlowHead],
    /// End a snapped block at the column foot when its text fits but its
    /// margin or grid line does not. A trial cut keeps the overrun.
    pub keep_foot: bool,
    /// A heading may close the last column of an even page, its text then
    /// opening the page that faces it.
    pub facing: bool,
    /// Depth of the page when the columns are the rest of one, under a
    /// page-wide object. A heading with no room for its text moves on from
    /// there, even one that opens the column. 0 when they are whole or were
    /// cut to end level.
    pub whole: f64,
}

/// Space around a block that is not a plain collapsing margin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowSpace {
    /// Index into the current batch of blocks.
    pub block: usize,
    /// Added to the pending space above the block, before it collapses
    /// with the block's own margin. Usually a negative container margin.
    pub pull: f64,
    /// Space due below the block, measured from its text. The grid snap
    /// spends part of it and the rest is owed to the next block.
    pub carry: Option<f64>,
    /// Added above the block once its margins and its grid line are
    /// settled, unless it opens a column. Column balancing uses it.
    pub extra: f64,
    /// The part of the block's own depth that balancing gave it, by setting
    /// it in more lines.
    pub longer: f64,
    /// Space asked for above the block, on top of its margins. It comes
    /// before the grid line and a column head drops it.
    pub skip: f64,
    /// Minimum space above a block or continuation opening a column.
    /// Unlike a margin this makes room for content such as a rule.
    pub head: f64,
    /// Room a heading needs under itself for the space that follows it.
    pub below: f64,
    /// A heading that opens a column keeps the part of its space above
    /// that is no whole grid line.
    pub kept: Option<FlowRemainder>,
}

/// The space above a heading and the box it takes to the grid, or that of
/// the run of headings it opens.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowRemainder {
    /// Space above the heading under other text.
    pub above: f64,
    /// From the top of the heading to the foot of the margin that goes to
    /// the grid.
    pub depth: f64,
}

impl FlowRemainder {
    /// What stays of the space at the head of a column. The box ends on the
    /// grid line it would end on without it.
    fn kept(self, used: f64, grid: f64, height: f64) -> f64 {
        let foot = snap_up(used + self.depth, grid);
        if foot > height + FIT_EPS {
            return 0.;
        }
        let kept = self.above - (snap_up(used + self.above + self.depth, grid) - foot);
        if kept > 0.01 { kept } else { 0. }
    }
}

/// Room added between the object at the head of a column and the piece of a
/// block that follows it there. The piece takes it along to another column.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FlowHead {
    /// Index into the current batch of blocks.
    pub block: usize,
    /// How many pieces of the block this batch placed before.
    pub piece: u32,
    /// Added space in layout units.
    pub height: f64,
}

/// Paginate as in [paginate_observed] with a preceding opener or
/// following explicit space. Neither changes the coordinates of a
/// fresh sheet. Callers must still place the explicit space in flow.
pub fn paginate_in_band(
    blocks: FlowBlocks<'_>,
    pages: FlowPages,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    trial: FlowTrial<'_>,
    edges: FlowEdges<'_>,
    rewind: impl FnMut(HeadingRewind),
) -> u32 {
    paginate_by_column(blocks, pages, initial, out, trial, edges, &mut OnRewind(rewind))
}

/// A new attempt to place part or all of a paragraph. A keep can
/// rewind into an earlier block. Do not retain speculative cuts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColumnTurn {
    /// Index into the current batch of blocks.
    pub block: usize,
    /// Number of lines of this block already placed in this run.
    pub first_line: u32,
    /// Physical sheet index.
    pub page: u32,
    /// Logical text column in reading order on this sheet.
    pub column: u32,
}

/// The part of a block that a column just received.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColumnPart {
    /// Index into the current batch of blocks.
    pub block: usize,
    /// First line of the part, and the line after its last.
    pub lines: (u32, u32),
    /// Whether the block ends here.
    pub last: bool,
    pub page: u32,
    pub column: u32,
    /// Where the part starts, from the head of the column.
    pub top: f64,
    /// Depth the column has used, up to the foot of the part.
    pub used: f64,
}

/// The answer of [`ColumnEvents::beside`] to a text that cannot run there.
pub const AGAIN: u32 = u32::MAX;

/// The space around a block in the column that receives it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlowMargins {
    pub top: f64,
    pub bottom: f64,
    /// As [`FlowSpace::carry`].
    pub carry: Option<f64>,
    /// The block ends on a grid line.
    pub snap: bool,
}

/// What a host sees and decides while a run is placed. Every call belongs
/// to the current trial only.
pub trait ColumnEvents {
    /// Observe displaced headings as in [paginate_observed].
    fn rewind(&mut self, _event: HeadingRewind) {}
    /// Return the total line count including the prefix already placed.
    /// Return None to keep the current count. A count no greater than
    /// the prefix aborts the trial at this block. Discard its output.
    fn lines(&mut self, _turn: ColumnTurn) -> Option<u32> {
        None
    }
    /// Height of each line of a block, or of a whole one, where it depends on
    /// the receiving column. Asked after [`Self::lines`].
    fn height(&mut self, _turn: ColumnTurn) -> Option<f64> {
        None
    }
    /// The space around a whole block where it depends on the receiving
    /// column. Asked after [`Self::height`].
    fn margins(&mut self, _turn: ColumnTurn) -> Option<FlowMargins> {
        None
    }
    /// Whether a line stays with the one before it, for a block whose lines
    /// depend on the receiving column. Otherwise [`FlowLimits::joined`] says.
    fn joins(&mut self, _turn: ColumnTurn, _line: u32) -> Option<bool> {
        None
    }
    /// The same as [`Self::lines`] once the first of the lines has its place,
    /// `y` below the head of the column, for a text that runs beside an
    /// object. The answer must settle when the question does not change.
    /// With [`AGAIN`] the text goes under the object instead: the kernel
    /// asks for the room of the column once more, from the first line.
    fn beside(&mut self, _turn: ColumnTurn, _y: f64) -> Option<u32> {
        None
    }
    /// Whether an object stands at the head of a column. The text under it
    /// is not level with the text under the opener of the page.
    fn headed(&self, _turn: ColumnTurn) -> bool {
        false
    }
    /// Whether a list may give back space to win a line in its column. Not
    /// where lines were broken for the place they stand at.
    fn gives(&self, _turn: ColumnTurn) -> bool {
        true
    }
    /// The depth of the receiving column, asked before each attempt. The
    /// host may reserve part of this column or of any later one here, and
    /// may bring the text of a column with no slices of this run back to
    /// its head. The depth of the page configuration is still a limit.
    fn room(&mut self, _turn: ColumnTurn, _cursor: &mut FlowCursor) -> f64 {
        f64::INFINITY
    }
    /// Depth that the text from `turn` up to line `end.1` of block `end.0`
    /// takes from the foot of its column besides its own lines, such as the
    /// notes it calls. It may not shrink as the text grows.
    fn owed(&mut self, _turn: ColumnTurn, _end: (usize, u32)) -> f64 {
        0.
    }
    /// The column takes `at` of the `remaining` lines of the block and the
    /// rest goes on. The host may set the lines again. It then returns their
    /// total count, including the prefix already placed, and the column is
    /// tried again. It may do so only a bounded number of times.
    fn split(&mut self, _turn: ColumnTurn, _at: u32, _remaining: u32) -> Option<u32> {
        None
    }
    /// A part was placed. A later rewind can only take headings away.
    fn placed(&mut self, _part: ColumnPart) {}
}

struct OnRewind<F>(F);
impl<F: FnMut(HeadingRewind)> ColumnEvents for OnRewind<F> {
    fn rewind(&mut self, event: HeadingRewind) {
        (self.0)(event);
    }
}

/// Paginate as in [paginate_in_band] with text measures determined
/// by the receiving column. Keep all previously placed lines intact,
/// and use the same height per line as in the original [FlowBlocks].
/// The caller must ensure that each split advances through the text.
pub fn paginate_by_column(
    blocks: FlowBlocks<'_>,
    pages: FlowPages,
    initial: FlowCursor,
    out: &mut FlowRunOutput,
    trial: FlowTrial<'_>,
    edges: FlowEdges<'_>,
    events: &mut impl ColumnEvents,
) -> u32 {
    let FlowBlocks { count: block_count, ints: blocks_u32, dimensions: blocks_f64 } = blocks;
    let FlowLimits { frames, openings, leads, joined, groups } = trial.limits;
    let remove_headings = |out: &mut FlowRunOutput, cursor: FlowCursor, events: &mut dyn FnMut(HeadingRewind)| {
        let n = out.slices_u32.len() / SLICE_U32_STRIDE - cursor.trailing_headings as usize;
        let first = out.slices_u32[n * SLICE_U32_STRIDE] as usize;
        let removed = &out.slices_f64[n * SLICE_F64_STRIDE..];
        let spacing = removed.as_chunks::<SLICE_F64_STRIDE>().0.iter().map(|d| d[1]).sum();
        events(HeadingRewind { page: cursor.page_index, column: cursor.col_index, spacing });
        out.slices_u32.truncate(n * SLICE_U32_STRIDE);
        out.slices_f64.truncate(n * SLICE_F64_STRIDE);
        first
    };
    out.slices_u32.clear();
    out.slices_f64.clear();
    let mut cursor = initial;
    // Track how many trailing headings in the current column were emitted
    // during THIS run so we can cleanly roll them back on keepWithNext.
    let mut run_trailing_headings: u32 = 0;
    let mut i: usize = 0;

    while i < block_count {
        let ub = i * BLOCK_U32_STRIDE;
        let fb = i * BLOCK_F64_STRIDE;
        if ub + BLOCK_U32_STRIDE > blocks_u32.len() || fb + BLOCK_F64_STRIDE > blocks_f64.len() {
            break;
        }
        let mut total_lines = blocks_u32[ub];
        let flags = blocks_u32[ub + 1];
        if (flags & BLK_FLAG_HOST_FALLBACK) != 0 || total_lines == 0 {
            break;
        }

        let widow_min = blocks_u32[ub + 2];
        let orphan_min = blocks_u32[ub + 3];
        let min_next_lines = blocks_u32[ub + 4];
        let space_after_lines = blocks_u32[ub + 5];

        let mut line_height = blocks_f64[fb];
        let mut margin_top = blocks_f64[fb + 1];
        let mut margin_bottom = blocks_f64[fb + 2];
        let widow_penalty = blocks_f64[fb + 3];
        let orphan_penalty = blocks_f64[fb + 4];
        let slack_weight = blocks_f64[fb + 5];

        let can_split = (flags & BLK_FLAG_CAN_SPLIT) != 0;
        let avoid_widows = (flags & BLK_FLAG_AVOID_WIDOWS) != 0;
        let avoid_orphans = (flags & BLK_FLAG_AVOID_ORPHANS) != 0;
        let is_heading = (flags & BLK_FLAG_IS_HEADING) != 0;
        let keep_with_next = (flags & BLK_FLAG_KEEP_WITH_NEXT) != 0;
        let mut snap_to_grid = (flags & BLK_FLAG_SNAP_TO_GRID) != 0;
        let snap_top = (flags & BLK_FLAG_SNAP_TOP_TO_GRID) != 0;
        let regain_grid = (flags & BLK_FLAG_REGAIN_GRID) != 0;
        let next_is_heading = (flags & BLK_FLAG_NEXT_IS_HEADING) != 0;
        let has_next = (flags & BLK_FLAG_HAS_NEXT) != 0;
        let next_snaps_top = (flags & BLK_FLAG_NEXT_SNAPS_TOP) != 0;
        let keep_with_next_rules = (flags & BLK_FLAG_KEEP_WITH_NEXT_RULES) != 0;
        let collapse_top = (flags & BLK_FLAG_COLLAPSE_TOP_MARGIN) != 0;

        // A keep can rewind to a preceding heading. Look up by index
        // so that no transient state survives that rollback.
        let opening = openings.binary_search_by_key(&i, |o| o.block).ok().map(|pos| openings[pos]);
        let lead = leads.binary_search_by_key(&i, |l| l.block).ok().map(|pos| leads[pos]);
        let mut space = if flags & BLK_FLAG_SPACED != 0 {
            edges
                .spaces
                .binary_search_by_key(&i, |s| s.block)
                .map_or_else(|_| FlowSpace::default(), |at| edges.spaces[at])
        } else {
            FlowSpace::default()
        };
        let group = match groups.partition_point(|g| g.end <= i) {
            at if at < groups.len() && groups[at].first <= i => Some(groups[at]),
            _ => None,
        };
        if flags & BLK_FLAG_REPEAT != 0 {
            let next = blocks_u32.get(ub + BLOCK_U32_STRIDE).zip(blocks_f64.get(fb + BLOCK_F64_STRIDE..));
            let Some((&lines, metrics)) = next.filter(|_| i + 1 < block_count) else {
                i += 1;
                continue;
            };
            if cursor.blocks_in_col > 0 {
                let cfg = if cursor.page_index == initial.page_index { pages.first } else { pages.following };
                let height = frames
                    .binary_search_by_key(&(cursor.page_index, cursor.col_index), |f| (f.page, f.column))
                    .map_or(cfg.col_height, |at| frames[at].height.min(cfg.col_height).max(0.));
                let need = f64::from(lines) * metrics[0] + cursor.pending_spacing.max(metrics[1]);
                if need <= height - cursor.used_height + FIT_EPS {
                    i += 1;
                    continue;
                }
                advance_col(&mut cursor, cfg.cols_per_page);
                run_trailing_headings = 0;
            }
        }
        let mut start_line: u32 = 0;
        let mut part_idx: u32 = 0;
        // A short frame (for example below a page-wide title) can yield
        // to the next one before sacrificing protected paragraph lines.
        // Bound the retries per block, even across a successful split.
        let mut short_moves = 0;
        let mut rewound_to: Option<usize> = None;
        let mut need_host_yield = false;

        while start_line < total_lines {
            // A split, carry or heading rewind can change sheets even
            // while processing a single input block.
            let cfg = if cursor.page_index == initial.page_index { pages.first } else { pages.following };
            let turn =
                ColumnTurn { block: i, first_line: start_line, page: cursor.page_index, column: cursor.col_index };
            let offered = events.room(turn, &mut cursor);
            if let Some(count) = events.lines(turn) {
                if count <= start_line {
                    need_host_yield = true;
                    break;
                }
                total_lines = count;
            }
            if let Some(height) = events.height(turn) {
                line_height = height;
            }
            if let Some(m) = events.margins(turn) {
                (margin_top, margin_bottom, space.carry, snap_to_grid) = (m.top, m.bottom, m.carry, m.snap);
            }
            let is_first = cursor.blocks_in_col == 0;
            let mut spacing_before = 0.0_f64;
            // What balancing adds here is not room that later blocks lost.
            let mut added = if part_idx == 0 { space.longer } else { 0. };
            let mut remainder = space.kept.filter(|_| is_first && part_idx == 0);
            let faces = edges.facing && cursor.page_index % 2 == 1 && cursor.col_index + 1 == cfg.cols_per_page;
            // A run of headings does not part even there.
            let keep_run = keep_with_next && (!faces || is_heading);
            let keep_with_next = keep_with_next && !faces;

            if !is_first {
                spacing_before = cursor.pending_spacing;
                if part_idx == 0 {
                    spacing_before = cursor.owed(flags & BLK_FLAG_EXACT_GAP != 0) + space.pull;
                }
                if (is_heading || collapse_top) && margin_top > spacing_before {
                    spacing_before = margin_top;
                }
                if part_idx == 0 {
                    spacing_before += space.skip;
                }
                if part_idx == 0 && (snap_top || (!is_heading && cursor.regains_under)) {
                    let target = snap_up(cursor.used_height + spacing_before, cfg.baseline_grid);
                    spacing_before = target - cursor.used_height;
                }
                if part_idx == 0 {
                    spacing_before += space.extra;
                    added += space.extra;
                }
            } else if !edges.heads.is_empty()
                && let Ok(at) = edges.heads.binary_search_by_key(&(i, part_idx), |h| (h.block, h.piece))
                && events.headed(turn)
            {
                spacing_before = edges.heads[at].height;
                added += spacing_before;
            } else if cursor.page_index == initial.page_index && cursor.col_index > 0 && !events.headed(turn) {
                let level = is_heading || flags & BLK_FLAG_BAND_LEVEL != 0;
                let placed = edges.heading_placed || i > 0 && out.slices_u32.get(3) == Some(&0);
                let start = edges.heading_start.filter(|_| level && placed);
                let text = edges.text_start.filter(|_| level || flags & BLK_FLAG_BAND_TEXT != 0);
                if let Some(at) = start.or(text).filter(|x| x.is_finite()) {
                    spacing_before = at;
                    remainder = None;
                }
            }

            if is_first {
                spacing_before = spacing_before.max(space.head);
            }
            let first_opening = if part_idx == 0 { opening } else { None };
            if let Some(opener) = first_opening.filter(|o| o.rise > 0.5) {
                let grid = cfg.baseline_grid;
                spacing_before += if grid > 0.0 { ((opener.rise - 0.5) / grid).ceil() * grid } else { opener.rise };
            }
            let height = frames
                .binary_search_by_key(&(cursor.page_index, cursor.col_index), |entry| (entry.page, entry.column))
                .map_or(cfg.col_height, |i| frames[i].height.min(cfg.col_height))
                .min(offered)
                .max(0.0);
            if let Some(remainder) = remainder {
                spacing_before += remainder.kept(cursor.used_height, cfg.baseline_grid, height);
            }
            if let Some(count) = events.beside(turn, cursor.used_height + spacing_before) {
                if count == AGAIN {
                    continue;
                }
                if count <= start_line {
                    need_host_yield = true;
                    break;
                }
                total_lines = count;
            }
            let remain_lines = total_lines - start_line;
            let required = first_opening.map_or(remain_lines, |o| remain_lines.max(o.reserve));
            // The band under a page-wide object is short for its page.
            let banded = short_moves < 4 && height < edges.whole - cfg.baseline_grid;
            let short = banded || short_moves < 4 && height < cfg.col_height - cfg.baseline_grid;
            let mut owed = events.owed(turn, (i, total_lines));
            if flags & (BLK_FLAG_LIST | BLK_FLAG_LIST_GIVES) == BLK_FLAG_LIST
                && !is_first
                && part_idx == 0
                && owed <= 0.
                && events.gives(turn)
            {
                let rules = OrphanWidowConfig {
                    avoid_orphans,
                    orphan_min_lines: orphan_min,
                    orphan_penalty,
                    avoid_widows,
                    widow_min_lines: widow_min,
                    widow_penalty,
                    slack_weight,
                };
                let kept = |fit: u32| match fit {
                    _ if remain_lines <= fit => remain_lines,
                    0 => 0,
                    _ if can_split => choose_paragraph_split(remain_lines, fit, rules).split_at,
                    _ => 0,
                };
                let asked = (i, remain_lines, spacing_before);
                if let Some(left) = shrink_list(asked, line_height, height, kept, blocks_u32, out, &mut cursor) {
                    spacing_before = left;
                }
            }
            let available = height - cursor.used_height;
            let mut effective_available = available - spacing_before;
            let rows_in = |room: f64| {
                if room > 0.0 && line_height > 0.0 {
                    ((room + FIT_EPS) / line_height).floor().max(0.0) as u32
                } else {
                    0
                }
            };
            let mut lines_per_avail = rows_in(effective_available);
            if owed > 0. {
                let mut n = lines_per_avail;
                while n > 0
                    && f64::from(n) * line_height + events.owed(turn, (i, (start_line + n).min(total_lines)))
                        > effective_available + FIT_EPS
                {
                    n -= 1;
                }
                // Not even one line with what it owes. No other column does
                // better than a whole empty one, so the text goes there.
                if n == 0 && is_first && !short {
                    owed = 0.;
                } else {
                    lines_per_avail = n;
                }
                effective_available -= owed;
            }
            let natural = (required as f64) * line_height;
            let fit = if flags & BLK_FLAG_TRY_FIT != 0
                && !can_split
                && !is_heading
                && required == 1
                && effective_available > 0.
                && natural > effective_available + FIT_EPS
            {
                (trial.measure)(i, effective_available)
                    .filter(|h| h.is_finite() && *h > 0. && *h <= effective_available + FIT_EPS)
            } else {
                None
            };
            let total_remain_height = fit.unwrap_or(natural);

            // A group that a fresh column would hold does not begin here,
            // unless nothing but headings stands above it.
            let parted = part_idx == 0
                && cursor.trailing_headings < cursor.blocks_in_col
                && group.is_some_and(|g| {
                    matches!(g.rule, FlowGroupRule::Room(room) if g.first == i
                        && room > effective_available + owed - events.owed(turn, (g.end - 1, u32::MAX)) + FIT_EPS)
                });

            // --- Case 1: Whole block / remaining lines fit ---
            if !parted && total_remain_height <= effective_available + FIT_EPS {
                // A wrapped box at the head leaves the title first in
                // reading order but partway down the column. A die cut
                // can also move the cursor and repeat on the next leaf.
                if is_heading
                    && keep_with_next
                    && !next_is_heading
                    && has_next
                    && (cursor.blocks_in_col > cursor.trailing_headings
                        || banded
                        || is_first && cursor.used_height > FIT_EPS && short_moves < 4 && events.headed(turn))
                {
                    let would_used = cursor.used_height + spacing_before;
                    let natural_bottom = would_used + total_remain_height + margin_bottom;
                    let snapped_bottom = if snap_to_grid || regain_grid || next_snaps_top {
                        snap_up(natural_bottom, cfg.baseline_grid)
                    } else {
                        natural_bottom
                    };
                    let remain_after = height - snapped_bottom;
                    let min_space_after = (min_next_lines as f64) * cfg.body_line_height
                        + (space_after_lines as f64) * cfg.baseline_grid
                        + space.below
                        + if i + 1 == block_count { edges.following_space.max(0.) } else { 0. };

                    if remain_after < min_space_after - FIT_EPS {
                        if cursor.trailing_headings > 0 {
                            if run_trailing_headings < cursor.trailing_headings {
                                // Cannot roll back headings placed before this batch: yield!
                                need_host_yield = true;
                                break;
                            }
                            let first_block = remove_headings(out, cursor, &mut |e| events.rewind(e));
                            advance_col(&mut cursor, cfg.cols_per_page);
                            run_trailing_headings = 0;
                            rewound_to = Some(first_block);
                            break;
                        }
                        short_moves += u32::from(is_first);
                        advance_col(&mut cursor, cfg.cols_per_page);
                        run_trailing_headings = 0;
                        continue;
                    }
                }

                if let Some(lead) = lead.filter(|l| !l.whole || (part_idx == 0 && !is_first)) {
                    let bottom = cursor.used_height + spacing_before + total_remain_height;
                    let start =
                        if lead.snap { snap_up(bottom + lead.gap, cfg.baseline_grid) } else { bottom + lead.gap };
                    let keep = remain_lines - 1;
                    let min_keep = if avoid_widows { widow_min.max(1) } else { 1 };
                    let room = height - start + cursor.balanced + added;
                    if room < lead.need - FIT_EPS {
                        if keep >= min_keep {
                            let y = cursor.used_height + spacing_before;
                            let part_height = f64::from(keep) * line_height;
                            let sflags = if is_first { SLICE_FLAG_FIRST_IN_COL } else { 0 };
                            out.slices_u32.extend_from_slice(&[
                                i as u32,
                                part_idx,
                                cursor.page_index,
                                cursor.col_index,
                                start_line,
                                start_line + keep,
                                sflags,
                            ]);
                            out.slices_f64.extend_from_slice(&[y, spacing_before, part_height, part_height]);
                            events.placed(ColumnPart {
                                block: i,
                                lines: (start_line, start_line + keep),
                                last: false,
                                page: cursor.page_index,
                                column: cursor.col_index,
                                top: y,
                                used: y + part_height,
                            });
                            start_line += keep;
                            part_idx += 1;
                            advance_col(&mut cursor, cfg.cols_per_page);
                            run_trailing_headings = 0;
                            continue;
                        }
                        // A paragraph under nothing but headings cannot do
                        // better anywhere else.
                        if part_idx == 0 && cursor.trailing_headings < cursor.blocks_in_col {
                            if keep_with_next && cursor.trailing_headings > 0 {
                                if run_trailing_headings < cursor.trailing_headings {
                                    need_host_yield = true;
                                    break;
                                }
                                rewound_to = Some(remove_headings(out, cursor, &mut |e| events.rewind(e)));
                            }
                            advance_col(&mut cursor, cfg.cols_per_page);
                            run_trailing_headings = 0;
                            if rewound_to.is_some() {
                                break;
                            }
                            continue;
                        }
                    }
                }

                let y = cursor.used_height + spacing_before;
                // Only an unsplit block takes its margin to the grid. The end
                // of a split one leaves the margin pending, as in 1.x (#2670).
                let snap = snap_to_grid && part_idx == 0 && cfg.baseline_grid > 0.0;
                let foot = edges.keep_foot.then_some(height);
                // The end of a split paragraph owes that space in full.
                let owed = space.carry.filter(|_| can_split && part_idx > 0).unwrap_or(margin_bottom);
                let carry = space.carry.filter(|_| part_idx == 0);
                let close = Close::at(y, total_remain_height, owed, snap, cfg.baseline_grid, carry, foot);
                let block_height = close.height;
                let snapped_flag = if close.snapped { SLICE_FLAG_SNAPPED } else { 0 };

                let mut sflags = SLICE_FLAG_WHOLE | snapped_flag;
                if fit.is_some() {
                    sflags |= SLICE_FLAG_FITTED;
                }
                if is_first {
                    sflags |= SLICE_FLAG_FIRST_IN_COL;
                }
                out.slices_u32.extend_from_slice(&[
                    i as u32,
                    part_idx,
                    cursor.page_index,
                    cursor.col_index,
                    start_line,
                    total_lines,
                    sflags,
                ]);
                out.slices_f64.extend_from_slice(&[y, spacing_before, total_remain_height, block_height]);

                cursor.used_height = y + block_height;
                events.placed(ColumnPart {
                    block: i,
                    lines: (start_line, total_lines),
                    last: true,
                    page: cursor.page_index,
                    column: cursor.col_index,
                    top: y,
                    used: cursor.used_height,
                });
                cursor.pending_spacing = close.pending;
                cursor.exact_spacing = close.exact;
                cursor.balanced += added;
                cursor.blocks_in_col += 1;
                if is_heading {
                    cursor.trailing_headings += 1;
                    run_trailing_headings += 1;
                    cursor.regains_under = regain_grid && !snap_to_grid;
                } else {
                    cursor.trailing_headings = 0;
                    run_trailing_headings = 0;
                    cursor.regains_under = false;
                }
                break;
            }

            // Too few rows of a group on one side of the break: some or
            // all of those above it go on with this one.
            if part_idx == 0
                && !is_first
                && let Some(g) = group
                && let FlowGroupRule::Edges(min) = g.rule
                && let Some(taken) = rows_to_move(g, (i, min), blocks_u32, out, cursor)
            {
                let keep = out.slices_u32.len() / SLICE_U32_STRIDE - taken.rows;
                out.slices_u32.truncate(keep * SLICE_U32_STRIDE);
                out.slices_f64.truncate(keep * SLICE_F64_STRIDE);
                rewound_to = Some(taken.first);
                if taken.headings > 0 && keep_with_next {
                    cursor.trailing_headings = taken.headings;
                    rewound_to = Some(remove_headings(out, cursor, &mut |e| events.rewind(e)));
                }
                advance_col(&mut cursor, cfg.cols_per_page);
                run_trailing_headings = 0;
                break;
            }

            // --- Case 2: Does not fit whole -> try orphan/widow split ---
            let mut split_at: u32 = 0;
            if can_split && !parted && lines_per_avail >= 1 {
                let mut choice = choose_paragraph_split(
                    remain_lines,
                    lines_per_avail,
                    OrphanWidowConfig {
                        avoid_orphans,
                        orphan_min_lines: orphan_min,
                        orphan_penalty,
                        avoid_widows,
                        widow_min_lines: widow_min,
                        widow_penalty,
                        slack_weight,
                    },
                );

                // Under a heading: avoid stranding the heading if a legal split exists.
                if choice.split_at == 0
                    && part_idx == 0
                    && cursor.trailing_headings > 0
                    && cursor.trailing_headings < cursor.blocks_in_col
                {
                    let min_keep =
                        if avoid_widows { widow_min.max(1) } else { 1 }.max(first_opening.map_or(1, |o| o.sink));
                    let min_tail = if avoid_orphans && keep_with_next_rules { orphan_min.max(1) } else { 1 };
                    let mut keep = lines_per_avail.min(remain_lines);
                    while keep >= min_keep && keep < remain_lines && (remain_lines - keep) < min_tail {
                        keep -= 1;
                    }
                    if keep >= min_keep {
                        choice.split_at = keep;
                    }
                }

                // In an empty full-height column or after four short
                // moves, fit as much as possible above the foot (EF-97).
                if choice.split_at == 0 && is_first && !short {
                    let max_fit = lines_per_avail.min(remain_lines.saturating_sub(1));
                    if max_fit >= 1 {
                        choice.split_at = max_fit;
                    }
                }
                // If one more line would strand part of the initial,
                // move the paragraph. On an empty full-height column
                // preserve the forced cut so the caller can report it.
                if first_opening.is_some_and(|o| choice.split_at < o.sink.min(remain_lines))
                    && (!is_first || height < cfg.col_height - FIT_EPS)
                {
                    choice.split_at = 0;
                }
                split_at = choice.split_at;
                // A trial cap may leave a column shorter than a joined
                // opening (a verse pair or a QR code). Only force a row
                // when there is no taller frame left to try.
                while split_at > u32::from(is_first && !short)
                    && events
                        .joins(turn, start_line + split_at)
                        .unwrap_or_else(|| joined.binary_search(&(i, start_line + split_at)).is_ok())
                {
                    split_at -= 1;
                }
            }

            if split_at > 0 && split_at < remain_lines {
                if let Some(count) = events.split(turn, split_at, remain_lines).filter(|n| *n > start_line) {
                    total_lines = count;
                    continue;
                }
                let y = cursor.used_height + spacing_before;
                let part_height = (split_at as f64) * line_height;
                let sflags = if is_first { SLICE_FLAG_FIRST_IN_COL } else { 0 };
                out.slices_u32.extend_from_slice(&[
                    i as u32,
                    part_idx,
                    cursor.page_index,
                    cursor.col_index,
                    start_line,
                    start_line + split_at,
                    sflags,
                ]);
                out.slices_f64.extend_from_slice(&[y, spacing_before, part_height, part_height]);
                events.placed(ColumnPart {
                    block: i,
                    lines: (start_line, start_line + split_at),
                    last: false,
                    page: cursor.page_index,
                    column: cursor.col_index,
                    top: y,
                    used: y + part_height,
                });

                start_line += split_at;
                part_idx += 1;
                advance_col(&mut cursor, cfg.cols_per_page);
                run_trailing_headings = 0;
                continue;
            }

            // --- Case 3: Cannot split -> move to next column (or force in empty col) ---
            if !is_first {
                // Roll back preceding heading run if keepWithNext applies.
                if part_idx == 0
                    && keep_run
                    && cursor.trailing_headings > 0
                    && cursor.trailing_headings < cursor.blocks_in_col
                {
                    if run_trailing_headings < cursor.trailing_headings {
                        need_host_yield = true;
                        break;
                    }
                    let first_block = remove_headings(out, cursor, &mut |e| events.rewind(e));
                    advance_col(&mut cursor, cfg.cols_per_page);
                    run_trailing_headings = 0;
                    rewound_to = Some(first_block);
                    break;
                }
                advance_col(&mut cursor, cfg.cols_per_page);
                run_trailing_headings = 0;
                continue;
            }

            // A reserved frame may have too little room even for one line.
            // A sparse list ends, so deferring cannot loop on a uniform cap.
            if short || height < cfg.col_height - FIT_EPS {
                if short {
                    short_moves += 1;
                }
                advance_col(&mut cursor, cfg.cols_per_page);
                run_trailing_headings = 0;
                continue;
            }

            // A raised letter can consume all the space above the
            // first baseline. In a full-height empty frame use the
            // natural top and flag the forced overflow, as for a box.
            if first_opening.is_some() {
                spacing_before = 0.0;
            }
            let y = cursor.used_height + spacing_before;
            let snap = snap_to_grid && part_idx == 0 && cfg.baseline_grid > 0.0;
            let carry = space.carry.filter(|_| part_idx == 0);
            let close = Close::at(y, total_remain_height, margin_bottom, snap, cfg.baseline_grid, carry, None);
            let block_height = close.height;
            let snapped_flag = if close.snapped { SLICE_FLAG_SNAPPED } else { 0 };
            let sflags = SLICE_FLAG_WHOLE | SLICE_FLAG_FIRST_IN_COL | SLICE_FLAG_FORCE_EMPTY_COL | snapped_flag;
            out.slices_u32.extend_from_slice(&[
                i as u32,
                part_idx,
                cursor.page_index,
                cursor.col_index,
                start_line,
                total_lines,
                sflags,
            ]);
            out.slices_f64.extend_from_slice(&[y, spacing_before, total_remain_height, block_height]);
            cursor.used_height = y + block_height;
            events.placed(ColumnPart {
                block: i,
                lines: (start_line, total_lines),
                last: true,
                page: cursor.page_index,
                column: cursor.col_index,
                top: y,
                used: cursor.used_height,
            });
            cursor.pending_spacing = close.pending;
            cursor.exact_spacing = close.exact;
            cursor.balanced += added;
            cursor.blocks_in_col += 1;
            if is_heading {
                cursor.trailing_headings += 1;
                run_trailing_headings += 1;
                cursor.regains_under = regain_grid && !snap_to_grid;
            } else {
                cursor.trailing_headings = 0;
                run_trailing_headings = 0;
                cursor.regains_under = false;
            }
            break;
        }

        if need_host_yield {
            break;
        }
        if let Some(target) = rewound_to {
            i = target;
            continue;
        }
        i += 1;
    }

    out.blocks_consumed = i as u32;
    out.cursor = cursor;
    (out.slices_u32.len() / SLICE_U32_STRIDE) as u32
}

// ---------------------------------------------------------------------------
// Multi-column balancing height search
// ---------------------------------------------------------------------------

/// Finds the smallest column height (snapped up to `baseline_grid` when > 0)
/// in `[min_height, max_height]` such that all indivisible items with heights
/// `item_heights` pack greedily into at most `num_cols` columns.
pub fn balance_column_height(item_heights: &[f64], num_cols: u32, baseline_grid: f64, max_height: f64) -> f64 {
    if item_heights.is_empty() || num_cols == 0 {
        return 0.0;
    }
    let mut sum = 0.0_f64;
    let mut tallest = 0.0_f64;
    for &h in item_heights {
        if h > 0.0 {
            sum += h;
            if h > tallest {
                tallest = h;
            }
        }
    }
    if num_cols == 1 {
        return if baseline_grid > 0.0 { snap_up(sum, baseline_grid) } else { sum }.min(max_height);
    }

    let fits = |cap: f64| -> bool {
        let mut col = 1_u32;
        let mut used = 0.0_f64;
        for &h in item_heights {
            if h <= 0.0 {
                continue;
            }
            if used > 0.0 && used + h > cap + FIT_EPS {
                col += 1;
                if col > num_cols {
                    return false;
                }
                used = h;
            } else {
                used += h;
            }
        }
        true
    };

    let lo_raw = tallest.max(sum / (num_cols as f64));
    let mut lo = if baseline_grid > 0.0 { snap_up(lo_raw, baseline_grid) } else { lo_raw };
    let hi_bound = if max_height > 0.0 { max_height } else { sum };
    if lo >= hi_bound {
        return hi_bound;
    }
    if fits(lo) {
        return lo;
    }

    if baseline_grid > 0.0 {
        let lo_steps = (lo / baseline_grid).round() as i64;
        let hi_steps = (hi_bound / baseline_grid).ceil() as i64;
        let mut l = lo_steps;
        let mut r = hi_steps.max(lo_steps);
        while l < r {
            let mid = l + (r - l) / 2;
            let h = (mid as f64) * baseline_grid;
            if fits(h) {
                r = mid;
            } else {
                l = mid + 1;
            }
        }
        return ((l as f64) * baseline_grid).min(hi_bound);
    }

    let mut hi = hi_bound;
    for _ in 0..32 {
        let mid = 0.5 * (lo + hi);
        if fits(mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    hi
}

#[cfg(test)]
mod frame_tests {
    use super::*;

    struct Remeasured {
        visits: Vec<(usize, u32, u32, u32)>,
        stop: bool,
    }
    impl ColumnEvents for Remeasured {
        fn rewind(&mut self, _: HeadingRewind) {
            unreachable!()
        }
        fn lines(&mut self, t: ColumnTurn) -> Option<u32> {
            self.visits.push((t.block, t.page, t.column, t.first_line));
            match (t.block, t.first_line) {
                (0, 3) if self.stop => Some(3),
                (0, 3) => Some(10),
                (0, 6) => Some(8),
                _ => None,
            }
        }
    }

    /// Reserves two lines at the foot of the column where line 1 of the
    /// first block lands, and one at the head of every later page.
    #[derive(Default)]
    struct Reserving {
        cited: Option<(u32, u32)>,
        parts: Vec<(usize, (u32, u32), bool, f64)>,
    }
    impl ColumnEvents for Reserving {
        fn room(&mut self, t: ColumnTurn, _: &mut FlowCursor) -> f64 {
            let foot = if self.cited == Some((t.page, t.column)) { 20. } else { 0. };
            50. - foot - if t.page > 0 { 10. } else { 0. }
        }
        fn placed(&mut self, p: ColumnPart) {
            if p.block == 0 && (p.lines.0..p.lines.1).contains(&1) {
                self.cited = Some((p.page, p.column));
            }
            self.parts.push((p.block, p.lines, p.last, p.used));
        }
    }

    #[test]
    fn a_reservation_made_while_placing_binds_only_what_follows() {
        let cfg = FlowRunConfig { col_height: 50., baseline_grid: 10., body_line_height: 10., cols_per_page: 1 };
        let ints = [2, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0, 8, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0];
        let dimensions = [10., 0., 0., 0., 0., 0., 10., 0., 0., 0., 0., 0.];
        let mut out = FlowRunOutput::default();
        let mut events = Reserving::default();
        paginate_by_column(
            FlowBlocks { count: 2, ints: &ints, dimensions: &dimensions },
            FlowPages::uniform(cfg),
            FlowCursor::default(),
            &mut out,
            FlowTrial { limits: FlowLimits::default(), measure: &mut |_, _| None },
            FlowEdges::default(),
            &mut events,
        );
        assert_eq!(events.parts, [(0, (0, 2), true, 20.), (1, (0, 4), false, 40.), (1, (4, 8), true, 40.)]);
    }

    /// The rows of each column for `count` rows of one line each.
    fn columns(count: usize, lines: f64, flags: &[(usize, u32)], groups: &[FlowGroup]) -> Vec<Vec<u32>> {
        let cfg =
            FlowRunConfig { col_height: lines * 10., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut ints = [1, 0, 1, 1, 0, 0].repeat(count);
        for &(row, flag) in flags {
            ints[row * BLOCK_U32_STRIDE + 1] = flag;
        }
        let dimensions = [10., 0., 0., 0., 0., 0.].repeat(count);
        let mut out = FlowRunOutput::default();
        let limits = FlowLimits { groups, ..FlowLimits::default() };
        paginate_with_limits(count, &ints, &dimensions, cfg, FlowCursor::default(), &mut out, limits);
        let mut columns = vec![vec![]];
        let mut at = (0, 0);
        for s in out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0.iter().filter(|s| s[4] < s[5]) {
            if at != (s[2], s[3]) {
                at = (s[2], s[3]);
                columns.push(vec![]);
            }
            columns.last_mut().unwrap().push(s[0]);
        }
        columns
    }

    #[test]
    fn a_group_leaves_two_rows_on_each_side_of_a_break() {
        let pair = |first, end| FlowGroup { first, end, rule: FlowGroupRule::Edges(2) };
        assert_eq!(columns(6, 4., &[], &[]), [vec![0, 1, 2, 3], vec![4, 5]]);
        // Its first row would stand alone at the foot, or its last one at
        // the head of the next column.
        assert_eq!(columns(6, 4., &[], &[pair(3, 6)]), [vec![0, 1, 2], vec![3, 4, 5]]);
        assert_eq!(columns(5, 4., &[], &[pair(0, 5)]), [vec![0, 1, 2], vec![3, 4]]);
        // Under a heading, the heading goes with it.
        let heads = [(2, BLK_FLAG_IS_HEADING), (4, BLK_FLAG_KEEP_WITH_NEXT)];
        assert_eq!(columns(6, 4., &heads, &[pair(3, 6)]), [vec![0, 1], vec![2, 3, 4, 5]]);
    }

    /// Three items of one line and one of two, in a column of `height`:
    /// the y of the items of the first column and the lines of the last, which is not divided.
    fn list(height: f64, gap: f64, marks: [u32; 4]) -> (Vec<f64>, u32) {
        let cfg = FlowRunConfig { col_height: height, baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut ints = [1, 0, 1, 1, 0, 0].repeat(4);
        let dimensions = [10., 0., gap, 0., 0., 0.].repeat(4);
        for (i, mark) in marks.into_iter().enumerate() {
            ints[i * BLOCK_U32_STRIDE + 1] = mark;
        }
        ints[3 * BLOCK_U32_STRIDE] = 2;
        let mut out = FlowRunOutput::default();
        paginate_with_limits(4, &ints, &dimensions, cfg, FlowCursor::default(), &mut out, FlowLimits::default());
        let first = |s: &&[u32; SLICE_U32_STRIDE]| s[3] == 0 && s[2] == 0;
        let slices = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0;
        let count = slices.iter().take_while(first).count();
        let y = out.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0[..count].iter().map(|s| s[0]).collect();
        (y, slices[..count].iter().filter(|s| s[0] == 3).map(|s| s[5] - s[4]).sum())
    }

    #[test]
    fn a_list_gives_its_space_for_one_more_line() {
        // The first block is a paragraph, the second opens the list.
        let opens = BLK_FLAG_LIST | BLK_FLAG_LIST_OPENS;
        let item = BLK_FLAG_LIST;
        // 50 of lines and 12 of gaps: 2 more than there is.
        assert_eq!(list(60., 4., [0; 4]).1, 0);
        // The margin of the list gives first.
        assert_eq!(list(60., 4., [0, opens, item, item]), (vec![0., 12., 26., 40.], 2));
        // Then the gaps between the items, evenly.
        assert_eq!(list(54., 4., [0, opens, item, item]), (vec![0., 10., 22., 34.], 2));
        // Never more than there is, never for lines that cite notes, and
        // a list on the grid keeps its margin.
        assert_eq!(list(49., 4., [0, opens, item, item]).1, 0);
        assert_eq!(list(60., 4., [0, opens, item, item | BLK_FLAG_LIST_GIVES]).1, 0);
        let snapped = opens | BLK_FLAG_SNAP_TOP_TO_GRID;
        assert_eq!(list(60., 4., [0, snapped, item, item]).1, 2);
    }

    #[test]
    fn a_group_asks_for_room_where_it_begins() {
        let room = |need| [FlowGroup { first: 2, end: 6, rule: FlowGroupRule::Room(need) }];
        assert_eq!(columns(6, 4., &[], &room(20.)), [vec![0, 1, 2, 3], vec![4, 5]]);
        assert_eq!(columns(6, 4., &[], &room(30.)), [vec![0, 1], vec![2, 3, 4, 5]]);
    }

    #[test]
    fn a_new_measure_changes_only_the_unplaced_part_of_the_current_block() {
        let cfg = FlowRunConfig { col_height: 30., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let ints = [7, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0, 1, 0, 1, 1, 0, 0];
        let dimensions = [10., 0., 0., 0., 0., 0., 10., 0., 0., 0., 0., 0.];
        let mut out = FlowRunOutput::default();
        for stop in [false, true] {
            let mut events = Remeasured { visits: Vec::new(), stop };
            paginate_by_column(
                FlowBlocks { count: 2, ints: &ints, dimensions: &dimensions },
                FlowPages::uniform(cfg),
                FlowCursor::default(),
                &mut out,
                FlowTrial { limits: FlowLimits::default(), measure: &mut |_, _| None },
                FlowEdges::default(),
                &mut events,
            );
            if stop {
                assert_eq!(out.blocks_consumed, 0);
                assert_eq!(events.visits, [(0, 0, 0, 0), (0, 0, 1, 3)]);
                continue;
            }
            assert_eq!(out.blocks_consumed, 2);
            assert_eq!(events.visits, [(0, 0, 0, 0), (0, 0, 1, 3), (0, 1, 0, 6), (1, 1, 0, 0)]);
            let cuts = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>().0.iter().map(|s| s[4]..s[5]).collect::<Vec<_>>();
            assert_eq!(cuts, [0..3, 3..6, 6..8, 0..1]);
        }
    }

    #[test]
    fn only_a_heading_on_the_same_opener_sheet_inherits_the_visible_top() {
        let cfg = FlowRunConfig { col_height: 120., baseline_grid: 12., body_line_height: 12., cols_per_page: 2 };
        let pages = FlowPages::uniform(cfg);
        let h = BLK_FLAG_IS_HEADING;
        let ints = [1, h, 1, 1, 0, 0, 1, h | BLK_FLAG_SNAP_TO_GRID, 1, 1, 0, 0, 1, h, 1, 1, 0, 0];
        let dimensions = [84., 22.5, 0., 0., 0., 0., 84., 22.5, 0., 0., 0., 0., 84., 22.5, 0., 0., 0., 0.];
        let initial = FlowCursor { used_height: -8., blocks_in_col: 1, trailing_headings: 1, ..FlowCursor::default() };
        let mut out = FlowRunOutput::default();
        paginate_in_band(
            FlowBlocks { count: 3, ints: &ints, dimensions: &dimensions },
            pages,
            initial,
            &mut out,
            FlowTrial { limits: FlowLimits::default(), measure: &mut |_, _| None },
            FlowEdges { heading_start: Some(14.5), ..FlowEdges::default() },
            |_| unreachable!(),
        );
        assert_eq!(out.slices_f64, [14.5, 22.5, 84., 84., 14.5, 14.5, 84., 93.5, 0., 0., 84., 84.]);
        assert_eq!((out.cursor.page_index, out.cursor.col_index), (1, 0));
    }

    #[test]
    fn only_a_real_box_shortens_the_column_for_a_kept_title() {
        struct Above(bool);
        impl ColumnEvents for Above {
            fn headed(&self, _: ColumnTurn) -> bool {
                self.0
            }
            fn room(&mut self, _: ColumnTurn, cursor: &mut FlowCursor) -> f64 {
                // Both a die cut and an object can leave this much space.
                cursor.used_height = 80.;
                100.
            }
        }
        let pages = FlowPages::uniform(FlowRunConfig {
            col_height: 100.,
            baseline_grid: 10.,
            body_line_height: 10.,
            cols_per_page: 1,
        });
        let h = BLK_FLAG_IS_HEADING | BLK_FLAG_KEEP_WITH_NEXT | BLK_FLAG_HAS_NEXT;
        let blocks = FlowBlocks { count: 1, ints: &[1, h, 1, 1, 2, 0], dimensions: &[10., 0., 0., 0., 0., 0.] };
        // A facing page may hold the following lines. If no column is
        // better, the existing four-column limit still guarantees progress.
        for (box_above, facing, page) in [(false, false, 1), (true, true, 1), (true, false, 5)] {
            let mut out = FlowRunOutput::default();
            paginate_by_column(
                blocks,
                pages,
                FlowCursor { page_index: 1, ..FlowCursor::default() },
                &mut out,
                FlowTrial { limits: FlowLimits::default(), measure: &mut |_, _| None },
                FlowEdges { facing, ..FlowEdges::default() },
                &mut Above(box_above),
            );
            assert_eq!(out.blocks_consumed, 1);
            assert_eq!(out.cursor.page_index, page);
            assert_eq!(out.cursor.used_height, 90.);
        }
    }

    #[test]
    fn following_space_can_take_less_than_a_whole_grid_line() {
        let pages = FlowPages::uniform(FlowRunConfig {
            col_height: 100.,
            baseline_grid: 10.,
            body_line_height: 10.,
            cols_per_page: 2,
        });
        let h = BLK_FLAG_IS_HEADING | BLK_FLAG_KEEP_WITH_NEXT | BLK_FLAG_HAS_NEXT;
        let initial = FlowCursor { blocks_in_col: 1, used_height: 65., ..FlowCursor::default() };
        for (following_space, col) in [(0., 0), (5., 0), (5.5, 1)] {
            let mut out = FlowRunOutput::default();
            paginate_in_band(
                FlowBlocks { count: 1, ints: &[1, h, 1, 1, 2, 0], dimensions: &[10., 0., 0., 0., 0., 0.] },
                pages,
                initial,
                &mut out,
                FlowTrial { limits: FlowLimits::default(), measure: &mut |_, _| None },
                FlowEdges { following_space, ..FlowEdges::default() },
                |_| unreachable!(),
            );
            assert_eq!(out.cursor.col_index, col);
            assert_eq!(out.cursor.used_height, if col == 0 { 75. } else { 10. });
        }
    }

    #[test]
    fn observing_a_heading_refund_never_changes_the_packed_slices() {
        let pages = FlowPages::uniform(FlowRunConfig {
            col_height: 100.,
            baseline_grid: 10.,
            body_line_height: 10.,
            cols_per_page: 2,
        });
        let initial = FlowCursor { used_height: 50., blocks_in_col: 1, page_index: 3, ..FlowCursor::default() };
        let title = BLK_FLAG_IS_HEADING | BLK_FLAG_NEXT_IS_HEADING;
        for lookahead in [false, true] {
            let last = BLK_FLAG_KEEP_WITH_NEXT | if lookahead { BLK_FLAG_IS_HEADING | BLK_FLAG_HAS_NEXT } else { 0 };
            let ints = [1, title, 1, 1, 0, 0, 1, title, 1, 1, 0, 0, 1, last, 1, 1, 2, 0];
            let dimensions = [
                10.,
                7.,
                2.,
                0.,
                0.,
                0.,
                10.,
                3.,
                0.,
                0.,
                0.,
                0.,
                if lookahead { 10. } else { 30. },
                0.,
                0.,
                0.,
                0.,
                0.,
            ];
            let mut plain = FlowRunOutput::default();
            let mut traced = FlowRunOutput::default();
            let mut refunds = Vec::new();
            paginate_flow_run(3, &ints, &dimensions, pages.first, initial, &mut plain);
            paginate_observed(
                FlowBlocks { count: 3, ints: &ints, dimensions: &dimensions },
                pages,
                initial,
                &mut traced,
                FlowTrial { limits: FlowLimits::default(), measure: &mut |_, _| None },
                |e| refunds.push(e),
            );
            assert_eq!(refunds, [HeadingRewind { page: 3, column: 0, spacing: 10. }]);
            assert_eq!(traced.slices_u32, plain.slices_u32);
            assert_eq!(traced.slices_f64, plain.slices_f64);
            assert_eq!(traced.cursor, plain.cursor);
            assert_eq!((traced.blocks_consumed, traced.cursor.col_index), (3, 1));
            assert_eq!(traced.slices_f64[1], 0.);
        }
    }

    #[test]
    fn only_a_valid_local_fit_replaces_the_natural_measure() {
        let pages = FlowPages::uniform(FlowRunConfig {
            col_height: 100.,
            baseline_grid: 10.,
            body_line_height: 10.,
            cols_per_page: 2,
        });
        let initial = FlowCursor { used_height: 20., pending_spacing: 7., blocks_in_col: 1, ..FlowCursor::default() };
        let frames = [FlowFrame { page: 0, column: 0, height: 70. }];
        let flags = BLK_FLAG_TRY_FIT | BLK_FLAG_SNAP_TO_GRID | BLK_FLAG_COLLAPSE_TOP_MARGIN;
        let blocks = [1, flags, 1, 1, 0, 0];
        let dimensions = [84., 10., 0., 0., 0., 0.];
        for candidate in [None, Some(-1.), Some(f64::NAN), Some(f64::INFINITY), Some(41.), Some(37.)] {
            let mut out = FlowRunOutput::default();
            let mut calls = 0;
            paginate_with_fitting(
                1,
                &blocks,
                &dimensions,
                pages,
                initial,
                &mut out,
                FlowTrial {
                    limits: FlowLimits { frames: &frames, ..Default::default() },
                    measure: &mut |i, room| {
                        assert_eq!((i, room), (0, 40.));
                        calls += 1;
                        candidate
                    },
                },
            );
            assert_eq!(calls, 1);
            assert_eq!(out.slices_u32.len(), SLICE_U32_STRIDE);
            let accepted = candidate == Some(37.);
            assert_eq!(out.slices_u32[6] & SLICE_FLAG_FITTED != 0, accepted);
            assert_eq!(out.slices_u32[3], u32::from(!accepted));
            if accepted {
                assert_eq!(out.slices_f64, [30., 10., 37., 40.]);
            } else {
                assert_eq!(out.slices_f64, [0., 0., 84., 90.]);
            }
        }
    }

    #[test]
    fn one_opening_frame_then_ordinary_columns_preserve_all_lines() {
        let following = FlowRunConfig { col_height: 40., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        for first in 1..=9u32 {
            for n in 1..=36u32 {
                let pages = FlowPages {
                    first: FlowRunConfig { cols_per_page: 1, col_height: f64::from(first) * 10., ..following },
                    following,
                };
                let start = FlowCursor { page_index: 7, ..FlowCursor::default() };
                paginate_across_pages(
                    1,
                    &[n, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0],
                    &[10., 0., 0., 0., 0., 0.],
                    pages,
                    start,
                    &mut out,
                    FlowLimits::default(),
                );
                assert_eq!(out.blocks_consumed, 1);
                let mut next = 0;
                let (slices, tail) = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>();
                assert!(tail.is_empty());
                for slice in slices {
                    let page = slice[2];
                    let column = slice[3];
                    assert_eq!(slice[4], next);
                    next = slice[5];
                    assert!(next > slice[4]);
                    if page == 7 {
                        assert_eq!(column, 0);
                        assert_eq!(next, first.min(n));
                    } else {
                        assert!(column < 2);
                        assert!(next - slice[4] <= 4);
                        assert_eq!(slice[4], first + (page - 8) * 8 + column * 4);
                    }
                }
                assert_eq!(next, n);
            }
        }
    }

    #[test]
    fn opening_space_belongs_to_the_first_piece_only() {
        let cfg = FlowRunConfig { col_height: 80., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        for n in 1..=35 {
            for sink in 1..=4 {
                for rise in [0., 0.1, 0.6, 9.9, 20.25, 30.] {
                    for rows in 0..=8 {
                        let height = f64::from(rows) * 10.;
                        let frame = FlowFrame { page: 0, column: 0, height };
                        let cap = FlowOpening { block: 0, sink, rise, reserve: sink };
                        paginate_with_limits(
                            1,
                            &[n, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0],
                            &[10., 0., 0., 0., 0., 0.],
                            cfg,
                            FlowCursor::default(),
                            &mut out,
                            FlowLimits { frames: &[frame], openings: &[cap], ..Default::default() },
                        );
                        assert_eq!(out.blocks_consumed, 1);
                        let mut line = 0;
                        let gap = ((rise - 0.5) / 10.).ceil() * 10.;
                        for (s, d) in out
                            .slices_u32
                            .as_chunks::<SLICE_U32_STRIDE>()
                            .0
                            .iter()
                            .zip(out.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0)
                        {
                            assert_eq!(s[4], line);
                            assert!(s[5] > line);
                            assert_eq!(d[0], if line == 0 { gap } else { 0. });
                            if line == 0 {
                                assert!(s[5] >= sink.min(n));
                                assert!(d[3] >= 10. * f64::from(sink));
                            }
                            let available = if (s[2], s[3]) == (0, 0) { height } else { 80. };
                            assert!(d[0] + d[3] <= available);
                            line = s[5];
                        }
                        assert_eq!(line, n);
                    }
                }
            }
        }
    }

    #[test]
    fn move_an_opening_together_or_force_a_real_cut_in_a_short_full_column() {
        let cfg = FlowRunConfig { col_height: 40., baseline_grid: 10., body_line_height: 10., cols_per_page: 1 };
        let mut out = FlowRunOutput::default();
        for sink in [3, 5] {
            let opening = FlowOpening { block: 1, rise: 0., sink, reserve: sink };
            paginate_with_limits(
                2,
                &[2, 0, 1, 1, 0, 0, 8, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0],
                &[10., 0., 0., 0., 0., 0., 10., 0., 0., 0., 0., 0.],
                cfg,
                FlowCursor::default(),
                &mut out,
                FlowLimits { openings: &[opening], ..Default::default() },
            );
            let (s, rest) = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>();
            assert!(rest.is_empty());
            assert_eq!(s.len(), 3);
            assert_eq!(&s[1][2..6], &[1, 0, 0, 4]);
            assert_eq!(&s[2][2..6], &[2, 0, 4, 8]);
        }
    }

    #[test]
    fn a_short_trial_column_cannot_cut_through_a_joined_opening() {
        let cfg = FlowRunConfig { col_height: 80., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        let rows = [9, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0];
        let measures = [10., 0., 0., 0., 0., 10.];
        let joined = [(0, 1), (0, 2), (0, 3), (0, 4), (0, 5)];
        for (height, first, column) in [(40., 8, 1), (60., 6, 0), (80., 8, 0)] {
            let frame = FlowFrame { page: 0, column: 0, height };
            paginate_with_limits(
                1,
                &rows,
                &measures,
                cfg,
                FlowCursor::default(),
                &mut out,
                FlowLimits { frames: &[frame], joined: &joined, ..Default::default() },
            );
            assert_eq!(&out.slices_u32[2..6], &[0, column, 0, first]);
        }
    }

    #[test]
    fn protected_lines_can_leave_four_empty_short_columns() {
        let cfg = FlowRunConfig { col_height: 460., baseline_grid: 12., body_line_height: 12., cols_per_page: 5 };
        let mut out = FlowRunOutput::default();
        let flags = BLK_FLAG_CAN_SPLIT | BLK_FLAG_AVOID_WIDOWS | BLK_FLAG_AVOID_ORPHANS;
        for height in [16., 28.] {
            let limits = (0..5).map(|column| FlowFrame { page: 0, column, height }).collect::<Vec<_>>();
            for (blocks_in_col, expected) in [(0, [0, 4, 0, (height / 12.) as u32]), (1, [1, 0, 0, 3])] {
                paginate_in_frames(
                    1,
                    &[3, flags, 2, 2, 0, 0],
                    &[12., 0., 0., 1000., 1000., 10.],
                    cfg,
                    FlowCursor { blocks_in_col, ..FlowCursor::default() },
                    &mut out,
                    &limits,
                );
                let (s, rest) = out.slices_u32.as_chunks::<SLICE_U32_STRIDE>();
                assert!(rest.is_empty());
                assert_eq!(&s[0][2..6], &expected);
                assert_eq!(s.last().unwrap()[5], 3);
                assert_eq!(s.len(), if blocks_in_col == 0 { 2 } else { 1 });
                assert_eq!(s[0][6] & SLICE_FLAG_FORCE_EMPTY_COL, 0);
            }
        }
    }

    #[test]
    fn a_full_frame_or_one_grid_line_of_reservation_still_uses_the_emergency_cut() {
        let flags = BLK_FLAG_CAN_SPLIT | BLK_FLAG_AVOID_WIDOWS | BLK_FLAG_AVOID_ORPHANS;
        let mut out = FlowRunOutput::default();
        for (height, expected) in [(24., [0, 0, 0, 2]), (12., [0, 0, 0, 1]), (11., [0, 1, 0, 2])] {
            paginate_in_frames(
                1,
                &[3, flags, 2, 2, 0, 0],
                &[12., 0., 0., 1000., 1000., 10.],
                FlowRunConfig { col_height: 24., baseline_grid: 12., body_line_height: 12., cols_per_page: 2 },
                FlowCursor::default(),
                &mut out,
                &[FlowFrame { page: 0, column: 0, height }],
            );
            assert_eq!(&out.slices_u32[2..6], &expected);
            assert_eq!(out.slices_u32.len(), 2 * SLICE_U32_STRIDE);
        }
    }

    #[test]
    fn sparse_limits_never_lose_or_duplicate_lines() {
        let cfg = FlowRunConfig { col_height: 80., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        for n in 1..=35 {
            for a in 0..=8 {
                for b in 0..=8 {
                    let limits = [
                        FlowFrame { page: 0, column: 0, height: f64::from(a) * 10. },
                        FlowFrame { page: 0, column: 1, height: f64::from(b) * 10. },
                        FlowFrame { page: 1, column: 0, height: 0. },
                    ];
                    paginate_in_frames(
                        1,
                        &[n, BLK_FLAG_CAN_SPLIT, 1, 1, 0, 0],
                        &[10., 0., 0., 0., 0., 0.],
                        cfg,
                        FlowCursor::default(),
                        &mut out,
                        &limits,
                    );
                    assert_eq!(out.blocks_consumed, 1);
                    let mut line = 0;
                    for (s, d) in out
                        .slices_u32
                        .as_chunks::<SLICE_U32_STRIDE>()
                        .0
                        .iter()
                        .zip(out.slices_f64.as_chunks::<SLICE_F64_STRIDE>().0.iter())
                    {
                        assert_eq!(s[4], line);
                        assert!(s[5] > line);
                        line = s[5];
                        let max = limits
                            .iter()
                            .find(|f| f.page == s[2] && f.column == s[3])
                            .map_or(cfg.col_height, |f| f.height);
                        assert!(d[0] + d[3] <= max);
                        assert_eq!(s[6] & SLICE_FLAG_FORCE_EMPTY_COL, 0);
                    }
                    assert_eq!(line, n);
                }
            }
        }
    }

    #[test]
    fn unbreakable_block_skips_insufficient_reservations_then_uses_ordinary_policy() {
        let cfg = FlowRunConfig { col_height: 80., baseline_grid: 10., body_line_height: 10., cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        for height in [60., 90.] {
            let limits = [FlowFrame { page: 0, column: 0, height: 0. }, FlowFrame { page: 0, column: 1, height: 50. }];
            paginate_in_frames(
                1,
                &[1, 0, 1, 1, 0, 0],
                &[height, 0., 0., 0., 0., 0.],
                cfg,
                FlowCursor::default(),
                &mut out,
                &limits,
            );
            assert_eq!(out.slices_u32.len(), SLICE_U32_STRIDE);
            assert_eq!(&out.slices_u32[2..6], &[1, 0, 0, 1]);
            assert_eq!(out.slices_u32[6] & SLICE_FLAG_FORCE_EMPTY_COL != 0, height > cfg.col_height);
        }
    }
}
