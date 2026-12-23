//! postext core layout, pagination, pass-finish geometry, and compact VDT codec
//! kernels (#2408).
//!
//! Zero-dependency pure Rust crate compiling cleanly to `wasm32-unknown-unknown`
//! inside `postext-wasm`.

pub mod finish;
pub mod paginate;
pub mod qr;
pub mod vdt;

pub use finish::{compute_block_source_ranges, orient_mirrored_orders, reposition_lines_f64};
pub use paginate::{
    BLK_FLAG_AVOID_ORPHANS, BLK_FLAG_AVOID_WIDOWS, BLK_FLAG_CAN_SPLIT, BLK_FLAG_COLLAPSE_TOP_MARGIN, BLK_FLAG_HAS_NEXT,
    BLK_FLAG_HOST_FALLBACK, BLK_FLAG_IS_HEADING, BLK_FLAG_KEEP_WITH_NEXT, BLK_FLAG_KEEP_WITH_NEXT_RULES,
    BLK_FLAG_NEXT_IS_HEADING, BLK_FLAG_NEXT_SNAPS_TOP, BLK_FLAG_REGAIN_GRID, BLK_FLAG_SNAP_TO_GRID,
    BLK_FLAG_SNAP_TOP_TO_GRID, BLOCK_F64_STRIDE, BLOCK_U32_STRIDE, FIT_EPS, FlowCursor, FlowRunConfig, FlowRunOutput,
    OrphanWidowConfig, SLICE_F64_STRIDE, SLICE_FLAG_FIRST_IN_COL, SLICE_FLAG_FORCE_EMPTY_COL, SLICE_FLAG_SNAPPED,
    SLICE_FLAG_WHOLE, SLICE_U32_STRIDE, SplitChoice, balance_column_height, choose_paragraph_split, paginate_flow_run,
};
pub use vdt::{
    PVDT_FLAG_CHECKSUM, PVDT_HEADER_LEN, PVDT_MAGIC, PVDT_VERSION, vdt_delta_decode_i32, vdt_delta_encode_i32,
    vdt_fnv1a64, vdt_pack_f64s, vdt_unpack_f64s, vdt_verify_frame,
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn note_budget_charges_the_caller_once_and_never_overspends() {
        use paginate::note_rows;
        assert_eq!(note_rows(151., 13., 9.5, 10., 24), 12);
        assert_eq!(note_rows(151., 0., 9.5, 10., 24), 14);
        assert_eq!(note_rows(151., 0., 9.5, 10., 4), 4);
        assert_eq!(note_rows(19.49, 0., 9.5, 10., 4), 1);
        assert_eq!(note_rows(19.48, 0., 9.5, 10., 4), 0);
        for bad in [0., -1., f64::NAN, f64::INFINITY] {
            assert_eq!(note_rows(100., 0., 0., bad, usize::MAX), 0);
        }
        for half in 0..400 {
            let room = f64::from(half) / 2.;
            for remaining in 0..24 {
                let k = note_rows(room, 13., 9.5, 10., remaining);
                assert!(k <= remaining);
                let cost = 22.5 + k as f64 * 10.;
                assert!(k == 0 || cost <= room + FIT_EPS);
                assert!(k == remaining || cost + 10. > room + FIT_EPS);
            }
        }
    }

    fn default_ow() -> OrphanWidowConfig {
        OrphanWidowConfig {
            avoid_orphans: true,
            orphan_min_lines: 2,
            orphan_penalty: 1000.0,
            avoid_widows: true,
            widow_min_lines: 2,
            widow_penalty: 1000.0,
            slack_weight: 10.0,
        }
    }

    #[test]
    fn orphan_widow_split_prefers_valid_split_and_avoids_single_line_widow_or_orphan() {
        let cfg = default_ow();
        // 3 lines with space for 2 -> leaving 1 orphan costs 1000, pushing whole (k=0) costs 10*4=40.
        let c1 = choose_paragraph_split(3, 2, cfg);
        assert_eq!(c1.split_at, 0);
        assert_eq!(c1.demerit, 40.0);

        // 4 lines with space for 3 -> k=2 leaves 2 (widow ok, orphan ok, slack 1 -> demerit 10).
        let c2 = choose_paragraph_split(4, 3, cfg);
        assert_eq!(c2.split_at, 2);
        assert_eq!(c2.demerit, 10.0);

        // 5 lines with space for 3 -> k=3 leaves 2 (zero slack, zero penalty).
        let c3 = choose_paragraph_split(5, 3, cfg);
        assert_eq!(c3.split_at, 3);
        assert_eq!(c3.demerit, 0.0);

        // 4 lines with space for 1 -> k=1 is widow (1000), k=0 has slack 1 (10).
        let c4 = choose_paragraph_split(4, 1, cfg);
        assert_eq!(c4.split_at, 0);
    }

    #[test]
    fn paginate_flow_run_splits_across_columns_and_pages_with_margin_collapse() {
        // Two paragraphs of 8 lines each (lh=16 -> 128px each, marginBottom=16px)
        // in columns 160px tall (10 lines per col), 2 columns per page.
        let flags = BLK_FLAG_CAN_SPLIT | BLK_FLAG_AVOID_WIDOWS | BLK_FLAG_AVOID_ORPHANS;
        let blocks_u32 = [
            8, flags, 2, 2, 2, 0, // block 0: 8 lines (128px + 16px pending)
            8, flags, 2, 2, 2, 0, // block 1: 8 lines -> 16px remaining after spacing -> pushed!
            4, flags, 2, 2, 2, 0, // block 2: 4 lines -> fits under block 1? 128+16+64 > 160 -> split/move
        ];
        let blocks_f64 = [
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 0
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 1
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 2
        ];
        let cfg = FlowRunConfig { col_height: 160.0, baseline_grid: 16.0, body_line_height: 16.0, cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        let n = paginate_flow_run(3, &blocks_u32, &blocks_f64, cfg, FlowCursor::default(), &mut out);
        assert_eq!(out.blocks_consumed, 3);
        assert_eq!(n, 3);
        // Block 0 on page 0 col 0, y=0
        assert_eq!(out.slices_u32[2], 0);
        assert_eq!(out.slices_u32[3], 0);
        assert_eq!(out.slices_f64[0], 0.0);
        // Block 1 pushed whole to page 0 col 1 (spaceBefore collapses to 0 at col top!)
        assert_eq!(out.slices_u32[SLICE_U32_STRIDE + 2], 0);
        assert_eq!(out.slices_u32[SLICE_U32_STRIDE + 3], 1);
        assert_eq!(out.slices_f64[SLICE_F64_STRIDE], 0.0);
        assert_eq!(out.slices_f64[SLICE_F64_STRIDE + 1], 0.0);
        // Block 2 pushed whole to page 1 col 0 (only 16px = 1 line left in col 1 -> widow avoided)
        assert_eq!(out.slices_u32[2 * SLICE_U32_STRIDE + 2], 1);
        assert_eq!(out.slices_u32[2 * SLICE_U32_STRIDE + 3], 0);
    }

    #[test]
    fn paginate_flow_run_rolls_back_heading_run_on_keep_with_next() {
        // Col height 160px (10 lines @ 16px).
        // Block 0: 7-line para (112px + 16px margin = 128px used).
        // Block 1: 1-line heading (16px, keepWithNext, needs 2 body lines = 32px after -> only 16px left!).
        // Block 2: 3-line para.
        let p_flags = BLK_FLAG_CAN_SPLIT | BLK_FLAG_AVOID_WIDOWS | BLK_FLAG_AVOID_ORPHANS;
        let h_flags = BLK_FLAG_IS_HEADING | BLK_FLAG_KEEP_WITH_NEXT | BLK_FLAG_HAS_NEXT;
        let blocks_u32 = [
            7, p_flags, 2, 2, 2, 0, // block 0
            1, h_flags, 2, 2, 2, 0, // block 1 (heading)
            3, p_flags, 2, 2, 2, 0, // block 2 (body)
        ];
        let blocks_f64 = [
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 0
            16.0, 0.0, 0.0, 1000.0, 1000.0, 10.0, // block 1
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 2
        ];
        let cfg = FlowRunConfig { col_height: 160.0, baseline_grid: 16.0, body_line_height: 16.0, cols_per_page: 2 };
        let mut out = FlowRunOutput::default();
        let n = paginate_flow_run(3, &blocks_u32, &blocks_f64, cfg, FlowCursor::default(), &mut out);
        assert_eq!(out.blocks_consumed, 3);
        assert_eq!(n, 3);
        // Heading (block 1) moved to col 1 along with block 2!
        assert_eq!(out.slices_u32[SLICE_U32_STRIDE], 1);
        assert_eq!(out.slices_u32[SLICE_U32_STRIDE + 3], 1);
        assert_eq!(out.slices_u32[2 * SLICE_U32_STRIDE], 2);
        assert_eq!(out.slices_u32[2 * SLICE_U32_STRIDE + 3], 1);
    }

    #[test]
    fn paginate_flow_run_yields_cleanly_on_host_fallback_flag() {
        let p_flags = BLK_FLAG_CAN_SPLIT | BLK_FLAG_AVOID_WIDOWS | BLK_FLAG_AVOID_ORPHANS;
        let blocks_u32 = [
            3,
            p_flags,
            2,
            2,
            2,
            0, // block 0: normal
            2,
            BLK_FLAG_HOST_FALLBACK,
            2,
            2,
            2,
            0, // block 1: host fallback
        ];
        let blocks_f64 = [
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 0
            16.0, 0.0, 16.0, 1000.0, 1000.0, 10.0, // block 1
        ];
        let cfg = FlowRunConfig { col_height: 160.0, baseline_grid: 16.0, body_line_height: 16.0, cols_per_page: 1 };
        let mut out = FlowRunOutput::default();
        let n = paginate_flow_run(2, &blocks_u32, &blocks_f64, cfg, FlowCursor::default(), &mut out);
        assert_eq!(out.blocks_consumed, 1);
        assert_eq!(n, 1);
    }

    #[test]
    fn balance_column_height_finds_minimal_grid_snapped_height() {
        let items = [48.0, 32.0, 64.0, 48.0]; // total = 192px -> 2 cols: [48+32=80, 64+48=112] -> 112px
        let h = balance_column_height(&items, 2, 16.0, 320.0);
        assert_eq!(h, 112.0);
    }

    #[test]
    fn orient_mirrored_orders_matches_ts_semantics() {
        // Line 0: 1 seg, no order -> status 0
        // Line 1: 3 segs, no order -> status 2, [2, 1, 0]
        // Line 2: 3 segs, order [2, 1, 0] -> reversed is [0, 1, 2] = identity -> status 1 (clear!)
        // Line 3: 3 segs, order [1, 2, 0] -> reversed is [0, 2, 1] -> status 2
        let seg_counts = [1, 3, 3, 3];
        let in_offsets = [0, 0, 0, 3];
        let in_lens = [0, 0, 3, 3];
        let in_data = [2, 1, 0, 1, 2, 0];
        let mut status = Vec::new();
        let mut offs = Vec::new();
        let mut lens = Vec::new();
        let mut data = Vec::new();
        let total = orient_mirrored_orders(
            &seg_counts,
            &in_offsets,
            &in_lens,
            &in_data,
            &mut status,
            &mut offs,
            &mut lens,
            &mut data,
        );
        assert_eq!(status, vec![0, 2, 1, 2]);
        assert_eq!(lens, vec![0, 3, 0, 3]);
        assert_eq!(total, 6);
        assert_eq!(&data[offs[1] as usize..(offs[1] + lens[1]) as usize], &[2, 1, 0]);
        assert_eq!(&data[offs[3] as usize..(offs[3] + lens[3]) as usize], &[0, 2, 1]);
    }

    #[test]
    fn reposition_lines_matches_horizontal_and_vertical_modes() {
        let in_y = [10.0, 26.0, 42.0];
        let in_base = [18.0, 34.0, 50.0];
        let mut oy = [0.0; 3];
        let mut ob = [0.0; 3];
        reposition_lines_f64(&in_y, &in_base, 16.0, false, 4.0, &mut oy, &mut ob);
        assert_eq!(oy, [4.0, 20.0, 36.0]);
        assert_eq!(ob, [16.8, 32.8, 48.8]);

        reposition_lines_f64(&in_y, &in_base, 16.0, true, 0.0, &mut oy, &mut ob);
        assert_eq!(oy, [0.0, 16.0, 32.0]);
        assert_eq!(ob, [8.0, 24.0, 40.0]);
    }

    #[test]
    fn compact_vdt_delta_codec_and_frame_checksum_roundtrip() {
        let src = [100, 101, 102, 105, 106, 106, 104, 1000, -5, 0, 42];
        let mut encoded = Vec::new();
        vdt_delta_encode_i32(&src, &mut encoded);
        assert!(encoded.len() < src.len() * 4);
        let mut decoded = Vec::new();
        assert!(vdt_delta_decode_i32(&encoded, src.len(), &mut decoded));
        assert_eq!(decoded, src);

        // Build and verify a PVDT frame with checksum.
        let payload = b"hello compact vdt";
        let mut frame = Vec::with_capacity(PVDT_HEADER_LEN + payload.len());
        frame.extend_from_slice(&PVDT_MAGIC);
        frame.extend_from_slice(&PVDT_VERSION.to_le_bytes());
        frame.extend_from_slice(&PVDT_FLAG_CHECKSUM.to_le_bytes());
        frame.extend_from_slice(&0u64.to_le_bytes());
        frame.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        frame.extend_from_slice(payload);
        let hash = vdt_fnv1a64(&frame[16..]);
        frame[8..16].copy_from_slice(&hash.to_le_bytes());
        assert!(vdt_verify_frame(&frame));

        // Corrupt a byte and ensure verification fails.
        frame[PVDT_HEADER_LEN] ^= 0xff;
        assert!(!vdt_verify_frame(&frame));
    }
}
