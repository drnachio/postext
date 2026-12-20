//! Unified measurement, glyph fallback, Arabic marks, rich/RTL paragraph
//! breaking, and CJK horizontal/vertical composition (`meas_*`) over [`NativeEngine`].

use postext_measure::{
    AmLineIn, AmSegIn, CjkCompositionCfg, CjkDashMetrics, CjkHanging, CjkLineBreakLevel, CjkParaStartBracket,
    CjkParams, CjkPunctWidth, CjkRegion, CjkRouteMode, CjkSpanIn, FaceSlot, FontSpec, MAX_FONT_STACK, RichParams,
    SpanIn,
};

use crate::engine::{
    CJK_OUT_INFO_LEN, CJK_PARAMS_F64_LEN, CJK_PARAMS_U32_LEN, CJK_STAGE_INFO_LEN, NativeEngine, RP_OUT_INFO_LEN,
    RP_PARAMS_F64_LEN, RP_PARAMS_U32_LEN, RP_STAGE_INFO_LEN,
};

const AM_LINE_U32_STRIDE: usize = 6;
const AM_LINE_F64_STRIDE: usize = 5;
const AM_SEG_U32_STRIDE: usize = 5;
const AM_SEG_F64_STRIDE: usize = 2;
const FONT_U32_STRIDE: usize = 2 + 3 * MAX_FONT_STACK;
const RP_SPAN_U32_STRIDE: usize = 3;
const CJK_SPAN_U32_STRIDE: usize = 4;
const CJK_DASH_F64_STRIDE: usize = 10;
const CJK_CLEAR_FONTS_SENTINEL: usize = 0xFFFF_FFFF;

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

impl NativeEngine {
    pub fn meas_clear_caches(&mut self) {
        self.measure.word_cache.clear();
    }

    pub fn meas_u16_buf(&mut self, len: usize) -> u32 {
        self.measure.u16_in.ensure(&mut self.heap, len * 2)
    }

    pub fn meas_u32_buf(&mut self, len: usize) -> u32 {
        self.measure.u32_in.ensure(&mut self.heap, len * 4)
    }

    pub fn meas_f64_buf(&mut self, len: usize) -> u32 {
        self.measure.f64_in.ensure(&mut self.heap, len * 8)
    }

    pub fn meas_fonts_u32_buf(&mut self, font_count: usize) -> u32 {
        self.measure.fonts_u32.ensure(&mut self.heap, font_count * FONT_U32_STRIDE * 4)
    }

    pub fn meas_fonts_f64_buf(&mut self, font_count: usize) -> u32 {
        self.measure.fonts_f64.ensure(&mut self.heap, font_count * 8)
    }

    // -----------------------------------------------------------------------
    // Glyph fallback coverage scan
    // -----------------------------------------------------------------------

    pub fn meas_gf_clear_coverages(&mut self) {
        self.measure.gf.clear_coverages();
    }

    pub fn meas_gf_register_coverage(&mut self, pair_count: usize) -> u32 {
        let u32s = self.measure.u32_in.as_slice::<u32>(&self.heap);
        let n = (pair_count * 2).min(u32s.len());
        self.measure.gf.register_coverage(&u32s[..n])
    }

    pub fn meas_gf_reset_session(&mut self) {
        self.measure.gf.reset_session();
    }

    pub fn meas_gf_add_slot(&mut self, cov_id: u32) -> u32 {
        self.measure.gf.add_slot(cov_id)
    }

    pub fn meas_gf_feed_u16(&mut self, slot_id: u32, len: usize) {
        let u16s = self.measure.u16_in.as_slice::<u16>(&self.heap);
        let n = len.min(u16s.len());
        self.measure.gf.feed_utf16(slot_id, &u16s[..n]);
    }

    pub fn meas_gf_missing_len(&self, slot_id: u32) -> usize {
        self.measure.gf.missing(slot_id).len()
    }

    pub fn meas_gf_missing_ptr(&mut self, slot_id: u32) -> u32 {
        let missing = self.measure.gf.missing(slot_id).to_vec();
        self.measure.gf_missing.write_slice(&mut self.heap, &missing)
    }

    // -----------------------------------------------------------------------
    // Batch Arabic marks pass
    // -----------------------------------------------------------------------

    pub fn meas_am_lines_u32_buf(&mut self, line_count: usize) -> u32 {
        self.measure.am_lines_u32.ensure(&mut self.heap, line_count * AM_LINE_U32_STRIDE * 4)
    }

    pub fn meas_am_lines_f64_buf(&mut self, line_count: usize) -> u32 {
        self.measure.am_lines_f64.ensure(&mut self.heap, line_count * AM_LINE_F64_STRIDE * 8)
    }

    pub fn meas_am_segs_u32_buf(&mut self, seg_count: usize) -> u32 {
        self.measure.am_segs_u32.ensure(&mut self.heap, seg_count * AM_SEG_U32_STRIDE * 4)
    }

    pub fn meas_am_segs_f64_buf(&mut self, seg_count: usize) -> u32 {
        self.measure.am_segs_f64.ensure(&mut self.heap, seg_count * AM_SEG_F64_STRIDE * 8)
    }

    pub fn meas_am_process(
        &mut self,
        font_count: usize,
        text_len: usize,
        line_count: usize,
        seg_count: usize,
        num_cols: usize,
    ) -> u32 {
        let ok = {
            let f_u32 = self.measure.fonts_u32.as_slice::<u32>(&self.heap);
            let f_f64 = self.measure.fonts_f64.as_slice::<f64>(&self.heap);
            decode_fonts(f_u32, f_f64, font_count, &mut self.measure.fonts_parsed);

            let l_u32 = self.measure.am_lines_u32.as_slice::<u32>(&self.heap);
            let l_f64 = self.measure.am_lines_f64.as_slice::<f64>(&self.heap);
            let nl = line_count.min(l_u32.len() / AM_LINE_U32_STRIDE).min(l_f64.len() / AM_LINE_F64_STRIDE);
            self.measure.am_lines_parsed.clear();
            self.measure.am_lines_parsed.reserve(nl);
            for i in 0..nl {
                let uo = i * AM_LINE_U32_STRIDE;
                let fo = i * AM_LINE_F64_STRIDE;
                self.measure.am_lines_parsed.push(AmLineIn {
                    col_id: l_u32[uo],
                    align: l_u32[uo + 1] as u8,
                    flags: l_u32[uo + 2] as u8,
                    seg_start: l_u32[uo + 3],
                    seg_count: l_u32[uo + 4],
                    baseline: l_f64[fo],
                    line_x: l_f64[fo + 1],
                    block_x: l_f64[fo + 2],
                    block_w: l_f64[fo + 3],
                    start_x: l_f64[fo + 4],
                });
            }

            let s_u32 = self.measure.am_segs_u32.as_slice::<u32>(&self.heap);
            let s_f64 = self.measure.am_segs_f64.as_slice::<f64>(&self.heap);
            let ns = seg_count.min(s_u32.len() / AM_SEG_U32_STRIDE).min(s_f64.len() / AM_SEG_F64_STRIDE);
            self.measure.am_segs_parsed.clear();
            self.measure.am_segs_parsed.reserve(ns);
            for i in 0..ns {
                let uo = i * AM_SEG_U32_STRIDE;
                let fo = i * AM_SEG_F64_STRIDE;
                self.measure.am_segs_parsed.push(AmSegIn {
                    text_start: s_u32[uo],
                    text_len: s_u32[uo + 1],
                    font_slot: s_u32[uo + 2],
                    flags: s_u32[uo + 3] as u8,
                    orig_seg_idx: s_u32[uo + 4],
                    width: s_f64[fo],
                    shift: s_f64[fo + 1],
                });
            }

            let text = self.measure.u16_in.as_slice::<u16>(&self.heap);
            let tn = text_len.min(text.len());
            self.measure.am_batch.process(
                &mut self.shaping.reg,
                &mut self.measure.word_cache,
                &self.measure.fonts_parsed,
                &text[..tn],
                &self.measure.am_lines_parsed,
                &self.measure.am_segs_parsed,
                num_cols,
            )
        };
        if !ok {
            return 0;
        }
        self.measure.am_cand_u32_vec.clear();
        self.measure.am_cand_f64_vec.clear();
        self.measure.am_cand_u32_vec.reserve(self.measure.am_batch.candidates_out.len() * 4);
        self.measure.am_cand_f64_vec.reserve(self.measure.am_batch.candidates_out.len() * 5);
        for c in &self.measure.am_batch.candidates_out {
            self.measure.am_cand_u32_vec.push(c.upper_line);
            self.measure.am_cand_u32_vec.push(c.lower_line);
            self.measure.am_cand_u32_vec.push(c.upper_seg_orig);
            self.measure.am_cand_u32_vec.push(c.lower_seg_orig);
            self.measure.am_cand_f64_vec.push(c.ux0);
            self.measure.am_cand_f64_vec.push(c.ux1);
            self.measure.am_cand_f64_vec.push(c.lx0);
            self.measure.am_cand_f64_vec.push(c.lx1);
            self.measure.am_cand_f64_vec.push(c.boxes);
        }
        self.measure.am_mark_ink.write_slice(&mut self.heap, &self.measure.am_batch.mark_ink_out);
        self.measure.am_cand_u32.write_slice(&mut self.heap, &self.measure.am_cand_u32_vec);
        self.measure.am_cand_f64.write_slice(&mut self.heap, &self.measure.am_cand_f64_vec);
        1
    }

    pub fn meas_am_mark_ink_ptr(&self) -> u32 {
        self.measure.am_mark_ink.offset
    }

    pub fn meas_am_cand_count(&self) -> usize {
        self.measure.am_batch.candidates_out.len()
    }

    pub fn meas_am_cand_u32_ptr(&self) -> u32 {
        self.measure.am_cand_u32.offset
    }

    pub fn meas_am_cand_f64_ptr(&self) -> u32 {
        self.measure.am_cand_f64.offset
    }

    // -----------------------------------------------------------------------
    // Unified Rich/RTL Paragraph Measurement & Breaking
    // -----------------------------------------------------------------------

    pub fn meas_rp_stage(
        &mut self,
        font_count: usize,
        text_len: usize,
        span_count: usize,
        width_count: usize,
        avoid_count: usize,
    ) -> u32 {
        if font_count > 0 {
            self.measure.fonts_u32.ensure(&mut self.heap, font_count * FONT_U32_STRIDE * 4);
            self.measure.fonts_f64.ensure(&mut self.heap, font_count * 8);
        }
        let u16_off = self.measure.u16_in.ensure(&mut self.heap, text_len * 2);
        let spans_off = self.measure.rp_spans_u32.ensure(&mut self.heap, span_count * RP_SPAN_U32_STRIDE * 4);
        let widths_off = self.measure.rp_widths.ensure(&mut self.heap, width_count * 8);
        let indents_off = self.measure.rp_indents.ensure(&mut self.heap, width_count * 8);
        if avoid_count > 0 {
            self.measure.rp_avoid.ensure(&mut self.heap, avoid_count * 4);
        }
        let info: [u32; RP_STAGE_INFO_LEN] = [
            u16_off,
            self.measure.fonts_u32.offset,
            self.measure.fonts_f64.offset,
            spans_off,
            widths_off,
            indents_off,
            self.measure.rp_avoid.offset,
            self.measure.rp_params_u32_off,
            self.measure.rp_params_f64_off,
        ];
        self.heap.write_at(self.measure.rp_stage_info_off, &info);
        self.measure.rp_stage_info_off
    }

    pub fn meas_rp_out_info_ptr(&self) -> u32 {
        self.measure.rp_out_info_off
    }

    pub fn meas_rp_measure(&mut self, font_count: usize, text_len: usize, span_count: usize, hyphen_dict: u32) -> u32 {
        let result = {
            if font_count > 0 {
                let f_u32 = self.measure.fonts_u32.as_slice::<u32>(&self.heap);
                let f_f64 = self.measure.fonts_f64.as_slice::<f64>(&self.heap);
                decode_fonts(f_u32, f_f64, font_count, &mut self.measure.rp_fonts_parsed);
            }
            let spans_raw = self.measure.rp_spans_u32.as_slice::<u32>(&self.heap);
            let ns = span_count.min(spans_raw.len() / RP_SPAN_U32_STRIDE);
            self.measure.rp_spans_parsed.clear();
            self.measure.rp_spans_parsed.reserve(ns);
            for i in 0..ns {
                let base = i * RP_SPAN_U32_STRIDE;
                let flags = spans_raw[base + 2];
                self.measure.rp_spans_parsed.push(SpanIn {
                    start: spans_raw[base],
                    len: spans_raw[base + 1],
                    font_slot: (flags & 0xFF) as u8,
                    bold: (flags & 0x100) != 0,
                    italic: (flags & 0x200) != 0,
                });
            }
            let pu: [u32; RP_PARAMS_U32_LEN] = self.heap.read_array(self.measure.rp_params_u32_off);
            let pf: [f64; RP_PARAMS_F64_LEN] = self.heap.read_array(self.measure.rp_params_f64_off);
            let fb = pu[0];
            let widths = self.measure.rp_widths.as_slice::<f64>(&self.heap);
            let indents = self.measure.rp_indents.as_slice::<f64>(&self.heap);
            let avoid = self.measure.rp_avoid.as_slice::<u32>(&self.heap);
            let text = self.measure.u16_in.as_slice::<u16>(&self.heap);
            let wn = (pu[11] as usize).min(widths.len());
            let in_n = (pu[12] as usize).min(indents.len());
            let av_n = (pu[13] as usize).min(avoid.len());
            let tn = text_len.min(text.len());
            let dict_ref = if hyphen_dict == 0 {
                None
            } else {
                self.hyphen.dicts.get((hyphen_dict - 1) as usize).and_then(Option::as_ref)
            };
            let params = RichParams {
                fonts: &self.measure.rp_fonts_parsed,
                face_reads_script_mask: (pu[1] & 0x0F) as u8,
                widths: &widths[..wn],
                indents: &indents[..in_n],
                uniform_from: if (fb & (1 << 10)) != 0 { Some(pu[8]) } else { None },
                avoid_hyphen_at_lines: &avoid[..av_n],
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
            self.measure.rp.measure(
                &mut self.shaping.reg,
                &mut self.measure.word_cache,
                &text[..tn],
                &self.measure.rp_spans_parsed,
                &params,
            )
        };

        let l_u32 = self.measure.rp_out_lines_u32.write_slice(&mut self.heap, &self.measure.rp.out_lines_u32);
        let l_f64 = self.measure.rp_out_lines_f64.write_slice(&mut self.heap, &self.measure.rp.out_lines_f64);
        let s_u32 = self.measure.rp_out_segs_u32.write_slice(&mut self.heap, &self.measure.rp.out_segs_u32);
        let s_f64 = self.measure.rp_out_segs_f64.write_slice(&mut self.heap, &self.measure.rp.out_segs_f64);
        let text_o = self.measure.rp_out_text.write_slice(&mut self.heap, &self.measure.rp.out_text);
        let kash_o = self.measure.rp_out_kashida.write_slice(&mut self.heap, &self.measure.rp.out_kashida);
        let ord_o = self.measure.rp_out_order.write_slice(&mut self.heap, &self.measure.rp.out_order);
        let brk_o = self.measure.rp_out_breaks.write_slice(&mut self.heap, &self.measure.rp.out_breaks);

        let out_info: [u32; RP_OUT_INFO_LEN] = [
            l_u32,
            l_f64,
            s_u32,
            s_f64,
            text_o,
            kash_o,
            ord_o,
            brk_o,
            self.measure.rp.out_breaks.len() as u32,
            u32::from(self.measure.rp.out_last_line_runt),
        ];
        self.heap.write_at(self.measure.rp_out_info_off, &out_info);
        result
    }

    // -----------------------------------------------------------------------
    // CJK Horizontal & Vertical Composer
    // -----------------------------------------------------------------------

    pub fn meas_cjk_stage(
        &mut self,
        font_count: usize,
        text_len: usize,
        span_count: usize,
        measure_count: usize,
        dash_font_count: usize,
    ) -> u32 {
        if font_count > 0 && font_count != CJK_CLEAR_FONTS_SENTINEL {
            self.measure.fonts_u32.ensure(&mut self.heap, font_count * FONT_U32_STRIDE * 4);
            self.measure.fonts_f64.ensure(&mut self.heap, font_count * 8);
        }
        let u16_off = self.measure.u16_in.ensure(&mut self.heap, text_len * 2);
        let spans_off = self.measure.cjk_spans_u32.ensure(&mut self.heap, span_count * CJK_SPAN_U32_STRIDE * 4);
        let measures_off = self.measure.cjk_measures.ensure(&mut self.heap, measure_count * 8);
        let indents_off = self.measure.cjk_indents.ensure(&mut self.heap, measure_count * 8);
        if dash_font_count > 0 {
            self.measure.cjk_dash_f64.ensure(&mut self.heap, dash_font_count * CJK_DASH_F64_STRIDE * 8);
        }
        let info: [u32; CJK_STAGE_INFO_LEN] = [
            u16_off,
            self.measure.fonts_u32.offset,
            self.measure.fonts_f64.offset,
            spans_off,
            measures_off,
            indents_off,
            self.measure.cjk_dash_f64.offset,
            self.measure.cjk_params_u32_off,
            self.measure.cjk_params_f64_off,
        ];
        self.heap.write_at(self.measure.cjk_stage_info_off, &info);
        self.measure.cjk_stage_info_off
    }

    pub fn meas_cjk_out_info_ptr(&self) -> u32 {
        self.measure.cjk_out_info_off
    }

    pub fn meas_cjk_compose(&mut self, font_count: usize, text_len: usize, span_count: usize) -> u32 {
        let result = {
            if font_count == CJK_CLEAR_FONTS_SENTINEL {
                self.measure.cjk_fonts_parsed.clear();
            } else if font_count > 0 {
                let f_u32 = self.measure.fonts_u32.as_slice::<u32>(&self.heap);
                let f_f64 = self.measure.fonts_f64.as_slice::<f64>(&self.heap);
                decode_fonts(f_u32, f_f64, font_count, &mut self.measure.cjk_fonts_parsed);
            }

            let spans_raw = self.measure.cjk_spans_u32.as_slice::<u32>(&self.heap);
            let ns = span_count.min(spans_raw.len() / CJK_SPAN_U32_STRIDE);
            self.measure.cjk_spans_parsed.clear();
            self.measure.cjk_spans_parsed.reserve(ns);
            for i in 0..ns {
                let base = i * CJK_SPAN_U32_STRIDE;
                let flags = spans_raw[base + 2];
                self.measure.cjk_spans_parsed.push(CjkSpanIn {
                    start: spans_raw[base],
                    len: spans_raw[base + 1],
                    font_slot: (flags & 0xFF) as u8,
                    bold: (flags & (1 << 8)) != 0,
                    italic: (flags & (1 << 9)) != 0,
                    caption_label: (flags & (1 << 10)) != 0,
                    inserted: (flags & (1 << 11)) != 0,
                    orient: ((flags >> 12) & 0x3) as u8,
                    style_key: spans_raw[base + 3],
                });
            }

            let pu: [u32; CJK_PARAMS_U32_LEN] = self.heap.read_array(self.measure.cjk_params_u32_off);
            let pf: [f64; CJK_PARAMS_F64_LEN] = self.heap.read_array(self.measure.cjk_params_f64_off);
            let fb = pu[0];
            let packed = pu[1];
            let measures = self.measure.cjk_measures.as_slice::<f64>(&self.heap);
            let indents = self.measure.cjk_indents.as_slice::<f64>(&self.heap);
            let dash_f64 = self.measure.cjk_dash_f64.as_slice::<f64>(&self.heap);
            let text = self.measure.u16_in.as_slice::<u16>(&self.heap);
            let measure_count = (pu[5] as usize).min(measures.len()).min(indents.len());
            let dash_count = (pu[6] as usize).min(dash_f64.len() / CJK_DASH_F64_STRIDE);
            let dash_mask = pu[7];

            self.measure.cjk_dash_parsed.clear();
            self.measure.cjk_dash_parsed.reserve(dash_count);
            for i in 0..dash_count {
                let db = i * CJK_DASH_F64_STRIDE;
                let dm = (dash_mask >> (i * 4)) & 0xF;
                self.measure.cjk_dash_parsed.push(CjkDashMetrics {
                    em: dash_f64[db],
                    central_baseline: dash_f64[db + 1],
                    em_has_ink: (dm & 1) != 0,
                    em_ink_start: dash_f64[db + 2],
                    em_ink_end: dash_f64[db + 3],
                    em_has_box: (dm & 2) != 0,
                    em_box_ascent: dash_f64[db + 4],
                    em_box_descent: dash_f64[db + 5],
                    bar_has_ink: (dm & 4) != 0,
                    bar_ink_start: dash_f64[db + 6],
                    bar_ink_end: dash_f64[db + 7],
                    bar_has_box: (dm & 8) != 0,
                    bar_box_ascent: dash_f64[db + 8],
                    bar_box_descent: dash_f64[db + 9],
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

            let tn = text_len.min(text.len());
            let params = CjkParams {
                fonts: &self.measure.cjk_fonts_parsed,
                dash_metrics: &self.measure.cjk_dash_parsed,
                measures: &measures[..measure_count],
                indents: &indents[..measure_count],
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

            self.measure.cjk.compose(
                &mut self.shaping.reg,
                &mut self.measure.word_cache,
                &text[..tn],
                &self.measure.cjk_spans_parsed,
                &params,
            )
        };

        let l_u32 = self.measure.cjk_out_lines_u32.write_slice(&mut self.heap, &self.measure.cjk.out.lines_u32);
        let l_f64 = self.measure.cjk_out_lines_f64.write_slice(&mut self.heap, &self.measure.cjk.out.lines_f64);
        let s_u32 = self.measure.cjk_out_segs_u32.write_slice(&mut self.heap, &self.measure.cjk.out.segs_u32);
        let s_f64 = self.measure.cjk_out_segs_f64.write_slice(&mut self.heap, &self.measure.cjk.out.segs_f64);
        let txt_o = self.measure.cjk_out_text.write_slice(&mut self.heap, &self.measure.cjk.out.out_text);

        let out_info: [u32; CJK_OUT_INFO_LEN] = [l_u32, l_f64, s_u32, s_f64, txt_o];
        self.heap.write_at(self.measure.cjk_out_info_off, &out_info);
        result
    }
}
