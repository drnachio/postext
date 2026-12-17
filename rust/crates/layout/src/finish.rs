//! Hot `passFinish` geometry and frame-orientation kernels (#2408).
//!
//! Batch-orients RTL/mirrored line segment orders (`mirrorFrame.ts`),
//! repositions line `y` and `baseline` coordinates (`resetLinePositions` /
//! `shiftLinesDown`), and computes block source-range extents in flat buffers.

/// Batch-computes mirrored line segment orders for `line_count` lines.
///
/// Matches `mirroredLineOrder(order, n)` in `mirrorFrame.ts` 100%:
/// - If `seg_counts[i] < 2`: output length is `0` (leave `order` undefined).
/// - If `in_lens[i] == 0` (visual order is logical `0..n-1`): outputs reversed
///   `[n-1, n-2, ..., 0]` of length `n`.
/// - If `in_lens[i] > 0`: checks whether reversing `in_data[off..off+len]`
///   yields the identity `0..len-1`; if so, outputs length `0` (clear `order`
///   to `undefined`), otherwise writes the reversed slice.
///
/// Output `out_status[i]`:
/// - `0`: no change needed (`n < 2` and no existing order to clear).
/// - `1`: clear `line.order` to `undefined` (reversed order is identity).
/// - `2`: set `line.order` to `out_data[out_offsets[i]..out_offsets[i]+out_lens[i]]`.
#[allow(clippy::too_many_arguments)]
pub fn orient_mirrored_orders(
    seg_counts: &[u32],
    in_offsets: &[u32],
    in_lens: &[u32],
    in_data: &[u32],
    out_status: &mut Vec<u32>,
    out_offsets: &mut Vec<u32>,
    out_lens: &mut Vec<u32>,
    out_data: &mut Vec<u32>,
) -> usize {
    let n_lines = seg_counts.len();
    out_status.clear();
    out_offsets.clear();
    out_lens.clear();
    out_data.clear();
    out_status.reserve(n_lines);
    out_offsets.reserve(n_lines);
    out_lens.reserve(n_lines);

    for i in 0..n_lines {
        let segs = seg_counts[i];
        let in_len = in_lens[i] as usize;
        if segs < 2 {
            out_status.push(0);
            out_offsets.push(0);
            out_lens.push(0);
            continue;
        }
        if in_len == 0 {
            let off = out_data.len() as u32;
            for k in 0..segs {
                out_data.push(segs - 1 - k);
            }
            out_status.push(2);
            out_offsets.push(off);
            out_lens.push(segs);
            continue;
        }

        let in_off = in_offsets[i] as usize;
        if in_off + in_len > in_data.len() {
            out_status.push(0);
            out_offsets.push(0);
            out_lens.push(0);
            continue;
        }
        let slice = &in_data[in_off..in_off + in_len];
        let mut is_identity = true;
        for k in 0..in_len {
            if slice[in_len - 1 - k] != k as u32 {
                is_identity = false;
                break;
            }
        }
        if is_identity {
            out_status.push(1);
            out_offsets.push(0);
            out_lens.push(0);
        } else {
            let off = out_data.len() as u32;
            for k in 0..in_len {
                out_data.push(slice[in_len - 1 - k]);
            }
            out_status.push(2);
            out_offsets.push(off);
            out_lens.push(in_len as u32);
        }
    }

    out_data.len()
}

/// Batch-computes repositioned `y` and `baseline` coordinates for a block's
/// lines, matching `resetLinePositions` + `shiftLinesDown` in `placement.ts`.
pub fn reposition_lines_f64(
    in_y: &[f64],
    in_baseline: &[f64],
    line_height: f64,
    vertical: bool,
    shift_y: f64,
    out_y: &mut [f64],
    out_baseline: &mut [f64],
) {
    let n = in_y.len().min(in_baseline.len()).min(out_y.len()).min(out_baseline.len());
    let default_base = line_height * 0.8;
    for i in 0..n {
        let base_y = (i as f64) * line_height;
        out_y[i] = base_y + shift_y;
        out_baseline[i] =
            if vertical { base_y + (in_baseline[i] - in_y[i]) + shift_y } else { base_y + default_base + shift_y };
    }
}

/// Batch-computes block `(sourceStart, sourceEnd)` extents from per-line source
/// ranges.
pub fn compute_block_source_ranges(
    line_starts: &[u32],
    line_ends: &[u32],
    block_line_offsets: &[u32],
    block_line_counts: &[u32],
    out_starts: &mut [u32],
    out_ends: &mut [u32],
) {
    let n_blocks = block_line_offsets.len().min(block_line_counts.len()).min(out_starts.len()).min(out_ends.len());
    for b in 0..n_blocks {
        let off = block_line_offsets[b] as usize;
        let count = block_line_counts[b] as usize;
        if count == 0 || off + count > line_starts.len() || off + count > line_ends.len() {
            out_starts[b] = 0;
            out_ends[b] = 0;
            continue;
        }
        out_starts[b] = line_starts[off];
        out_ends[b] = line_ends[off + count - 1];
    }
}
