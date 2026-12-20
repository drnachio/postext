//! Unified measurement, glyph fallback, Arabic marks, and rich/RTL paragraph
//! breaking over the WASM C ABI (#2406).

use std::cell::UnsafeCell;

use postext_hyphen::HyphenDict;
use postext_measure::{
    AmLineIn, AmSegIn, ArabicMarksBatch, CjkComposer, CjkCompositionCfg, CjkDashMetrics, CjkHanging, CjkLineBreakLevel,
    CjkParaStartBracket, CjkParams, CjkPunctWidth, CjkRegion, CjkRouteMode, CjkSpanIn, FaceSlot, FontSpec,
    GlyphFallbackScanner, MAX_FONT_STACK, RichParagraphMeasurer, RichParams, SpanIn, WordMeasureCache,
};

use crate::shaping::with_shaper;

/// Stride of staged `AmLineIn` in `u32` (6 words) + `f64` (5 words) buffers.
const AM_LINE_U32_STRIDE: usize = 6;
const AM_LINE_F64_STRIDE: usize = 5;
/// Stride of staged `AmSegIn` in `u32` (5 words) + `f64` (2 words) buffers.
const AM_SEG_U32_STRIDE: usize = 5;
const AM_SEG_F64_STRIDE: usize = 2;
/// Stride of staged `FontSpec` in `u32` (2 + 3 * MAX_FONT_STACK = 14 words) + `f64` (1 word).
const FONT_U32_STRIDE: usize = 2 + 3 * MAX_FONT_STACK;
/// Stride of staged `SpanIn` in `u32` (3 words: start, len, packed_flags).
const RP_SPAN_U32_STRIDE: usize = 3;
const RP_PARAMS_U32_LEN: usize = 14;
const RP_PARAMS_F64_LEN: usize = 15;
const RP_STAGE_INFO_LEN: usize = 9;
const RP_OUT_INFO_LEN: usize = 10;
const CJK_SPAN_U32_STRIDE: usize = 4;
const CJK_DASH_F64_STRIDE: usize = 10;
const CJK_PARAMS_U32_LEN: usize = 8;
const CJK_PARAMS_F64_LEN: usize = 8;
const CJK_STAGE_INFO_LEN: usize = 9;
const CJK_OUT_INFO_LEN: usize = 5;
const CJK_CLEAR_FONTS_SENTINEL: usize = 0xFFFF_FFFF;

struct State {
    gf: GlyphFallbackScanner,
    word_cache: WordMeasureCache,
    am_batch: ArabicMarksBatch,
    rp: RichParagraphMeasurer,
    cjk: CjkComposer,
    u16_in: Vec<u16>,
    u32_in: Vec<u32>,
    f64_in: Vec<f64>,
    fonts_u32: Vec<u32>,
    fonts_f64: Vec<f64>,
    fonts_parsed: Vec<FontSpec<'static>>,
    rp_fonts_parsed: Vec<FontSpec<'static>>,
    cjk_fonts_parsed: Vec<FontSpec<'static>>,
    am_lines_u32: Vec<u32>,
    am_lines_f64: Vec<f64>,
    am_segs_u32: Vec<u32>,
    am_segs_f64: Vec<f64>,
    am_lines_parsed: Vec<AmLineIn>,
    am_segs_parsed: Vec<AmSegIn>,
    am_cand_u32: Vec<u32>,
    am_cand_f64: Vec<f64>,
    rp_spans_u32: Vec<u32>,
    rp_spans_parsed: Vec<SpanIn>,
    rp_widths: Vec<f64>,
    rp_indents: Vec<f64>,
    rp_avoid: Vec<u32>,
    rp_params_u32: [u32; RP_PARAMS_U32_LEN],
    rp_params_f64: [f64; RP_PARAMS_F64_LEN],
    rp_stage_info: [u32; RP_STAGE_INFO_LEN],
    rp_out_info: [u32; RP_OUT_INFO_LEN],
    cjk_spans_u32: Vec<u32>,
    cjk_spans_parsed: Vec<CjkSpanIn>,
    cjk_measures: Vec<f64>,
    cjk_indents: Vec<f64>,
    cjk_dash_f64: Vec<f64>,
    cjk_dash_parsed: Vec<CjkDashMetrics>,
    cjk_params_u32: [u32; CJK_PARAMS_U32_LEN],
    cjk_params_f64: [f64; CJK_PARAMS_F64_LEN],
    cjk_stage_info: [u32; CJK_STAGE_INFO_LEN],
    cjk_out_info: [u32; CJK_OUT_INFO_LEN],
}

impl State {
    fn new() -> Self {
        Self {
            gf: GlyphFallbackScanner::new(),
            word_cache: WordMeasureCache::new(),
            am_batch: ArabicMarksBatch::new(),
            rp: RichParagraphMeasurer::new(),
            cjk: CjkComposer::new(),
            u16_in: Vec::new(),
            u32_in: Vec::new(),
            f64_in: Vec::new(),
            fonts_u32: Vec::new(),
            fonts_f64: Vec::new(),
            fonts_parsed: Vec::new(),
            rp_fonts_parsed: Vec::new(),
            cjk_fonts_parsed: Vec::new(),
            am_lines_u32: Vec::new(),
            am_lines_f64: Vec::new(),
            am_segs_u32: Vec::new(),
            am_segs_f64: Vec::new(),
            am_lines_parsed: Vec::new(),
            am_segs_parsed: Vec::new(),
            am_cand_u32: Vec::new(),
            am_cand_f64: Vec::new(),
            rp_spans_u32: Vec::new(),
            rp_spans_parsed: Vec::new(),
            rp_widths: Vec::new(),
            rp_indents: Vec::new(),
            rp_avoid: Vec::new(),
            rp_params_u32: [0; RP_PARAMS_U32_LEN],
            rp_params_f64: [0.0; RP_PARAMS_F64_LEN],
            rp_stage_info: [0; RP_STAGE_INFO_LEN],
            rp_out_info: [0; RP_OUT_INFO_LEN],
            cjk_spans_u32: Vec::new(),
            cjk_spans_parsed: Vec::new(),
            cjk_measures: Vec::new(),
            cjk_indents: Vec::new(),
            cjk_dash_f64: Vec::new(),
            cjk_dash_parsed: Vec::new(),
            cjk_params_u32: [0; CJK_PARAMS_U32_LEN],
            cjk_params_f64: [0.0; CJK_PARAMS_F64_LEN],
            cjk_stage_info: [0; CJK_STAGE_INFO_LEN],
            cjk_out_info: [0; CJK_OUT_INFO_LEN],
        }
    }
}

thread_local! {
    static STATE: UnsafeCell<Option<State>> = const { UnsafeCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> R {
    STATE.with(|cell| {
        // SAFETY: WASM calls are single-threaded and non-reentrant.
        let slot = unsafe { &mut *cell.get() };
        let state = slot.get_or_insert_with(State::new);
        f(state)
    })
}

fn decode_fonts(u32s: &[u32], f64s: &[f64], count: usize, out: &mut Vec<FontSpec>) {
    out.clear();
    let n = count.min(u32s.len() / FONT_U32_STRIDE).min(f64s.len());
    out.reserve(n);
    for (i, &size_px) in f64s.iter().enumerate().take(n) {
        let base = i * FONT_U32_STRIDE;
        let face_count = (u32s[base] as usize).min(MAX_FONT_STACK);
        let lang_id = u32s[base + 1];
        let mut faces = [FaceSlot::default(); MAX_FONT_STACK];
        for (k, slot) in faces.iter_mut().enumerate().take(face_count) {
            let fo = base + 2 + k * 3;
            *slot = FaceSlot { font_id: u32s[fo], upem: u32s[fo + 1], feat_id: u32s[fo + 2] };
        }
        out.push(FontSpec::staged(&faces[..face_count], size_px, lang_id));
    }
}

// ---------------------------------------------------------------------------
// Shared staging buffers & cache invalidation
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn meas_clear_caches() {
    with_state(|s| s.word_cache.clear());
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_u16_buf(len: usize) -> *mut u16 {
    with_state(|s| {
        s.u16_in.resize(len, 0);
        s.u16_in.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_u32_buf(len: usize) -> *mut u32 {
    with_state(|s| {
        s.u32_in.resize(len, 0);
        s.u32_in.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_f64_buf(len: usize) -> *mut f64 {
    with_state(|s| {
        s.f64_in.resize(len, 0.0);
        s.f64_in.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_fonts_u32_buf(font_count: usize) -> *mut u32 {
    with_state(|s| {
        s.fonts_u32.resize(font_count * FONT_U32_STRIDE, 0);
        s.fonts_u32.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_fonts_f64_buf(font_count: usize) -> *mut f64 {
    with_state(|s| {
        s.fonts_f64.resize(font_count, 0.0);
        s.fonts_f64.as_mut_ptr()
    })
}

// ---------------------------------------------------------------------------
// Glyph fallback coverage scan (Workstream C)
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_clear_coverages() {
    with_state(|s| s.gf.clear_coverages());
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_register_coverage(pair_count: usize) -> u32 {
    with_state(|s| {
        let n = (pair_count * 2).min(s.u32_in.len());
        s.gf.register_coverage(&s.u32_in[..n])
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_reset_session() {
    with_state(|s| s.gf.reset_session());
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_add_slot(cov_id: u32) -> u32 {
    with_state(|s| s.gf.add_slot(cov_id))
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_feed_u16(slot_id: u32, len: usize) {
    with_state(|s| {
        let n = len.min(s.u16_in.len());
        s.gf.feed_utf16(slot_id, &s.u16_in[..n]);
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_missing_len(slot_id: u32) -> usize {
    with_state(|s| s.gf.missing(slot_id).len())
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_gf_missing_ptr(slot_id: u32) -> *const u32 {
    with_state(|s| s.gf.missing(slot_id).as_ptr())
}

// ---------------------------------------------------------------------------
// Batch Arabic marks pass (Workstream B)
// ---------------------------------------------------------------------------

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_lines_u32_buf(line_count: usize) -> *mut u32 {
    with_state(|s| {
        s.am_lines_u32.resize(line_count * AM_LINE_U32_STRIDE, 0);
        s.am_lines_u32.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_lines_f64_buf(line_count: usize) -> *mut f64 {
    with_state(|s| {
        s.am_lines_f64.resize(line_count * AM_LINE_F64_STRIDE, 0.0);
        s.am_lines_f64.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_segs_u32_buf(seg_count: usize) -> *mut u32 {
    with_state(|s| {
        s.am_segs_u32.resize(seg_count * AM_SEG_U32_STRIDE, 0);
        s.am_segs_u32.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_segs_f64_buf(seg_count: usize) -> *mut f64 {
    with_state(|s| {
        s.am_segs_f64.resize(seg_count * AM_SEG_F64_STRIDE, 0.0);
        s.am_segs_f64.as_mut_ptr()
    })
}

/// Runs the batch Arabic marks pass on the staged fonts, text, lines, and segments.
/// Returns `1` on success, `0` if any word requires JS fallback.
#[unsafe(no_mangle)]
pub extern "C" fn meas_am_process(
    font_count: usize,
    text_len: usize,
    line_count: usize,
    seg_count: usize,
    num_cols: usize,
) -> u32 {
    with_state(|s| {
        decode_fonts(&s.fonts_u32, &s.fonts_f64, font_count, &mut s.fonts_parsed);
        let nl =
            line_count.min(s.am_lines_u32.len() / AM_LINE_U32_STRIDE).min(s.am_lines_f64.len() / AM_LINE_F64_STRIDE);
        s.am_lines_parsed.clear();
        s.am_lines_parsed.reserve(nl);
        for i in 0..nl {
            let uo = i * AM_LINE_U32_STRIDE;
            let fo = i * AM_LINE_F64_STRIDE;
            s.am_lines_parsed.push(AmLineIn {
                col_id: s.am_lines_u32[uo],
                align: s.am_lines_u32[uo + 1] as u8,
                flags: s.am_lines_u32[uo + 2] as u8,
                seg_start: s.am_lines_u32[uo + 3],
                seg_count: s.am_lines_u32[uo + 4],
                baseline: s.am_lines_f64[fo],
                line_x: s.am_lines_f64[fo + 1],
                block_x: s.am_lines_f64[fo + 2],
                block_w: s.am_lines_f64[fo + 3],
                start_x: s.am_lines_f64[fo + 4],
            });
        }
        let ns = seg_count.min(s.am_segs_u32.len() / AM_SEG_U32_STRIDE).min(s.am_segs_f64.len() / AM_SEG_F64_STRIDE);
        s.am_segs_parsed.clear();
        s.am_segs_parsed.reserve(ns);
        for i in 0..ns {
            let uo = i * AM_SEG_U32_STRIDE;
            let fo = i * AM_SEG_F64_STRIDE;
            s.am_segs_parsed.push(AmSegIn {
                text_start: s.am_segs_u32[uo],
                text_len: s.am_segs_u32[uo + 1],
                font_slot: s.am_segs_u32[uo + 2],
                flags: s.am_segs_u32[uo + 3] as u8,
                orig_seg_idx: s.am_segs_u32[uo + 4],
                width: s.am_segs_f64[fo],
                shift: s.am_segs_f64[fo + 1],
            });
        }
        let tn = text_len.min(s.u16_in.len());
        let ok = with_shaper(|reg| {
            s.am_batch.process(
                reg,
                &mut s.word_cache,
                &s.fonts_parsed,
                &s.u16_in[..tn],
                &s.am_lines_parsed,
                &s.am_segs_parsed,
                num_cols,
            )
        });
        if !ok {
            return 0;
        }
        s.am_cand_u32.clear();
        s.am_cand_f64.clear();
        s.am_cand_u32.reserve(s.am_batch.candidates_out.len() * 4);
        s.am_cand_f64.reserve(s.am_batch.candidates_out.len() * 5);
        for c in &s.am_batch.candidates_out {
            s.am_cand_u32.push(c.upper_line);
            s.am_cand_u32.push(c.lower_line);
            s.am_cand_u32.push(c.upper_seg_orig);
            s.am_cand_u32.push(c.lower_seg_orig);
            s.am_cand_f64.push(c.ux0);
            s.am_cand_f64.push(c.ux1);
            s.am_cand_f64.push(c.lx0);
            s.am_cand_f64.push(c.lx1);
            s.am_cand_f64.push(c.boxes);
        }
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_mark_ink_ptr() -> *const f64 {
    with_state(|s| s.am_batch.mark_ink_out.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_cand_count() -> usize {
    with_state(|s| s.am_batch.candidates_out.len())
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_cand_u32_ptr() -> *const u32 {
    with_state(|s| s.am_cand_u32.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_am_cand_f64_ptr() -> *const f64 {
    with_state(|s| s.am_cand_f64.as_ptr())
}

// ---------------------------------------------------------------------------
// Unified Rich/RTL Paragraph Measurement & Breaking (Workstream A)
// ---------------------------------------------------------------------------

/// Resizes all staging arenas for one rich-paragraph call in a single WASM
/// boundary crossing, returning a pointer to 9 `u32` buffer addresses:
/// `[u16_ptr, fonts_u32_ptr, fonts_f64_ptr, spans_ptr, widths_ptr, indents_ptr,
///   avoid_ptr, params_u32_ptr, params_f64_ptr]`.
#[unsafe(no_mangle)]
pub extern "C" fn meas_rp_stage(
    font_count: usize,
    text_len: usize,
    span_count: usize,
    width_count: usize,
    avoid_count: usize,
) -> *const u32 {
    with_state(|s| {
        if font_count > 0 {
            s.fonts_u32.resize(font_count * FONT_U32_STRIDE, 0);
            s.fonts_f64.resize(font_count, 0.0);
        }
        s.u16_in.resize(text_len, 0);
        s.rp_spans_u32.resize(span_count * RP_SPAN_U32_STRIDE, 0);
        s.rp_widths.resize(width_count, 0.0);
        s.rp_indents.resize(width_count, 0.0);
        if avoid_count > 0 {
            s.rp_avoid.resize(avoid_count, 0);
        }
        s.rp_stage_info = [
            s.u16_in.as_mut_ptr() as usize as u32,
            s.fonts_u32.as_mut_ptr() as usize as u32,
            s.fonts_f64.as_mut_ptr() as usize as u32,
            s.rp_spans_u32.as_mut_ptr() as usize as u32,
            s.rp_widths.as_mut_ptr() as usize as u32,
            s.rp_indents.as_mut_ptr() as usize as u32,
            s.rp_avoid.as_mut_ptr() as usize as u32,
            s.rp_params_u32.as_mut_ptr() as usize as u32,
            s.rp_params_f64.as_mut_ptr() as usize as u32,
        ];
        s.rp_stage_info.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_rp_out_info_ptr() -> *const u32 {
    with_state(|s| s.rp_out_info.as_ptr())
}

/// Runs the unified Rust rich/RTL paragraph measurement, breaking, BiDi,
/// and kashida pass in a single WASM call.
///
/// # Safety
/// `hyphen_dict` must either be null or a valid pointer returned by `hy_load`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn meas_rp_measure(
    font_count: usize,
    text_len: usize,
    span_count: usize,
    hyphen_dict: *const HyphenDict,
) -> u32 {
    with_state(|s| {
        if font_count > 0 {
            decode_fonts(&s.fonts_u32, &s.fonts_f64, font_count, &mut s.rp_fonts_parsed);
        }

        let ns = span_count.min(s.rp_spans_u32.len() / RP_SPAN_U32_STRIDE);
        s.rp_spans_parsed.clear();
        s.rp_spans_parsed.reserve(ns);
        for i in 0..ns {
            let base = i * RP_SPAN_U32_STRIDE;
            let flags = s.rp_spans_u32[base + 2];
            s.rp_spans_parsed.push(SpanIn {
                start: s.rp_spans_u32[base],
                len: s.rp_spans_u32[base + 1],
                font_slot: (flags & 0xFF) as u8,
                bold: (flags & 0x100) != 0,
                italic: (flags & 0x200) != 0,
            });
        }

        let pu = s.rp_params_u32;
        let pf = s.rp_params_f64;
        let fb = pu[0];
        let wn = (pu[11] as usize).min(s.rp_widths.len());
        let in_n = (pu[12] as usize).min(s.rp_indents.len());
        let av_n = (pu[13] as usize).min(s.rp_avoid.len());
        let tn = text_len.min(s.u16_in.len());

        let dict_ref = if hyphen_dict.is_null() { None } else { Some(unsafe { &*hyphen_dict }) };

        let params = RichParams {
            fonts: &s.rp_fonts_parsed,
            face_reads_script_mask: (pu[1] & 0x0F) as u8,
            widths: &s.rp_widths[..wn],
            indents: &s.rp_indents[..in_n],
            uniform_from: if (fb & (1 << 10)) != 0 { Some(pu[8]) } else { None },
            avoid_hyphen_at_lines: &s.rp_avoid[..av_n],
            hyphen_dict: dict_ref,
            hyphen_left_min: pu[3] as usize,
            hyphen_right_min: pu[4] as usize,
            hyphen_min_word_len: pu[5] as usize,
            should_hyphenate: (fb & (1 << 0)) != 0,
            greedy: (fb & (1 << 12)) != 0,
            ragged: (fb & (1 << 1)) != 0,
            base_rtl: (fb & (1 << 2)) != 0,
            arabic_numbers: (fb & (1 << 3)) != 0,
            script_context_enabled: (fb & (1 << 4)) != 0,
            has_measure_lang: (fb & (1 << 5)) != 0,
            own_pieces: (fb & (1 << 6)) != 0,
            slash_breaks: (fb & (1 << 7)) != 0,
            kashida_enabled: (fb & (1 << 8)) != 0,
            runt_graded: (fb & (1 << 9)) != 0,
            fallback_script: (pu[2] & 0xFF) as u8,
            kashida_preset: pu[6],
            kashida_per_word: pu[7],
            kashida_max_length_px: pf[0],
            letter_spacing_px: pf[1],
            word_spacing_px: pf[2],
            normal_space_width: pf[3],
            space_width: pf[4],
            max_stretch_ratio: pf[5],
            min_shrink_ratio: pf[6],
            runt_penalty: pf[7],
            runt_min_width: pf[8],
            looseness: pu[9] as i32,
            tracking_per_char: pf[9],
            ragged_stretch: pf[10],
            hyphenation_zone: if (fb & (1 << 11)) != 0 { Some(pf[11]) } else { None },
            ladder_run: pu[10],
            ladder_demerits: pf[12],
            last_word_demerits: pf[13],
            extra_hyphen_penalty: pf[14],
        };

        let result =
            with_shaper(|reg| s.rp.measure(reg, &mut s.word_cache, &s.u16_in[..tn], &s.rp_spans_parsed, &params));

        s.rp_out_info = [
            s.rp.out_lines_u32.as_ptr() as usize as u32,
            s.rp.out_lines_f64.as_ptr() as usize as u32,
            s.rp.out_segs_u32.as_ptr() as usize as u32,
            s.rp.out_segs_f64.as_ptr() as usize as u32,
            s.rp.out_text.as_ptr() as usize as u32,
            s.rp.out_kashida.as_ptr() as usize as u32,
            s.rp.out_order.as_ptr() as usize as u32,
            s.rp.out_breaks.as_ptr() as usize as u32,
            s.rp.out_breaks.len() as u32,
            u32::from(s.rp.out_last_line_runt),
        ];

        result
    })
}

// ---------------------------------------------------------------------------
// CJK Horizontal & Vertical Composer (#2406 Phase 3B)
// ---------------------------------------------------------------------------

/// Resizes all staging arenas for one CJK paragraph call in a single WASM
/// boundary crossing, returning a pointer to 9 `u32` buffer addresses:
/// `[u16_ptr, fonts_u32_ptr, fonts_f64_ptr, spans_ptr, measures_ptr,
///   indents_ptr, dash_f64_ptr, params_u32_ptr, params_f64_ptr]`.
#[unsafe(no_mangle)]
pub extern "C" fn meas_cjk_stage(
    font_count: usize,
    text_len: usize,
    span_count: usize,
    measure_count: usize,
    dash_font_count: usize,
) -> *const u32 {
    with_state(|s| {
        if font_count > 0 && font_count != CJK_CLEAR_FONTS_SENTINEL {
            s.fonts_u32.resize(font_count * FONT_U32_STRIDE, 0);
            s.fonts_f64.resize(font_count, 0.0);
        }
        s.u16_in.resize(text_len, 0);
        s.cjk_spans_u32.resize(span_count * CJK_SPAN_U32_STRIDE, 0);
        s.cjk_measures.resize(measure_count, 0.0);
        s.cjk_indents.resize(measure_count, 0.0);
        if dash_font_count > 0 {
            s.cjk_dash_f64.resize(dash_font_count * CJK_DASH_F64_STRIDE, 0.0);
        }
        s.cjk_stage_info = [
            s.u16_in.as_mut_ptr() as usize as u32,
            s.fonts_u32.as_mut_ptr() as usize as u32,
            s.fonts_f64.as_mut_ptr() as usize as u32,
            s.cjk_spans_u32.as_mut_ptr() as usize as u32,
            s.cjk_measures.as_mut_ptr() as usize as u32,
            s.cjk_indents.as_mut_ptr() as usize as u32,
            s.cjk_dash_f64.as_mut_ptr() as usize as u32,
            s.cjk_params_u32.as_mut_ptr() as usize as u32,
            s.cjk_params_f64.as_mut_ptr() as usize as u32,
        ];
        s.cjk_stage_info.as_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn meas_cjk_out_info_ptr() -> *const u32 {
    with_state(|s| s.cjk_out_info.as_ptr())
}

/// Runs the Rust CJK horizontal/vertical composer in a single WASM call.
#[unsafe(no_mangle)]
pub extern "C" fn meas_cjk_compose(font_count: usize, text_len: usize, span_count: usize) -> u32 {
    with_state(|s| {
        if font_count == CJK_CLEAR_FONTS_SENTINEL {
            s.cjk_fonts_parsed.clear();
        } else if font_count > 0 {
            decode_fonts(&s.fonts_u32, &s.fonts_f64, font_count, &mut s.cjk_fonts_parsed);
        }

        let ns = span_count.min(s.cjk_spans_u32.len() / CJK_SPAN_U32_STRIDE);
        s.cjk_spans_parsed.clear();
        s.cjk_spans_parsed.reserve(ns);
        for i in 0..ns {
            let base = i * CJK_SPAN_U32_STRIDE;
            let flags = s.cjk_spans_u32[base + 2];
            s.cjk_spans_parsed.push(CjkSpanIn {
                start: s.cjk_spans_u32[base],
                len: s.cjk_spans_u32[base + 1],
                font_slot: (flags & 0xFF) as u8,
                bold: (flags & (1 << 8)) != 0,
                italic: (flags & (1 << 9)) != 0,
                caption_label: (flags & (1 << 10)) != 0,
                inserted: (flags & (1 << 11)) != 0,
                orient: ((flags >> 12) & 0x3) as u8,
                style_key: s.cjk_spans_u32[base + 3],
            });
        }

        let pu = s.cjk_params_u32;
        let pf = s.cjk_params_f64;
        let fb = pu[0];
        let packed = pu[1];
        let measure_count = (pu[5] as usize).min(s.cjk_measures.len()).min(s.cjk_indents.len());
        let dash_count = (pu[6] as usize).min(s.cjk_dash_f64.len() / CJK_DASH_F64_STRIDE);
        let dash_mask = pu[7];

        s.cjk_dash_parsed.clear();
        s.cjk_dash_parsed.reserve(dash_count);
        for i in 0..dash_count {
            let db = i * CJK_DASH_F64_STRIDE;
            let dm = (dash_mask >> (i * 4)) & 0xF;
            s.cjk_dash_parsed.push(CjkDashMetrics {
                em: s.cjk_dash_f64[db],
                central_baseline: s.cjk_dash_f64[db + 1],
                em_has_ink: (dm & 1) != 0,
                em_ink_start: s.cjk_dash_f64[db + 2],
                em_ink_end: s.cjk_dash_f64[db + 3],
                em_has_box: (dm & 2) != 0,
                em_box_ascent: s.cjk_dash_f64[db + 4],
                em_box_descent: s.cjk_dash_f64[db + 5],
                bar_has_ink: (dm & 4) != 0,
                bar_ink_start: s.cjk_dash_f64[db + 6],
                bar_ink_end: s.cjk_dash_f64[db + 7],
                bar_has_box: (dm & 8) != 0,
                bar_box_ascent: s.cjk_dash_f64[db + 8],
                bar_box_descent: s.cjk_dash_f64[db + 9],
            });
        }

        let composition = CjkCompositionCfg {
            region: CjkRegion::from_u32(packed & 0xF),
            punctuation_width: CjkPunctWidth::from_u32((packed >> 4) & 0xF),
            compress_adjacent: (fb & (1 << 1)) != 0,
            trim_line_start: (fb & (1 << 2)) != 0,
            hanging: CjkHanging::from_u32((packed >> 8) & 0xF),
            latin_spacing_is_px: (fb & (1 << 3)) != 0,
            latin_spacing_val: pf[0],
            vertical: (fb & (1 << 0)) != 0,
            space_after_question: (fb & (1 << 4)) != 0,
            para_start_bracket: CjkParaStartBracket::from_u32((packed >> 12) & 0xF),
            keep_all: (fb & (1 << 5)) != 0,
            title_min_chars: pu[2] as usize,
            enclosed_as_cjk: (fb & (1 << 6)) != 0,
            latin_spacing_edge_western: (fb & (1 << 7)) != 0,
            grid_full_lines: (fb & (1 << 8)) != 0,
        };

        let tn = text_len.min(s.u16_in.len());
        let params = CjkParams {
            fonts: &s.cjk_fonts_parsed,
            dash_metrics: &s.cjk_dash_parsed,
            measures: &s.cjk_measures[..measure_count],
            indents: &s.cjk_indents[..measure_count],
            raw_indent_0: pf[6],
            composition,
            level: CjkLineBreakLevel::from_u32((packed >> 16) & 0xF),
            vert_region: CjkRegion::from_u32((packed >> 20) & 0xF),
            upright_digits: ((packed >> 24) & 0xF) as u8,
            route: CjkRouteMode::from_u32((packed >> 28) & 0xF),
            justify: (fb & (1 << 9)) != 0,
            letter_spacing_px: pf[1],
            em: pf[2],
            tracking_cap: pf[3],
            normal_space: pf[4],
            runt_penalty: pf[5],
            looseness: pu[3] as i32,
            label_length: pu[4] as usize,
        };

        let result =
            with_shaper(|reg| s.cjk.compose(reg, &mut s.word_cache, &s.u16_in[..tn], &s.cjk_spans_parsed, &params));

        s.cjk_out_info = [
            s.cjk.out.lines_u32.as_ptr() as usize as u32,
            s.cjk.out.lines_f64.as_ptr() as usize as u32,
            s.cjk.out.segs_u32.as_ptr() as usize as u32,
            s.cjk.out.segs_f64.as_ptr() as usize as u32,
            s.cjk.out.out_text.as_ptr() as usize as u32,
        ];

        result
    })
}
