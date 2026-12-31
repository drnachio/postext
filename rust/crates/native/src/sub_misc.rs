//! Line breaking, BiDi, 3D color LUT (with Rayon), compression/PKZIP,
//! hyphenation, kashida, WOFF2, and SEA word segmentation over [`NativeEngine`].

use postext_bidi::{Isolate, line_levels, resolve_classes, resolve_paragraph, visual_order};
use postext_colorlut::AxisTable;
use postext_compress::{CompressError, ZipEntryInput, deflate_raw, inflate_raw, unzip, unzlib, zip, zlib};
use postext_hyphen::HyphenDict;
use postext_kashida::find_kashida_points;
use postext_linebreak::{ItemKind, Items, LoosenessMode};
use postext_wordseg::WordSegDict;

use crate::engine::{LbCtx, NativeEngine};
use crate::parallel::{proof_rgba_parallel, separate_rgba_parallel};

const ITEM_STRIDE: usize = 9;
const EDGE_ROWS: usize = 9;

impl NativeEngine {
    // -----------------------------------------------------------------------
    // Line breaking (lb_*)
    // -----------------------------------------------------------------------

    pub fn lb_new(&mut self) -> u32 {
        for (i, slot) in self.lb.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(LbCtx::new());
                return (i + 1) as u32;
            }
        }
        self.lb.push(Some(LbCtx::new()));
        self.lb.len() as u32
    }

    pub fn lb_free(&mut self, handle: u32) {
        if handle == 0 {
            return;
        }
        let idx = (handle - 1) as usize;
        if let Some(Some(mut ctx)) = self.lb.get_mut(idx).map(Option::take) {
            ctx.staged_items.release(&mut self.heap);
            ctx.staged_widths.release(&mut self.heap);
            ctx.staged_avoid.release(&mut self.heap);
            ctx.staged_fixed.release(&mut self.heap);
            ctx.staged_edges.release(&mut self.heap);
            ctx.breaks.release(&mut self.heap);
        }
    }

    fn lb_ctx_mut(&mut self, handle: u32) -> Option<&mut LbCtx> {
        if handle == 0 {
            return None;
        }
        self.lb.get_mut((handle - 1) as usize).and_then(Option::as_mut)
    }

    pub fn lb_items(&mut self, handle: u32, count: usize) -> u32 {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get_mut(idx) else {
            return 0;
        };
        ctx.staged_items.ensure(&mut self.heap, count * ITEM_STRIDE * 8)
    }

    pub fn lb_widths(&mut self, handle: u32, count: usize) -> u32 {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get_mut(idx) else {
            return 0;
        };
        ctx.staged_widths.ensure(&mut self.heap, count * 8)
    }

    pub fn lb_avoid(&mut self, handle: u32, count: usize) -> u32 {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get_mut(idx) else {
            return 0;
        };
        ctx.staged_avoid.ensure(&mut self.heap, count * 4)
    }

    pub fn lb_fixed(&mut self, handle: u32, count: usize) -> u32 {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get_mut(idx) else {
            return 0;
        };
        ctx.staged_fixed.ensure(&mut self.heap, count * 4)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn lb_set_options(
        &mut self,
        handle: u32,
        uniform_from: i32,
        normal_space_width: f64,
        max_stretch_ratio: f64,
        consecutive_hyphen_demerit: f64,
        fitness_class_demerit: f64,
        runt_penalty: f64,
        runt_min_width: f64,
        looseness: i32,
        tracking_per_char: f64,
        ragged_stretch: f64,
        hyphenation_zone: f64,
        flags: u32,
    ) {
        let Some(ctx) = self.lb_ctx_mut(handle) else {
            return;
        };
        let o = &mut ctx.options;
        o.uniform_from = (uniform_from >= 0).then_some(uniform_from as u32);
        o.normal_space_width = normal_space_width;
        o.max_stretch_ratio = max_stretch_ratio;
        o.consecutive_hyphen_demerit = consecutive_hyphen_demerit;
        o.fitness_class_demerit = fitness_class_demerit;
        o.runt_penalty = runt_penalty;
        o.runt_min_width = runt_min_width;
        o.runt_graded = flags & 1 != 0;
        o.looseness = looseness;
        o.looseness_mode = if flags & 2 != 0 { LoosenessMode::Single } else { LoosenessMode::TwoPass };
        o.tracking_per_char = tracking_per_char;
        o.ragged_stretch = ragged_stretch;
        o.hyphenation_zone = (hyphenation_zone >= 0.0).then_some(hyphenation_zone);
    }

    pub fn lb_set_stacks(&mut self, handle: u32, on: u32, demerits: f64) {
        if let Some(ctx) = self.lb_ctx_mut(handle) {
            ctx.options.rules.stack_demerits = (on != 0).then_some(demerits);
        }
    }

    pub fn lb_set_hyphen_rules(
        &mut self,
        handle: u32,
        ladder_run: u32,
        ladder_demerits: f64,
        last_word_demerits: f64,
        extra_hyphen_penalty: f64,
    ) {
        if let Some(ctx) = self.lb_ctx_mut(handle) {
            let r = &mut ctx.options.rules;
            r.ladder_run = ladder_run;
            r.ladder_demerits = if ladder_run > 0 { ladder_demerits } else { 0.0 };
            r.last_word_demerits = last_word_demerits;
            r.extra_hyphen_penalty = extra_hyphen_penalty;
        }
    }

    pub fn lb_edges(&mut self, handle: u32, count: usize) -> u32 {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get_mut(idx) else {
            return 0;
        };
        ctx.staged_edges.ensure(&mut self.heap, EDGE_ROWS * (count + 1) * 4)
    }

    pub fn lb_break(&mut self, handle: u32) -> usize {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get_mut(idx) else {
            return 0;
        };
        let rows = ctx.staged_items.as_slice::<f64>(&self.heap);
        unstage_items(rows, &mut ctx.items);
        let widths = ctx.staged_widths.as_slice::<f64>(&self.heap);
        ctx.options.widths.clear();
        ctx.options.widths.extend_from_slice(widths);
        let avoid = ctx.staged_avoid.as_slice::<u32>(&self.heap);
        ctx.options.avoid_hyphen_at_lines.clear();
        ctx.options.avoid_hyphen_at_lines.extend_from_slice(avoid);
        let fixed = ctx.staged_fixed.as_slice::<u32>(&self.heap);
        ctx.options.fixed_breaks.clear();
        ctx.options.fixed_breaks.extend_from_slice(fixed);
        if ctx.options.rules.stack_demerits.is_some() {
            let row = ctx.items.len() + 1;
            let e = ctx.staged_edges.as_slice::<u32>(&self.heap);
            if e.len() >= EDGE_ROWS * row {
                let r = &mut ctx.options.rules;
                let dests = [
                    &mut r.end_word,
                    &mut r.end_chars,
                    &mut r.end_word_reach,
                    &mut r.end_chars_reach,
                    &mut r.start_word,
                    &mut r.start_chars,
                    &mut r.start_word_reach,
                    &mut r.start_chars_reach,
                    &mut r.offset,
                ];
                for (k, dst) in dests.into_iter().enumerate() {
                    dst.clear();
                    dst.extend_from_slice(&e[k * row..(k + 1) * row]);
                }
            }
        }
        let breaks = ctx.breaker.breakpoints(&ctx.items, &ctx.options).to_vec();
        let len = breaks.len();
        ctx.breaks.write_slice(&mut self.heap, &breaks);
        len
    }

    pub fn lb_breaks(&self, handle: u32) -> u32 {
        let Some(idx) = handle.checked_sub(1).map(|v| v as usize) else {
            return 0;
        };
        let Some(Some(ctx)) = self.lb.get(idx) else {
            return 0;
        };
        ctx.breaks.offset
    }

    // -----------------------------------------------------------------------
    // BiDi (bidi_*)
    // -----------------------------------------------------------------------

    pub fn bidi_text_buf(&mut self, len: usize) -> u32 {
        self.bidi.text.ensure(&mut self.heap, len * 2)
    }

    pub fn bidi_isolates_buf(&mut self, count: usize) -> u32 {
        self.bidi.isolates_raw.ensure(&mut self.heap, count * 3 * 4)
    }

    pub fn bidi_resolve(&mut self, text_len: usize, base_level: i32, isolates_count: usize, arabic_lead: u32) -> u32 {
        let text = self.bidi.text.as_slice::<u16>(&self.heap);
        let n = text_len.min(text.len());
        let iso_raw = self.bidi.isolates_raw.as_slice::<u32>(&self.heap);
        self.bidi.isolates.clear();
        let max_iso = isolates_count.min(iso_raw.len() / 3);
        for k in 0..max_iso {
            let base = k * 3;
            self.bidi.isolates.push(Isolate {
                start: iso_raw[base],
                end: iso_raw[base + 1],
                rtl: iso_raw[base + 2] != 0,
            });
        }
        let bl = base_level.clamp(-1, 1) as i8;
        let par = resolve_paragraph(
            &text[..n],
            bl,
            &self.bidi.isolates,
            arabic_lead != 0,
            &mut self.bidi.work,
            &mut self.bidi.classes_vec,
            &mut self.bidi.levels_vec,
        );
        self.bidi.classes.write_slice(&mut self.heap, &self.bidi.classes_vec);
        self.bidi.levels.write_slice(&mut self.heap, &self.bidi.levels_vec);
        u32::from(par)
    }

    pub fn bidi_classes_in_buf(&mut self, len: usize) -> u32 {
        self.bidi.classes.ensure(&mut self.heap, len)
    }

    pub fn bidi_levels_in_buf(&mut self, len: usize) -> u32 {
        self.bidi.levels.ensure(&mut self.heap, len)
    }

    pub fn bidi_resolve_classes(&mut self, len: usize, base_level: i32, arabic_lead: u32) -> u32 {
        let classes = self.bidi.classes.as_slice::<u8>(&self.heap);
        let n = len.min(classes.len());
        let bl = base_level.clamp(-1, 1) as i8;
        let par = resolve_classes(
            &classes[..n],
            bl,
            None,
            None,
            arabic_lead != 0,
            &mut self.bidi.work,
            &mut self.bidi.levels_vec,
        );
        self.bidi.levels.write_slice(&mut self.heap, &self.bidi.levels_vec);
        u32::from(par)
    }

    pub fn bidi_levels_ptr(&self) -> u32 {
        self.bidi.levels.offset
    }

    pub fn bidi_classes_ptr(&self) -> u32 {
        self.bidi.classes.offset
    }

    pub fn bidi_line_levels(&mut self, par_level: u32, start: usize, end: usize) -> usize {
        let levels = self.bidi.levels.as_slice::<u8>(&self.heap);
        let classes = self.bidi.classes.as_slice::<u8>(&self.heap);
        line_levels(par_level as u8, levels, classes, start, end, &mut self.bidi.line_vec);
        let len = self.bidi.line_vec.len();
        self.bidi.line_out.write_slice(&mut self.heap, &self.bidi.line_vec);
        len
    }

    pub fn bidi_line_levels_ptr(&self) -> u32 {
        self.bidi.line_out.offset
    }

    pub fn bidi_visual_order(&mut self, len: usize, start: usize, end: usize) -> usize {
        let levels = self.bidi.levels.as_slice::<u8>(&self.heap);
        let n = len.min(levels.len());
        visual_order(&levels[..n], start, end, &mut self.bidi.order_vec);
        let count = self.bidi.order_vec.len();
        self.bidi.order_out.write_slice(&mut self.heap, &self.bidi.order_vec);
        count
    }

    pub fn bidi_order_ptr(&self) -> u32 {
        self.bidi.order_out.offset
    }

    // -----------------------------------------------------------------------
    // 3D Color LUT (cl_*, Rayon-accelerated for large pixel buffers)
    // -----------------------------------------------------------------------

    pub fn cl_gray_dot_value(&self, y: f64, solid: f64, gain: f64) -> u32 {
        u32::from(postext_colorlut::gray_dot_value(y, solid, gain))
    }

    pub fn cl_lut_buf(&mut self, len: usize) -> u32 {
        self.colorlut.lut.ensure(&mut self.heap, len * 4)
    }

    pub fn cl_set_lut(&mut self, size: usize, channels: usize) -> u32 {
        let required = size.checked_mul(size).and_then(|v| v.checked_mul(size)).and_then(|v| v.checked_mul(channels));
        let Some(req) = required else {
            return 0;
        };
        let lut_len = self.colorlut.lut.elem_len::<f32>();
        if size < 2 || (channels != 3 && channels != 4) || lut_len < req {
            return 0;
        }
        if self.colorlut.lut_size != size || self.colorlut.table.is_none() {
            self.colorlut.table = Some(AxisTable::build(size));
        }
        self.colorlut.lut_size = size;
        self.colorlut.lut_channels = channels;
        1
    }

    pub fn cl_rgba_buf(&mut self, len_bytes: usize) -> u32 {
        self.colorlut.rgba.ensure(&mut self.heap, len_bytes)
    }

    pub fn cl_out_ptr(&self) -> u32 {
        self.colorlut.out.offset
    }

    pub fn cl_alpha_ptr(&self) -> u32 {
        self.colorlut.alpha.offset
    }

    pub fn cl_separate_rgba(&mut self, pixels: usize, flatten_alpha: u32) -> u32 {
        if self.colorlut.lut_channels != 4 || self.colorlut.lut_size < 2 {
            return 0;
        }
        let Some(table) = self.colorlut.table.as_ref() else {
            return 0;
        };
        let rgba_len = self.colorlut.rgba.elem_len::<u8>();
        let n = pixels.min(rgba_len / 4);
        let bytes = n * 4;
        let flatten = flatten_alpha != 0;
        let mut out_buf = vec![0u8; bytes];
        let mut alpha_buf = if flatten { Vec::new() } else { vec![255u8; n] };
        let lut = self.colorlut.lut.as_slice::<f32>(&self.heap);
        let rgba = &self.colorlut.rgba.as_slice::<u8>(&self.heap)[..bytes];
        let has_alpha = if flatten {
            separate_rgba_parallel(lut, self.colorlut.lut_size, table, rgba, true, &mut out_buf, None, 0)
        } else {
            separate_rgba_parallel(
                lut,
                self.colorlut.lut_size,
                table,
                rgba,
                false,
                &mut out_buf,
                Some(&mut alpha_buf),
                0,
            )
        };
        self.colorlut.out.write_slice(&mut self.heap, &out_buf);
        if !flatten {
            self.colorlut.alpha.write_slice(&mut self.heap, &alpha_buf);
        }
        u32::from(has_alpha)
    }

    pub fn cl_proof_rgba(&mut self, pixels: usize) -> u32 {
        if self.colorlut.lut_channels != 3 || self.colorlut.lut_size < 2 {
            return 0;
        }
        let Some(table) = self.colorlut.table.as_ref() else {
            return 0;
        };
        let rgba_len = self.colorlut.rgba.elem_len::<u8>();
        let n = pixels.min(rgba_len / 4);
        let bytes = n * 4;
        let mut out_buf = vec![0u8; bytes];
        let lut = self.colorlut.lut.as_slice::<f32>(&self.heap);
        let rgba = &self.colorlut.rgba.as_slice::<u8>(&self.heap)[..bytes];
        proof_rgba_parallel(lut, self.colorlut.lut_size, table, rgba, &mut out_buf, 0);
        self.colorlut.out.write_slice(&mut self.heap, &out_buf);
        1
    }

    // -----------------------------------------------------------------------
    // Compression / PKZIP (cmp_*)
    // -----------------------------------------------------------------------

    pub fn cmp_in_buf(&mut self, len: usize) -> u32 {
        self.compress.input.ensure(&mut self.heap, len)
    }

    pub fn cmp_out_ptr(&self) -> u32 {
        self.compress.output.offset
    }

    pub fn cmp_out_len(&self) -> usize {
        self.compress.output.len as usize
    }

    pub fn cmp_last_err(&self) -> u32 {
        self.compress.last_err
    }

    fn cmp_set_result(&mut self, res: Result<Vec<u8>, CompressError>) -> u32 {
        match res {
            Ok(bytes) => {
                self.compress.output.write_slice(&mut self.heap, &bytes);
                self.compress.last_err = 0;
                1
            }
            Err(err) => {
                self.compress.output.len = 0;
                self.compress.last_err = err.code();
                0
            }
        }
    }

    pub fn cmp_inflate_raw(&mut self, in_len: usize, max_out: usize) -> u32 {
        let input = self.compress.input.as_slice::<u8>(&self.heap);
        let n = in_len.min(input.len());
        let res = inflate_raw(&input[..n], max_out);
        self.cmp_set_result(res)
    }

    pub fn cmp_deflate_raw(&mut self, in_len: usize, level: u32) -> u32 {
        let input = self.compress.input.as_slice::<u8>(&self.heap);
        let n = in_len.min(input.len());
        let out = deflate_raw(&input[..n], level.min(9) as u8);
        self.compress.output.write_slice(&mut self.heap, &out);
        self.compress.last_err = 0;
        1
    }

    pub fn cmp_unzlib(&mut self, in_len: usize, max_out: usize) -> u32 {
        let input = self.compress.input.as_slice::<u8>(&self.heap);
        let n = in_len.min(input.len());
        let res = unzlib(&input[..n], max_out);
        self.cmp_set_result(res)
    }

    pub fn cmp_zlib(&mut self, in_len: usize, level: u32) -> u32 {
        let input = self.compress.input.as_slice::<u8>(&self.heap);
        let n = in_len.min(input.len());
        let out = zlib(&input[..n], level.min(9) as u8);
        self.compress.output.write_slice(&mut self.heap, &out);
        self.compress.last_err = 0;
        1
    }

    pub fn cmp_zip(&mut self, in_len: usize) -> u32 {
        let res: Result<Vec<u8>, CompressError> = (|| {
            let input = self.compress.input.as_slice::<u8>(&self.heap);
            let n = in_len.min(input.len());
            let buf = &input[..n];
            let count = read_u32_le(buf, 0).ok_or(CompressError::InvalidZip)?;
            let mut pos = 4usize;
            let mut entries = Vec::with_capacity(count as usize);
            for _ in 0..count {
                let name_len = read_u32_le(buf, pos).ok_or(CompressError::InvalidZip)? as usize;
                let data_len = read_u32_le(buf, pos + 4).ok_or(CompressError::InvalidZip)? as usize;
                let level = *buf.get(pos + 8).ok_or(CompressError::InvalidZip)?;
                let dos_time = read_u16_le(buf, pos + 10).ok_or(CompressError::InvalidZip)?;
                let dos_date = read_u16_le(buf, pos + 12).ok_or(CompressError::InvalidZip)?;
                let name_start = pos + 14;
                let data_start = name_start.checked_add(name_len).ok_or(CompressError::InvalidZip)?;
                let next_pos = data_start.checked_add(data_len).ok_or(CompressError::InvalidZip)?;
                if next_pos > buf.len() {
                    return Err(CompressError::InvalidZip);
                }
                entries.push(ZipEntryInput {
                    name: &buf[name_start..data_start],
                    data: &buf[data_start..next_pos],
                    level,
                    dos_time,
                    dos_date,
                });
                pos = next_pos;
            }
            Ok(zip(&entries))
        })();
        self.cmp_set_result(res)
    }

    pub fn cmp_unzip(&mut self, in_len: usize, max_out: usize) -> u32 {
        let res: Result<Vec<u8>, CompressError> = (|| {
            let input = self.compress.input.as_slice::<u8>(&self.heap);
            let n = in_len.min(input.len());
            let entries = unzip(&input[..n], max_out)?;
            let mut total = 4usize;
            for e in &entries {
                total += 8 + e.name.len() + e.data.len();
            }
            let mut out = Vec::with_capacity(total);
            out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
            for e in entries {
                out.extend_from_slice(&(e.name.len() as u32).to_le_bytes());
                out.extend_from_slice(&(e.data.len() as u32).to_le_bytes());
                out.extend_from_slice(&e.name);
                out.extend_from_slice(&e.data);
            }
            Ok(out)
        })();
        self.cmp_set_result(res)
    }

    // -----------------------------------------------------------------------
    // TeX/Liang Hyphenation (hy_*)
    // -----------------------------------------------------------------------

    pub fn hy_buf(&mut self, len: usize) -> u32 {
        self.hyphen.raw.ensure(&mut self.heap, len)
    }

    pub fn hy_load(&mut self, ptr: u32, len: usize) -> u32 {
        let bytes = if len == 0 { &[] } else { self.heap.slice_u8(ptr, len) };
        let Ok(text) = std::str::from_utf8(bytes) else {
            return 0;
        };
        let dict = HyphenDict::from_patterns(text);
        for (i, slot) in self.hyphen.dicts.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(dict);
                return (i + 1) as u32;
            }
        }
        self.hyphen.dicts.push(Some(dict));
        self.hyphen.dicts.len() as u32
    }

    pub fn hy_free(&mut self, handle: u32) {
        if handle > 0
            && let Some(slot) = self.hyphen.dicts.get_mut((handle - 1) as usize)
        {
            *slot = None;
        }
    }

    pub fn hy_word_buf(&mut self, len: usize) -> u32 {
        let off = self.hyphen.word.ensure(&mut self.heap, (len + 2) * 2);
        let slice = self.hyphen.word.as_mut_slice::<u16>(&mut self.heap);
        slice[0] = b'_' as u16;
        slice[len + 1] = b'_' as u16;
        off + 2
    }

    pub fn hy_hyphenate(&mut self, handle: u32, word_len: usize, left_min: u32, right_min: u32) -> usize {
        if handle == 0 {
            return 0;
        }
        let Some(Some(dict)) = self.hyphen.dicts.get((handle - 1) as usize) else {
            return 0;
        };
        let word = self.hyphen.word.as_slice::<u16>(&self.heap);
        if word.len() < word_len + 2 {
            return 0;
        }
        let count = dict.hyphenate_padded(
            &word[..word_len + 2],
            left_min as usize,
            right_min as usize,
            &mut self.hyphen.points,
            &mut self.hyphen.breaks_vec,
        );
        self.hyphen.breaks.write_slice(&mut self.heap, &self.hyphen.breaks_vec[..count]);
        count
    }

    pub fn hy_breaks_ptr(&self) -> u32 {
        self.hyphen.breaks.offset
    }

    // -----------------------------------------------------------------------
    // Arabic Kashida (ka_*)
    // -----------------------------------------------------------------------

    pub fn ka_text_buf(&mut self, len: usize) -> u32 {
        self.kashida.text.ensure(&mut self.heap, len * 2)
    }

    pub fn ka_find_points(&mut self, text_len: usize, preset_id: u32) -> usize {
        let text = self.kashida.text.as_slice::<u16>(&self.heap);
        let n = text_len.min(text.len());
        find_kashida_points(&text[..n], preset_id, &mut self.kashida.work, &mut self.kashida.points);
        self.kashida.out_vec.clear();
        self.kashida.out_vec.reserve(self.kashida.points.len() * 3);
        for p in &self.kashida.points {
            self.kashida.out_vec.push(p.offset);
            self.kashida.out_vec.push(p.index);
            self.kashida.out_vec.push(u32::from(p.priority));
        }
        let count = self.kashida.points.len();
        self.kashida.out_raw.write_slice(&mut self.heap, &self.kashida.out_vec);
        count
    }

    pub fn ka_out_ptr(&self) -> u32 {
        self.kashida.out_raw.offset
    }

    // -----------------------------------------------------------------------
    // WOFF2 Decompression (woff2_*)
    // -----------------------------------------------------------------------

    pub fn woff2_in_buf(&mut self, len: usize) -> u32 {
        self.woff2.input.ensure(&mut self.heap, len)
    }

    pub fn woff2_decompress(&mut self, len: usize) -> usize {
        let input = self.woff2.input.as_slice::<u8>(&self.heap);
        let n = len.min(input.len());
        match wuff::decompress_woff2(&input[..n]) {
            Ok(bytes) => {
                let out_len = bytes.len();
                self.woff2.output.write_slice(&mut self.heap, &bytes);
                out_len
            }
            Err(_) => {
                self.woff2.output.len = 0;
                0
            }
        }
    }

    pub fn woff2_out_ptr(&self) -> u32 {
        self.woff2.output.offset
    }

    pub fn woff2_clear(&mut self) {
        self.woff2.input.release(&mut self.heap);
        self.woff2.output.release(&mut self.heap);
    }

    // -----------------------------------------------------------------------
    // SEA Word Segmentation (ws_*)
    // -----------------------------------------------------------------------

    pub fn ws_alpha_buf(&mut self, len: usize) -> u32 {
        self.wordseg.alpha.ensure(&mut self.heap, len * 2)
    }

    pub fn ws_words_buf(&mut self, len: usize) -> u32 {
        self.wordseg.words.ensure(&mut self.heap, len)
    }

    pub fn ws_load(&mut self, alpha_len: usize, prefix: u32, words_len: usize, longest: u32) -> u32 {
        let dict = {
            let alpha = self.wordseg.alpha.as_slice::<u16>(&self.heap);
            let words = self.wordseg.words.as_slice::<u8>(&self.heap);
            WordSegDict::from_packed(
                &alpha[..alpha_len.min(alpha.len())],
                prefix as usize,
                &words[..words_len.min(words.len())],
                longest as usize,
            )
        };
        self.wordseg.words.release(&mut self.heap);
        for (i, slot) in self.wordseg.dicts.iter_mut().enumerate() {
            if slot.is_none() {
                *slot = Some(dict);
                return (i + 1) as u32;
            }
        }
        self.wordseg.dicts.push(Some(dict));
        self.wordseg.dicts.len() as u32
    }

    pub fn ws_free(&mut self, handle: u32) {
        if handle > 0
            && let Some(slot) = self.wordseg.dicts.get_mut((handle - 1) as usize)
        {
            *slot = None;
        }
    }

    pub fn ws_text_buf(&mut self, len: usize) -> u32 {
        self.wordseg.text.ensure(&mut self.heap, len * 2)
    }

    pub fn ws_segment(&mut self, handle: u32, len: usize) -> usize {
        if handle == 0 {
            return 0;
        }
        let Some(Some(dict)) = self.wordseg.dicts.get((handle - 1) as usize) else {
            return 0;
        };
        let text = self.wordseg.text.as_slice::<u16>(&self.heap);
        let n = len.min(text.len());
        let count = dict.segment(&text[..n], &mut self.wordseg.work, &mut self.wordseg.breaks_vec);
        self.wordseg.breaks.write_slice(&mut self.heap, &self.wordseg.breaks_vec[..count]);
        count
    }

    pub fn ws_breaks_ptr(&self) -> u32 {
        self.wordseg.breaks.offset
    }
}

fn unstage_items(rows: &[f64], items: &mut Items) {
    items.clear();
    for r in rows.as_chunks::<ITEM_STRIDE>().0 {
        let kind = match r[0] as u8 {
            0 => ItemKind::Box,
            1 => ItemKind::Glue,
            _ => ItemKind::Penalty,
        };
        items.push(kind, r[1], r[2], r[3], r[4], r[5] as u8, r[6], r[7], r[8]);
    }
}

fn read_u16_le(buf: &[u8], pos: usize) -> Option<u16> {
    let slice = buf.get(pos..pos + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(buf: &[u8], pos: usize) -> Option<u32> {
    let slice = buf.get(pos..pos + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}
