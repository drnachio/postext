//! Core layout, pagination, pass-finish geometry, and compact VDT codec over
//! the WASM C ABI (#2408).

use std::cell::UnsafeCell;

use postext_layout::{
    BLOCK_F64_STRIDE, BLOCK_U32_STRIDE, FlowCursor, FlowRunConfig, FlowRunOutput, OrphanWidowConfig,
    balance_column_height, choose_paragraph_split, orient_mirrored_orders, paginate_flow_run, vdt_delta_decode_i32,
    vdt_delta_encode_i32, vdt_fnv1a64, vdt_verify_frame,
};

struct LayoutState {
    // Flow pagination staging & output
    flow_blocks_u32: Vec<u32>,
    flow_blocks_f64: Vec<f64>,
    flow_out: FlowRunOutput,
    flow_cursor_out_u32: [u32; 5],
    flow_cursor_out_f64: [f64; 2],

    // Column balancing staging
    balance_f64: Vec<f64>,

    // Mirrored order orientation staging & output
    orient_seg_counts: Vec<u32>,
    orient_in_offsets: Vec<u32>,
    orient_in_lens: Vec<u32>,
    orient_in_data: Vec<u32>,
    orient_out_status: Vec<u32>,
    orient_out_offsets: Vec<u32>,
    orient_out_lens: Vec<u32>,
    orient_out_data: Vec<u32>,

    // Compact VDT codec staging & output
    vdt_bytes_in: Vec<u8>,
    vdt_bytes_out: Vec<u8>,
    vdt_i32_in: Vec<i32>,
    vdt_i32_out: Vec<i32>,
    vdt_last_hash: u64,
}

impl LayoutState {
    fn new() -> Self {
        Self {
            flow_blocks_u32: Vec::new(),
            flow_blocks_f64: Vec::new(),
            flow_out: FlowRunOutput::default(),
            flow_cursor_out_u32: [0; 5],
            flow_cursor_out_f64: [0.0; 2],
            balance_f64: Vec::new(),
            orient_seg_counts: Vec::new(),
            orient_in_offsets: Vec::new(),
            orient_in_lens: Vec::new(),
            orient_in_data: Vec::new(),
            orient_out_status: Vec::new(),
            orient_out_offsets: Vec::new(),
            orient_out_lens: Vec::new(),
            orient_out_data: Vec::new(),
            vdt_bytes_in: Vec::new(),
            vdt_bytes_out: Vec::new(),
            vdt_i32_in: Vec::new(),
            vdt_i32_out: Vec::new(),
            vdt_last_hash: 0,
        }
    }
}

thread_local! {
    static LAYOUT_STATE: UnsafeCell<Option<LayoutState>> = const { UnsafeCell::new(None) };
}

fn with_layout<R>(f: impl FnOnce(&mut LayoutState) -> R) -> R {
    LAYOUT_STATE.with(|cell| {
        // SAFETY: WASM calls are single-threaded and non-reentrant.
        let slot = unsafe { &mut *cell.get() };
        let state = slot.get_or_insert_with(LayoutState::new);
        f(state)
    })
}

// ---------------------------------------------------------------------------
// A footnote arrives as already measured rows in the host's column.

#[unsafe(no_mangle)]
pub extern "C" fn layout_note_rows(available: f64, keep: f64, before: f64, leading: f64, remaining: usize) -> usize {
    postext_layout::paginate::note_rows(available, keep, before, leading, remaining)
}

// Single-block orphan/widow split
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn layout_choose_split(
    total_lines: u32,
    space_remaining: u32,
    flags: u32,
    orphan_min: u32,
    orphan_penalty: f64,
    widow_min: u32,
    widow_penalty: f64,
    slack_weight: f64,
) -> u32 {
    let choice = choose_paragraph_split(
        total_lines,
        space_remaining,
        OrphanWidowConfig {
            avoid_orphans: (flags & 1) != 0,
            orphan_min_lines: orphan_min,
            orphan_penalty,
            avoid_widows: (flags & 2) != 0,
            widow_min_lines: widow_min,
            widow_penalty,
            slack_weight,
        },
    );
    choice.split_at
}

// ---------------------------------------------------------------------------
// Batch contiguous flow pagination
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_blocks_u32_buf(block_count: usize) -> *mut u32 {
    with_layout(|s| {
        let need = block_count.saturating_mul(BLOCK_U32_STRIDE);
        if s.flow_blocks_u32.len() < need {
            s.flow_blocks_u32.resize(need, 0);
        }
        s.flow_blocks_u32.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_blocks_f64_buf(block_count: usize) -> *mut f64 {
    with_layout(|s| {
        let need = block_count.saturating_mul(BLOCK_F64_STRIDE);
        if s.flow_blocks_f64.len() < need {
            s.flow_blocks_f64.resize(need, 0.0);
        }
        s.flow_blocks_f64.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub extern "C" fn layout_paginate_flow(
    block_count: usize,
    col_height: f64,
    baseline_grid: f64,
    body_line_height: f64,
    cols_per_page: u32,
    page_index: u32,
    col_index: u32,
    used_height: f64,
    pending_spacing: f64,
    blocks_in_col: u32,
    trailing_headings: u32,
    regains_under: u32,
) -> u32 {
    with_layout(|s| {
        let cfg = FlowRunConfig { col_height, baseline_grid, body_line_height, cols_per_page };
        let initial = FlowCursor {
            page_index,
            col_index,
            used_height,
            pending_spacing,
            blocks_in_col,
            trailing_headings,
            regains_under: regains_under != 0,
            ..FlowCursor::default()
        };
        let slices =
            paginate_flow_run(block_count, &s.flow_blocks_u32, &s.flow_blocks_f64, cfg, initial, &mut s.flow_out);
        let c = s.flow_out.cursor;
        s.flow_cursor_out_u32 =
            [c.page_index, c.col_index, c.blocks_in_col, c.trailing_headings, u32::from(c.regains_under)];
        s.flow_cursor_out_f64 = [c.used_height, c.pending_spacing];
        slices
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_blocks_consumed() -> u32 {
    with_layout(|s| s.flow_out.blocks_consumed)
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_slices_u32_ptr() -> *const u32 {
    with_layout(|s| s.flow_out.slices_u32.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_slices_f64_ptr() -> *const f64 {
    with_layout(|s| s.flow_out.slices_f64.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_cursor_u32_ptr() -> *const u32 {
    with_layout(|s| s.flow_cursor_out_u32.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_flow_cursor_f64_ptr() -> *const f64 {
    with_layout(|s| s.flow_cursor_out_f64.as_ptr())
}

// ---------------------------------------------------------------------------
// Column balancing height search
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn layout_balance_buf(count: usize) -> *mut f64 {
    with_layout(|s| {
        if s.balance_f64.len() < count {
            s.balance_f64.resize(count, 0.0);
        }
        s.balance_f64.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_balance_height(count: usize, num_cols: u32, baseline_grid: f64, max_height: f64) -> f64 {
    with_layout(|s| {
        let n = count.min(s.balance_f64.len());
        balance_column_height(&s.balance_f64[..n], num_cols, baseline_grid, max_height)
    })
}

// ---------------------------------------------------------------------------
// Batch RTL / mirrored line-order orientation
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_counts_buf(line_count: usize) -> *mut u32 {
    with_layout(|s| {
        if s.orient_seg_counts.len() < line_count {
            s.orient_seg_counts.resize(line_count, 0);
        }
        s.orient_seg_counts.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_in_offsets_buf(line_count: usize) -> *mut u32 {
    with_layout(|s| {
        if s.orient_in_offsets.len() < line_count {
            s.orient_in_offsets.resize(line_count, 0);
        }
        s.orient_in_offsets.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_in_lens_buf(line_count: usize) -> *mut u32 {
    with_layout(|s| {
        if s.orient_in_lens.len() < line_count {
            s.orient_in_lens.resize(line_count, 0);
        }
        s.orient_in_lens.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_in_data_buf(total_in: usize) -> *mut u32 {
    with_layout(|s| {
        if s.orient_in_data.len() < total_in {
            s.orient_in_data.resize(total_in, 0);
        }
        s.orient_in_data.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_mirrored(line_count: usize) -> u32 {
    with_layout(|s| {
        let n = line_count.min(s.orient_seg_counts.len()).min(s.orient_in_offsets.len()).min(s.orient_in_lens.len());
        orient_mirrored_orders(
            &s.orient_seg_counts[..n],
            &s.orient_in_offsets[..n],
            &s.orient_in_lens[..n],
            &s.orient_in_data,
            &mut s.orient_out_status,
            &mut s.orient_out_offsets,
            &mut s.orient_out_lens,
            &mut s.orient_out_data,
        ) as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_out_status_ptr() -> *const u32 {
    with_layout(|s| s.orient_out_status.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_out_offsets_ptr() -> *const u32 {
    with_layout(|s| s.orient_out_offsets.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_out_lens_ptr() -> *const u32 {
    with_layout(|s| s.orient_out_lens.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_orient_out_data_ptr() -> *const u32 {
    with_layout(|s| s.orient_out_data.as_ptr())
}

// ---------------------------------------------------------------------------
// Compact VDT frame hashing, verification, and delta-varint codec
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_bytes_buf(byte_len: usize) -> *mut u8 {
    with_layout(|s| {
        if s.vdt_bytes_in.len() < byte_len {
            s.vdt_bytes_in.resize(byte_len, 0);
        }
        s.vdt_bytes_in.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_hash64(offset: usize, len: usize) -> u32 {
    with_layout(|s| {
        let end = offset.saturating_add(len).min(s.vdt_bytes_in.len());
        let slice = if offset <= end { &s.vdt_bytes_in[offset..end] } else { &[] };
        s.vdt_last_hash = vdt_fnv1a64(slice);
        s.vdt_last_hash as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_hash64_hi() -> u32 {
    with_layout(|s| (s.vdt_last_hash >> 32) as u32)
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_verify_frame(byte_len: usize) -> u32 {
    with_layout(|s| {
        let n = byte_len.min(s.vdt_bytes_in.len());
        u32::from(vdt_verify_frame(&s.vdt_bytes_in[..n]))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_i32_buf(count: usize) -> *mut i32 {
    with_layout(|s| {
        if s.vdt_i32_in.len() < count {
            s.vdt_i32_in.resize(count, 0);
        }
        s.vdt_i32_in.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_delta_encode(count: usize) -> u32 {
    with_layout(|s| {
        let n = count.min(s.vdt_i32_in.len());
        vdt_delta_encode_i32(&s.vdt_i32_in[..n], &mut s.vdt_bytes_out);
        s.vdt_bytes_out.len() as u32
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_delta_decode(byte_len: usize, count: usize) -> u32 {
    with_layout(|s| {
        let n = byte_len.min(s.vdt_bytes_in.len());
        u32::from(vdt_delta_decode_i32(&s.vdt_bytes_in[..n], count, &mut s.vdt_i32_out))
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_out_bytes_ptr() -> *const u8 {
    with_layout(|s| s.vdt_bytes_out.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn layout_vdt_out_i32_ptr() -> *const i32 {
    with_layout(|s| s.vdt_i32_out.as_ptr())
}
