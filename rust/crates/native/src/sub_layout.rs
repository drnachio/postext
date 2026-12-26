//! Core layout, pagination, pass-finish geometry, and compact VDT codec
//! (`layout_*`) over [`NativeEngine`].

use postext_layout::{
    BLOCK_F64_STRIDE, BLOCK_U32_STRIDE, FlowCursor, FlowRunConfig, OrphanWidowConfig, balance_column_height,
    choose_paragraph_split, orient_mirrored_orders, paginate_flow_run, vdt_delta_decode_i32, vdt_delta_encode_i32,
    vdt_fnv1a64, vdt_verify_frame,
};

use crate::engine::NativeEngine;

impl NativeEngine {
    pub fn layout_note_rows(&self, available: f64, keep: f64, before: f64, leading: f64, remaining: usize) -> u32 {
        postext_layout::paginate::note_rows(available, keep, before, leading, remaining) as u32
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout_choose_split(
        &self,
        total_lines: u32,
        space_remaining: u32,
        flags: u32,
        orphan_min: u32,
        orphan_penalty: f64,
        widow_min: u32,
        widow_penalty: f64,
        slack_weight: f64,
    ) -> u32 {
        choose_paragraph_split(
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
        )
        .split_at
    }

    pub fn layout_flow_blocks_u32_buf(&mut self, block_count: usize) -> u32 {
        self.layout.flow_blocks_u32.ensure(&mut self.heap, block_count.saturating_mul(BLOCK_U32_STRIDE) * 4)
    }

    pub fn layout_flow_blocks_f64_buf(&mut self, block_count: usize) -> u32 {
        self.layout.flow_blocks_f64.ensure(&mut self.heap, block_count.saturating_mul(BLOCK_F64_STRIDE) * 8)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn layout_paginate_flow(
        &mut self,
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
        let slices = {
            let blocks_u32 = self.layout.flow_blocks_u32.as_slice::<u32>(&self.heap);
            let blocks_f64 = self.layout.flow_blocks_f64.as_slice::<f64>(&self.heap);
            paginate_flow_run(block_count, blocks_u32, blocks_f64, cfg, initial, &mut self.layout.flow_out)
        };
        let c = self.layout.flow_out.cursor;
        let cu = [c.page_index, c.col_index, c.blocks_in_col, c.trailing_headings, u32::from(c.regains_under)];
        let cf = [c.used_height, c.pending_spacing];
        self.heap.write_at(self.layout.flow_cursor_u32_off, &cu);
        self.heap.write_at(self.layout.flow_cursor_f64_off, &cf);
        self.layout.flow_slices_u32.write_slice(&mut self.heap, &self.layout.flow_out.slices_u32);
        self.layout.flow_slices_f64.write_slice(&mut self.heap, &self.layout.flow_out.slices_f64);
        slices
    }

    pub fn layout_flow_blocks_consumed(&self) -> u32 {
        self.layout.flow_out.blocks_consumed
    }

    pub fn layout_flow_slices_u32_ptr(&self) -> u32 {
        self.layout.flow_slices_u32.offset
    }

    pub fn layout_flow_slices_f64_ptr(&self) -> u32 {
        self.layout.flow_slices_f64.offset
    }

    pub fn layout_flow_cursor_u32_ptr(&self) -> u32 {
        self.layout.flow_cursor_u32_off
    }

    pub fn layout_flow_cursor_f64_ptr(&self) -> u32 {
        self.layout.flow_cursor_f64_off
    }

    pub fn layout_balance_buf(&mut self, count: usize) -> u32 {
        self.layout.balance_f64.ensure(&mut self.heap, count * 8)
    }

    pub fn layout_balance_height(&self, count: usize, num_cols: u32, baseline_grid: f64, max_height: f64) -> f64 {
        let buf = self.layout.balance_f64.as_slice::<f64>(&self.heap);
        let n = count.min(buf.len());
        balance_column_height(&buf[..n], num_cols, baseline_grid, max_height)
    }

    pub fn layout_orient_counts_buf(&mut self, line_count: usize) -> u32 {
        self.layout.orient_seg_counts.ensure(&mut self.heap, line_count * 4)
    }

    pub fn layout_orient_in_offsets_buf(&mut self, line_count: usize) -> u32 {
        self.layout.orient_in_offsets.ensure(&mut self.heap, line_count * 4)
    }

    pub fn layout_orient_in_lens_buf(&mut self, line_count: usize) -> u32 {
        self.layout.orient_in_lens.ensure(&mut self.heap, line_count * 4)
    }

    pub fn layout_orient_in_data_buf(&mut self, total_in: usize) -> u32 {
        self.layout.orient_in_data.ensure(&mut self.heap, total_in * 4)
    }

    pub fn layout_orient_mirrored(&mut self, line_count: usize) -> u32 {
        let out_count = {
            let counts = self.layout.orient_seg_counts.as_slice::<u32>(&self.heap);
            let offsets = self.layout.orient_in_offsets.as_slice::<u32>(&self.heap);
            let lens = self.layout.orient_in_lens.as_slice::<u32>(&self.heap);
            let data = self.layout.orient_in_data.as_slice::<u32>(&self.heap);
            let n = line_count.min(counts.len()).min(offsets.len()).min(lens.len());
            orient_mirrored_orders(
                &counts[..n],
                &offsets[..n],
                &lens[..n],
                data,
                &mut self.layout.orient_status_vec,
                &mut self.layout.orient_offsets_vec,
                &mut self.layout.orient_lens_vec,
                &mut self.layout.orient_data_vec,
            ) as u32
        };
        self.layout.orient_out_status.write_slice(&mut self.heap, &self.layout.orient_status_vec);
        self.layout.orient_out_offsets.write_slice(&mut self.heap, &self.layout.orient_offsets_vec);
        self.layout.orient_out_lens.write_slice(&mut self.heap, &self.layout.orient_lens_vec);
        self.layout.orient_out_data.write_slice(&mut self.heap, &self.layout.orient_data_vec);
        out_count
    }

    pub fn layout_orient_out_status_ptr(&self) -> u32 {
        self.layout.orient_out_status.offset
    }

    pub fn layout_orient_out_offsets_ptr(&self) -> u32 {
        self.layout.orient_out_offsets.offset
    }

    pub fn layout_orient_out_lens_ptr(&self) -> u32 {
        self.layout.orient_out_lens.offset
    }

    pub fn layout_orient_out_data_ptr(&self) -> u32 {
        self.layout.orient_out_data.offset
    }

    pub fn layout_vdt_bytes_buf(&mut self, byte_len: usize) -> u32 {
        self.layout.vdt_bytes_in.ensure(&mut self.heap, byte_len)
    }

    pub fn layout_vdt_hash64(&mut self, offset: usize, len: usize) -> u32 {
        let bytes = self.layout.vdt_bytes_in.as_slice::<u8>(&self.heap);
        let end = offset.saturating_add(len).min(bytes.len());
        let slice = if offset <= end { &bytes[offset..end] } else { &[] };
        self.layout.vdt_last_hash = vdt_fnv1a64(slice);
        self.layout.vdt_last_hash as u32
    }

    pub fn layout_vdt_hash64_hi(&self) -> u32 {
        (self.layout.vdt_last_hash >> 32) as u32
    }

    pub fn layout_vdt_verify_frame(&self, byte_len: usize) -> u32 {
        let bytes = self.layout.vdt_bytes_in.as_slice::<u8>(&self.heap);
        let n = byte_len.min(bytes.len());
        u32::from(vdt_verify_frame(&bytes[..n]))
    }

    pub fn layout_vdt_i32_buf(&mut self, count: usize) -> u32 {
        self.layout.vdt_i32_in.ensure(&mut self.heap, count * 4)
    }

    pub fn layout_vdt_delta_encode(&mut self, count: usize) -> u32 {
        {
            let vals = self.layout.vdt_i32_in.as_slice::<i32>(&self.heap);
            let n = count.min(vals.len());
            vdt_delta_encode_i32(&vals[..n], &mut self.layout.vdt_bytes_out_vec);
        }
        let len = self.layout.vdt_bytes_out_vec.len() as u32;
        self.layout.vdt_bytes_out.write_slice(&mut self.heap, &self.layout.vdt_bytes_out_vec);
        len
    }

    pub fn layout_vdt_delta_decode(&mut self, byte_len: usize, count: usize) -> u32 {
        let ok = {
            let bytes = self.layout.vdt_bytes_in.as_slice::<u8>(&self.heap);
            let n = byte_len.min(bytes.len());
            vdt_delta_decode_i32(&bytes[..n], count, &mut self.layout.vdt_i32_out_vec)
        };
        if ok {
            self.layout.vdt_i32_out.write_slice(&mut self.heap, &self.layout.vdt_i32_out_vec);
            1
        } else {
            0
        }
    }

    pub fn layout_vdt_out_bytes_ptr(&self) -> u32 {
        self.layout.vdt_bytes_out.offset
    }

    pub fn layout_vdt_out_i32_ptr(&self) -> u32 {
        self.layout.vdt_i32_out.offset
    }
}
