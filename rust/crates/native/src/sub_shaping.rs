//! OpenType shaping, metrics, outlines, and colour glyph painting (`shp_*`)
//! over [`NativeEngine`].

use std::sync::Arc;

use postext_shaping::{BufferClusterLevel, BufferFlags, Direction, Variation, script_from_tag, ttf_parser::Tag};

use crate::engine::NativeEngine;

#[inline]
pub fn decode_dir(dir: u32) -> Direction {
    match dir {
        1 => Direction::RightToLeft,
        2 => Direction::TopToBottom,
        3 => Direction::BottomToTop,
        _ => Direction::LeftToRight,
    }
}

impl NativeEngine {
    pub fn shp_bytes_buf(&mut self, len: usize) -> u32 {
        self.shaping.bytes_in.ensure(&mut self.heap, len)
    }

    pub fn shp_text_buf(&mut self, len: usize) -> u32 {
        self.shaping.text_u16.ensure(&mut self.heap, len * 2)
    }

    pub fn shp_classes_buf(&mut self, len: usize) -> u32 {
        self.shaping.classes.ensure(&mut self.heap, len)
    }

    pub fn shp_tags_buf(&mut self, len: usize) -> u32 {
        self.shaping.tags_u32.ensure(&mut self.heap, len * 4)
    }

    pub fn shp_u32_vals_buf(&mut self, len: usize) -> u32 {
        self.shaping.vals_u32.ensure(&mut self.heap, len * 4)
    }

    pub fn shp_f32_vals_buf(&mut self, len: usize) -> u32 {
        self.shaping.vals_f32.ensure(&mut self.heap, len * 4)
    }

    pub fn shp_ranges_buf(&mut self, len: usize) -> u32 {
        self.shaping.ranges_u32.ensure(&mut self.heap, len * 4)
    }

    pub fn shp_cps_buf(&mut self, len: usize) -> u32 {
        self.shaping.cps_u32.ensure(&mut self.heap, len * 4)
    }

    pub fn shp_create_face(&mut self, len: usize, face_index: u32) -> u32 {
        let bytes = self.shaping.bytes_in.as_slice::<u8>(&self.heap);
        let n = len.min(bytes.len());
        let owned = bytes[..n].to_vec();
        let arc: Arc<[u8]> = Arc::from(owned.as_slice());
        let id = self.shaping.reg.create_face(owned, face_index);
        if id != 0 {
            self.shaping.store.record_face(id, arc, face_index);
        }
        id
    }

    pub fn shp_destroy_face(&mut self, face_id: u32) {
        self.shaping.reg.destroy_face(face_id);
        self.shaping.store.destroy_face(face_id);
    }

    pub fn shp_face_upem(&self, face_id: u32) -> u32 {
        self.shaping.reg.face_upem(face_id)
    }

    pub fn shp_create_font(&mut self, face_id: u32) -> u32 {
        let id = self.shaping.reg.create_font(face_id);
        if id != 0 {
            self.shaping.store.record_font(id, face_id);
        }
        id
    }

    pub fn shp_destroy_font(&mut self, font_id: u32) {
        self.shaping.reg.destroy_font(font_id);
        self.shaping.store.destroy_font(font_id);
    }

    pub fn shp_set_variations(&mut self, font_id: u32, count: usize) -> u32 {
        let tags = self.shaping.tags_u32.as_slice::<u32>(&self.heap);
        let vals = self.shaping.vals_f32.as_slice::<f32>(&self.heap);
        let n = count.min(tags.len()).min(vals.len());
        let vars: Vec<Variation> = (0..n).map(|i| Variation { tag: Tag(tags[i]), value: vals[i] }).collect();
        let raw_pairs: Vec<(u32, f32)> = (0..n).map(|i| (tags[i], vals[i])).collect();
        let ok = self.shaping.reg.set_variations(font_id, &vars);
        if ok {
            self.shaping.store.record_variations(font_id, &raw_pairs);
        }
        u32::from(ok)
    }

    pub fn shp_intern_language(&mut self, len: usize) -> u32 {
        let bytes = self.shaping.bytes_in.as_slice::<u8>(&self.heap);
        let n = len.min(bytes.len());
        match core::str::from_utf8(&bytes[..n]) {
            Ok(tag) => {
                let tag_owned = tag.to_owned();
                let id = self.shaping.reg.intern_language(&tag_owned);
                if id != 0 {
                    self.shaping.store.record_language(id, &tag_owned);
                }
                id
            }
            Err(_) => 0,
        }
    }

    pub fn shp_intern_features(&mut self, count: usize) -> u32 {
        let tags = self.shaping.tags_u32.as_slice::<u32>(&self.heap);
        let vals = self.shaping.vals_u32.as_slice::<u32>(&self.heap);
        let n = count.min(tags.len()).min(vals.len());
        let pairs: Vec<(u32, u32)> = (0..n).map(|i| (tags[i], vals[i])).collect();
        let id = self.shaping.reg.intern_features(&pairs);
        if id != 0 {
            self.shaping.store.record_features(id, &pairs);
        }
        id
    }

    pub fn shp_has_glyph(&self, font_id: u32, cp: u32) -> u32 {
        u32::from(self.shaping.reg.has_glyph(font_id, cp))
    }

    pub fn shp_cmap_batch(&mut self, face_id: u32, count: usize) -> usize {
        let n = {
            let cps = self.shaping.cps_u32.as_slice::<u32>(&self.heap);
            let n = count.min(cps.len());
            self.shaping.cmap_vec.resize(n, 0);
            self.shaping.reg.cmap_batch(face_id, &cps[..n], &mut self.shaping.cmap_vec);
            n
        };
        self.shaping.cmap_out.write_slice(&mut self.heap, &self.shaping.cmap_vec[..n]);
        n
    }

    pub fn shp_cmap_out_ptr(&self) -> u32 {
        self.shaping.cmap_out.offset
    }

    pub fn shp_variation_axes(&mut self, face_id: u32) -> usize {
        let axes = self.shaping.reg.variation_axes(face_id);
        let mut tags = Vec::with_capacity(axes.len());
        let mut vals = Vec::with_capacity(axes.len() * 3);
        for a in &axes {
            tags.push(a.tag);
            vals.push(a.min);
            vals.push(a.default);
            vals.push(a.max);
        }
        self.shaping.axes_tags.write_slice(&mut self.heap, &tags);
        self.shaping.axes_vals.write_slice(&mut self.heap, &vals);
        axes.len()
    }

    pub fn shp_axes_tags_ptr(&self) -> u32 {
        self.shaping.axes_tags.offset
    }

    pub fn shp_axes_vals_ptr(&self) -> u32 {
        self.shaping.axes_vals.offset
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shp_shape(
        &mut self,
        font_id: u32,
        text_len: usize,
        from: usize,
        to: usize,
        dir: u32,
        script_tag: u32,
        lang_id: u32,
        feat_id: u32,
        cluster_level: u32,
        flags: u32,
        replace_ctrl: u32,
    ) -> usize {
        let cl = match cluster_level {
            1 => BufferClusterLevel::MonotoneCharacters,
            2 => BufferClusterLevel::Characters,
            _ => BufferClusterLevel::MonotoneGraphemes,
        };
        let bf = BufferFlags::from_bits_truncate(flags);
        let count = {
            let text = self.shaping.text_u16.as_slice::<u16>(&self.heap);
            let n = text_len.min(text.len());
            self.shaping.reg.shape_utf16(
                font_id,
                &text[..n],
                from,
                to,
                decode_dir(dir),
                script_from_tag(script_tag),
                lang_id,
                feat_id,
                cl,
                bf,
                replace_ctrl != 0,
                &mut self.shaping.shape_vec,
            )
        };
        self.shaping.shape_out.write_slice(&mut self.heap, &self.shaping.shape_vec);
        count
    }

    pub fn shp_shape_out_ptr(&self) -> u32 {
        self.shaping.shape_out.offset
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shp_measure(
        &mut self,
        font_id: u32,
        text_len: usize,
        from: usize,
        to: usize,
        dir: u32,
        script_tag: u32,
        lang_id: u32,
        feat_id: u32,
        letter_spacing: f64,
        word_spacing: f64,
        has_classes: u32,
        ink: u32,
    ) -> u32 {
        let res = {
            let text = self.shaping.text_u16.as_slice::<u16>(&self.heap);
            let n = text_len.min(text.len());
            let classes = if has_classes != 0 {
                let c = self.shaping.classes.as_slice::<u8>(&self.heap);
                Some(&c[..n.min(c.len())])
            } else {
                None
            };
            self.shaping.reg.measure_utf16(
                font_id,
                &text[..n],
                from,
                to,
                decode_dir(dir),
                script_from_tag(script_tag),
                lang_id,
                feat_id,
                letter_spacing,
                word_spacing,
                classes,
                ink != 0,
            )
        };
        let out = [res.advance, res.ink_left, res.ink_right, res.ink_top, res.ink_bottom];
        self.heap.write_at(self.shaping.measure_out_off, &out);
        1
    }

    pub fn shp_measure_out_ptr(&self) -> u32 {
        self.shaping.measure_out_off
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shp_measure_advance(
        &mut self,
        font_id: u32,
        text_len: usize,
        from: usize,
        to: usize,
        dir: u32,
        script_tag: u32,
        lang_id: u32,
        feat_id: u32,
    ) -> i32 {
        let text = self.shaping.text_u16.as_slice::<u16>(&self.heap);
        let n = text_len.min(text.len());
        self.shaping.reg.measure_advance_utf16(
            font_id,
            &text[..n],
            from,
            to,
            decode_dir(dir),
            script_from_tag(script_tag),
            lang_id,
            feat_id,
        )
    }

    #[allow(clippy::too_many_arguments)]
    pub fn shp_measure_words_batch(
        &mut self,
        font_id: u32,
        text_len: usize,
        word_count: usize,
        dir: u32,
        script_tag: u32,
        lang_id: u32,
        feat_id: u32,
    ) -> usize {
        let count = {
            let text = self.shaping.text_u16.as_slice::<u16>(&self.heap);
            let n = text_len.min(text.len());
            let ranges = self.shaping.ranges_u32.as_slice::<u32>(&self.heap);
            let rlen = (word_count * 2).min(ranges.len());
            self.shaping.reg.measure_words_batch_utf16(
                font_id,
                &text[..n],
                &ranges[..rlen],
                decode_dir(dir),
                script_from_tag(script_tag),
                lang_id,
                feat_id,
                &mut self.shaping.batch_vec,
            )
        };
        self.shaping.batch_out.write_slice(&mut self.heap, &self.shaping.batch_vec);
        count
    }

    pub fn shp_batch_out_ptr(&self) -> u32 {
        self.shaping.batch_out.offset
    }

    pub fn shp_glyph_extents(&mut self, font_id: u32, glyph_id: u32) -> u32 {
        if let Some(ext) = self.shaping.reg.glyph_extents(font_id, glyph_id as u16) {
            self.heap.write_at(self.shaping.extents_out_off, &ext);
            1
        } else {
            0
        }
    }

    pub fn shp_extents_out_ptr(&self) -> u32 {
        self.shaping.extents_out_off
    }

    pub fn shp_glyph_outline(&mut self, font_id: u32, glyph_id: u32) -> usize {
        let count = self.shaping.reg.glyph_outline(font_id, glyph_id as u16, &mut self.shaping.outline);
        self.shaping.outline_cmds.write_slice(&mut self.heap, &self.shaping.outline.cmds);
        self.shaping.outline_coords.write_slice(&mut self.heap, &self.shaping.outline.coords);
        count
    }

    pub fn shp_outline_cmds_ptr(&self) -> u32 {
        self.shaping.outline_cmds.offset
    }

    pub fn shp_outline_coords_ptr(&self) -> u32 {
        self.shaping.outline_coords.offset
    }

    pub fn shp_paint_glyph(&mut self, font_id: u32, glyph_id: u32, palette: u32, foreground_rgba: u32) -> usize {
        let _ = self.shaping.reg.paint_glyph(
            font_id,
            glyph_id as u16,
            palette as u16,
            foreground_rgba,
            &mut self.shaping.paint,
        );
        self.shaping.paint_ops.write_slice(&mut self.heap, &self.shaping.paint.ops);
        self.shaping.paint_floats.write_slice(&mut self.heap, &self.shaping.paint.floats);
        self.shaping.paint_stops.write_slice(&mut self.heap, &self.shaping.paint.stops);
        self.shaping.paint_path_cmds.write_slice(&mut self.heap, &self.shaping.paint.path_cmds);
        self.shaping.paint_path_coords.write_slice(&mut self.heap, &self.shaping.paint.path_coords);
        self.shaping.paint_blobs.write_slice(&mut self.heap, &self.shaping.paint.blobs);
        self.shaping.paint.ops.len()
    }

    pub fn shp_paint_ops_ptr(&self) -> u32 {
        self.shaping.paint_ops.offset
    }

    pub fn shp_paint_floats_ptr(&self) -> u32 {
        self.shaping.paint_floats.offset
    }

    pub fn shp_paint_stops_ptr(&self) -> u32 {
        self.shaping.paint_stops.offset
    }

    pub fn shp_paint_path_cmds_ptr(&self) -> u32 {
        self.shaping.paint_path_cmds.offset
    }

    pub fn shp_paint_path_coords_ptr(&self) -> u32 {
        self.shaping.paint_path_coords.offset
    }

    pub fn shp_paint_blobs_ptr(&self) -> u32 {
        self.shaping.paint_blobs.offset
    }
}
