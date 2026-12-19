//! Native N-API addon (`postext-native`) compiling the exact same `rust/crates/*`
//! engine workspace to native ARM64/x86_64 machine code with Rayon multi-threaded
//! chapter and batch parallelism (#2409).

pub mod engine;
pub mod heap;
pub(crate) mod napi_addon;
pub(crate) mod napi_parallel;
pub(crate) mod napi_sys;
pub mod parallel;
#[cfg(feature = "session")]
mod sessions;
pub mod sub_layout;
pub mod sub_measure;
pub mod sub_misc;
pub mod sub_parse;
pub mod sub_shaping;

pub use engine::NativeEngine;
pub use napi_addon::napi_register_module_v1;
pub use parallel::{
    AmBatchResult, AmBatchTask, FontStore, am_process_batch, get_threads, gf_scan_batch, measure_words_parallel,
    parse_chapters_batch, proof_rgba_parallel, separate_rgba_parallel, set_threads,
};

#[cfg(test)]
mod tests {
    use postext_colorlut::AxisTable;
    use postext_parse::arena::{OPT_FENCES, OPT_GFM};

    use super::*;

    #[test]
    fn linear_heap_grows_and_preserves_fixed_offsets() {
        let mut h = heap::LinearHeap::new_vec(256);
        let fixed = h.alloc_fixed(16);
        h.write_at(fixed, &[11u32, 22, 33, 44]);
        let mut slot = heap::LinearSlot::empty();
        let off1 = slot.ensure(&mut h, 1024);
        assert!(off1 >= 64);
        assert!(h.total_bytes() >= 1024);
        assert_eq!(h.read_array::<u32, 4>(fixed), [11, 22, 33, 44]);
        let off2 = slot.ensure(&mut h, 512);
        assert_eq!(off1, off2, "slot stays stable when shrinking/fitting");
        slot.release(&mut h);
        let off3 = slot.ensure(&mut h, 512);
        assert_eq!(off3, off1, "freed block is reused without leaking");
    }

    #[test]
    fn native_engine_roundtrips_parse_bidi_compress_and_layout() {
        let mut eng = NativeEngine::new_vec();

        // Parse
        let md = "# Chapter 1\n\nHello **world** with *emphasis*.\n\n:::toc\n";
        let ptr = eng.prs_stage_utf8(md.len());
        eng.heap.write_at(ptr, md.as_bytes());
        assert_eq!(eng.prs_parse_chapter(md.len(), OPT_FENCES | OPT_GFM), 1);
        let meta_ptr = eng.prs_out_meta_ptr();
        let meta: [u32; 16] = eng.heap.read_array(meta_ptr);
        assert_eq!(meta[1], 3); // heading, paragraph, toc

        // Compress round-trip
        let payload = b"postext native engine deterministic compression test payload 1234567890";
        let cptr = eng.cmp_in_buf(payload.len());
        eng.heap.write_at(cptr, payload);
        assert_eq!(eng.cmp_zlib(payload.len(), 6), 1);
        let clen = eng.cmp_out_len();
        let compressed = eng.heap.slice_u8(eng.cmp_out_ptr(), clen).to_vec();
        let dptr = eng.cmp_in_buf(compressed.len());
        eng.heap.write_at(dptr, &compressed);
        assert_eq!(eng.cmp_unzlib(compressed.len(), 0), 1);
        let out = eng.heap.slice_u8(eng.cmp_out_ptr(), eng.cmp_out_len());
        assert_eq!(out, payload);

        // Layout orphan/widow split
        let split = eng.layout_choose_split(5, 3, 3, 2, 100.0, 2, 100.0, 1.0);
        assert_eq!(split, 3);
    }

    #[test]
    fn rayon_parse_chapters_batch_is_bit_exact_across_thread_counts() {
        let base_chapters: Vec<String> = (0..32)
            .map(|i| {
                format!(
                    "# Chapter {i} {{id=\"ch-{i}\"}}\n\n\
                     Paragraph one with **bold** and *italic* text in chapter {i}.\n\n\
                     :::verse{{style=\"verse\"}}\n\
                     First hemistich {i} || Second hemistich {i}\n\
                     :::\n\n\
                     {{私|わたくし}}の章 {i}。{{頭文字|かしらもじ}}。\n"
                )
            })
            .collect();
        let refs: Vec<&str> = base_chapters.iter().map(String::as_str).collect();
        let flags = vec![OPT_FENCES | OPT_GFM; refs.len()];

        let r1 = parse_chapters_batch(&refs, &flags, 1);
        let r8 = parse_chapters_batch(&refs, &flags, 8);
        assert_eq!(r1.len(), r8.len());
        for (a, b) in r1.iter().zip(r8.iter()) {
            let a = a.as_ref().expect("chapter parsed in Rust");
            let b = b.as_ref().expect("chapter parsed in Rust");
            assert_eq!(a.blocks_u32, b.blocks_u32);
            assert_eq!(a.spans_u32, b.spans_u32);
            assert_eq!(a.attrs_u32, b.attrs_u32);
            assert_eq!(a.smap_u32, b.smap_u32);
            assert_eq!(a.issues_u32, b.issues_u32);
            assert_eq!(a.strings_u8, b.strings_u8);
            assert_eq!(a.contents_flags, b.contents_flags);
            assert_eq!(a.rust_inline_blocks, b.rust_inline_blocks);
            assert_eq!(a.ts_inline_blocks, b.ts_inline_blocks);
        }
    }

    #[test]
    fn rayon_colorlut_is_bit_exact_across_thread_counts() {
        let size = 9usize;
        let mut lut4 = vec![0.0f32; size * size * size * 4];
        let mut lut3 = vec![0.0f32; size * size * size * 3];
        for r in 0..size {
            for g in 0..size {
                for b in 0..size {
                    let idx = (r * size + g) * size + b;
                    let rf = r as f32 / (size - 1) as f32;
                    let gf = g as f32 / (size - 1) as f32;
                    let bf = b as f32 / (size - 1) as f32;
                    let k = 1.0 - rf.max(gf).max(bf);
                    lut4[idx * 4] = (1.0 - rf - k).max(0.0);
                    lut4[idx * 4 + 1] = (1.0 - gf - k).max(0.0);
                    lut4[idx * 4 + 2] = (1.0 - bf - k).max(0.0);
                    lut4[idx * 4 + 3] = k;
                    lut3[idx * 3] = rf * 0.9 + 0.05;
                    lut3[idx * 3 + 1] = gf * 0.85 + 0.05;
                    lut3[idx * 3 + 2] = bf * 0.95;
                }
            }
        }
        let table = AxisTable::build(size);
        let pixels = 100_000usize;
        let mut rgba = vec![0u8; pixels * 4];
        for i in 0..pixels {
            rgba[i * 4] = (i * 37) as u8;
            rgba[i * 4 + 1] = (i * 73) as u8;
            rgba[i * 4 + 2] = (i * 113) as u8;
            rgba[i * 4 + 3] = if i % 17 == 0 { 128 } else { 255 };
        }

        let mut cmyk1 = vec![0u8; pixels * 4];
        let mut cmyk8 = vec![0u8; pixels * 4];
        let mut alpha1 = vec![255u8; pixels];
        let mut alpha8 = vec![255u8; pixels];
        let has1 = separate_rgba_parallel(&lut4, size, &table, &rgba, false, &mut cmyk1, Some(&mut alpha1), 1);
        let has8 = separate_rgba_parallel(&lut4, size, &table, &rgba, false, &mut cmyk8, Some(&mut alpha8), 8);
        assert!(has1);
        assert_eq!(has1, has8);
        assert_eq!(cmyk1, cmyk8);
        assert_eq!(alpha1, alpha8);

        let mut proof1 = vec![0u8; pixels * 4];
        let mut proof8 = vec![0u8; pixels * 4];
        proof_rgba_parallel(&lut3, size, &table, &rgba, &mut proof1, 1);
        proof_rgba_parallel(&lut3, size, &table, &rgba, &mut proof8, 8);
        assert_eq!(proof1, proof8);
    }

    #[test]
    fn rayon_gf_scan_batch_is_bit_exact_across_thread_counts() {
        let cov_ascii: [u32; 2] = [0x0020, 0x007E];
        let cov_latin: [u32; 4] = [0x0020, 0x00FF, 0x0100, 0x017F];
        let coverages: Vec<&[u32]> = vec![&cov_ascii, &cov_latin];
        let texts_owned: Vec<Vec<u16>> =
            (0..16).map(|i| format!("Hello café мир 世界 𐐷 sample {i}").encode_utf16().collect()).collect();
        let texts: Vec<&[u16]> = texts_owned.iter().map(Vec::as_slice).collect();
        let slot_covs: Vec<u32> = (0..16).map(|i| (i % 2) as u32).collect();

        let r1 = gf_scan_batch(&coverages, &texts, &slot_covs, 1);
        let r8 = gf_scan_batch(&coverages, &texts, &slot_covs, 8);
        assert_eq!(r1, r8);
        assert!(!r1[0].is_empty());
    }
}
