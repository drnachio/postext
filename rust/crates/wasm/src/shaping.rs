//! OpenType shaping, metrics, outlines, and colour glyph painting over the
//! WASM C ABI (#2405).

use std::cell::UnsafeCell;

use postext_shaping::{
    BufferClusterLevel, BufferFlags, Direction, OutlineOutput, PaintOutput, ShaperRegistry, Variation, script_from_tag,
    ttf_parser::Tag,
};

struct State {
    reg: ShaperRegistry,
    bytes_in: Vec<u8>,
    text_u16: Vec<u16>,
    classes: Vec<u8>,
    tags_u32: Vec<u32>,
    vals_u32: Vec<u32>,
    vals_f32: Vec<f32>,
    ranges_u32: Vec<u32>,
    cps_u32: Vec<u32>,
    cmap_out: Vec<u8>,
    shape_out: Vec<i32>,
    batch_out: Vec<i32>,
    measure_out: [f64; 5],
    extents_out: [i32; 4],
    axes_tags: Vec<u32>,
    axes_vals: Vec<f32>,
    outline: OutlineOutput,
    paint: PaintOutput,
}

impl State {
    fn new() -> Self {
        Self {
            reg: ShaperRegistry::new(),
            bytes_in: Vec::new(),
            text_u16: Vec::new(),
            classes: Vec::new(),
            tags_u32: Vec::new(),
            vals_u32: Vec::new(),
            vals_f32: Vec::new(),
            ranges_u32: Vec::new(),
            cps_u32: Vec::new(),
            cmap_out: Vec::new(),
            shape_out: Vec::new(),
            batch_out: Vec::new(),
            measure_out: [0.0; 5],
            extents_out: [0; 4],
            axes_tags: Vec::new(),
            axes_vals: Vec::new(),
            outline: OutlineOutput::default(),
            paint: PaintOutput::default(),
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

pub(crate) fn with_shaper<R>(f: impl FnOnce(&mut ShaperRegistry) -> R) -> R {
    with_state(|s| f(&mut s.reg))
}

fn decode_dir(dir: u32) -> Direction {
    match dir {
        1 => Direction::RightToLeft,
        2 => Direction::TopToBottom,
        3 => Direction::BottomToTop,
        _ => Direction::LeftToRight,
    }
}

// ---------------------------------------------------------------------------
// Staging buffers
// ---------------------------------------------------------------------------

/// Byte staging buffer for font files and ASCII/UTF-8 strings.
#[unsafe(no_mangle)]
pub extern "C" fn shp_bytes_buf(len: usize) -> *mut u8 {
    with_state(|s| {
        s.bytes_in.resize(len, 0);
        s.bytes_in.as_mut_ptr()
    })
}

/// UTF-16 text staging buffer.
#[unsafe(no_mangle)]
pub extern "C" fn shp_text_buf(len: usize) -> *mut u16 {
    with_state(|s| {
        s.text_u16.resize(len, 0);
        s.text_u16.as_mut_ptr()
    })
}

/// Character-class staging buffer (`HB_CLASS_INVISIBLE`, `HB_CLASS_SPACE`).
#[unsafe(no_mangle)]
pub extern "C" fn shp_classes_buf(len: usize) -> *mut u8 {
    with_state(|s| {
        s.classes.resize(len, 0);
        s.classes.as_mut_ptr()
    })
}

/// Staging buffer for 4-byte OpenType tags (`features`, `variations`).
#[unsafe(no_mangle)]
pub extern "C" fn shp_tags_buf(len: usize) -> *mut u32 {
    with_state(|s| {
        s.tags_u32.resize(len, 0);
        s.tags_u32.as_mut_ptr()
    })
}

/// Staging buffer for feature integer values.
#[unsafe(no_mangle)]
pub extern "C" fn shp_u32_vals_buf(len: usize) -> *mut u32 {
    with_state(|s| {
        s.vals_u32.resize(len, 0);
        s.vals_u32.as_mut_ptr()
    })
}

/// Staging buffer for variation float values.
#[unsafe(no_mangle)]
pub extern "C" fn shp_f32_vals_buf(len: usize) -> *mut f32 {
    with_state(|s| {
        s.vals_f32.resize(len, 0.0);
        s.vals_f32.as_mut_ptr()
    })
}

/// Staging buffer for batch word ranges (`[from_0, to_0, ...]`).
#[unsafe(no_mangle)]
pub extern "C" fn shp_ranges_buf(len: usize) -> *mut u32 {
    with_state(|s| {
        s.ranges_u32.resize(len, 0);
        s.ranges_u32.as_mut_ptr()
    })
}

/// Staging buffer for batch code point lookups.
#[unsafe(no_mangle)]
pub extern "C" fn shp_cps_buf(len: usize) -> *mut u32 {
    with_state(|s| {
        s.cps_u32.resize(len, 0);
        s.cps_u32.as_mut_ptr()
    })
}

// ---------------------------------------------------------------------------
// Face, font, language, feature handles
// ---------------------------------------------------------------------------

/// Creates a persistent font face from `shp_bytes_buf[..len]` at `face_index`.
/// Returns `face_id` (`>= 1`) or `0` on invalid font bytes.
#[unsafe(no_mangle)]
pub extern "C" fn shp_create_face(len: usize, face_index: u32) -> u32 {
    with_state(|s| {
        let n = len.min(s.bytes_in.len());
        let owned = s.bytes_in[..n].to_vec();
        s.reg.create_face(owned, face_index)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_destroy_face(face_id: u32) {
    with_state(|s| s.reg.destroy_face(face_id));
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_face_upem(face_id: u32) -> u32 {
    with_state(|s| s.reg.face_upem(face_id))
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_create_font(face_id: u32) -> u32 {
    with_state(|s| s.reg.create_font(face_id))
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_destroy_font(font_id: u32) {
    with_state(|s| s.reg.destroy_font(font_id));
}

/// Sets variations on `font_id` from `shp_tags_buf[..count]` and
/// `shp_f32_vals_buf[..count]`. Returns `1` on success, `0` otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn shp_set_variations(font_id: u32, count: usize) -> u32 {
    with_state(|s| {
        let n = count.min(s.tags_u32.len()).min(s.vals_f32.len());
        let vars: Vec<Variation> =
            (0..n).map(|i| Variation { tag: Tag(s.tags_u32[i]), value: s.vals_f32[i] }).collect();
        u32::from(s.reg.set_variations(font_id, &vars))
    })
}

/// Interns the UTF-8 BCP 47 language tag in `shp_bytes_buf[..len]`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_intern_language(len: usize) -> u32 {
    with_state(|s| {
        let n = len.min(s.bytes_in.len());
        match core::str::from_utf8(&s.bytes_in[..n]) {
            Ok(tag) => s.reg.intern_language(tag),
            Err(_) => 0,
        }
    })
}

/// Interns `count` global features from `shp_tags_buf[..count]` and
/// `shp_u32_vals_buf[..count]`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_intern_features(count: usize) -> u32 {
    with_state(|s| {
        let n = count.min(s.tags_u32.len()).min(s.vals_u32.len());
        let pairs: Vec<(u32, u32)> = (0..n).map(|i| (s.tags_u32[i], s.vals_u32[i])).collect();
        s.reg.intern_features(&pairs)
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_has_glyph(font_id: u32, cp: u32) -> u32 {
    with_state(|s| u32::from(s.reg.has_glyph(font_id, cp)))
}

/// Checks `count` code points in `shp_cps_buf[..count]` against `face_id`'s cmap.
/// Results (`0` or `1`) are readable from `shp_cmap_out_ptr`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_cmap_batch(face_id: u32, count: usize) -> usize {
    with_state(|s| {
        let n = count.min(s.cps_u32.len());
        s.cmap_out.resize(n, 0);
        s.reg.cmap_batch(face_id, &s.cps_u32[..n], &mut s.cmap_out);
        n
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_cmap_out_ptr() -> *const u8 {
    with_state(|s| s.cmap_out.as_ptr())
}

/// Reads `fvar` variation axes of `face_id` into `shp_axes_tags_ptr` and
/// `shp_axes_vals_ptr` (3 `f32`s per axis: `min, default, max`).
#[unsafe(no_mangle)]
pub extern "C" fn shp_variation_axes(face_id: u32) -> usize {
    with_state(|s| {
        let axes = s.reg.variation_axes(face_id);
        s.axes_tags.clear();
        s.axes_vals.clear();
        s.axes_tags.reserve(axes.len());
        s.axes_vals.reserve(axes.len() * 3);
        for a in &axes {
            s.axes_tags.push(a.tag);
            s.axes_vals.push(a.min);
            s.axes_vals.push(a.default);
            s.axes_vals.push(a.max);
        }
        axes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_axes_tags_ptr() -> *const u32 {
    with_state(|s| s.axes_tags.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_axes_vals_ptr() -> *const f32 {
    with_state(|s| s.axes_vals.as_ptr())
}

// ---------------------------------------------------------------------------
// Shaping and measurement
// ---------------------------------------------------------------------------

/// Shapes `shp_text_buf[from..to]` (with pre/post context from `0..text_len`).
/// Writes 6 `i32`s per glyph into `shp_shape_out_ptr`:
/// `[gid, cluster, x_advance, y_advance, x_offset, y_offset]`.
///
/// `cluster_level`: `0` = MonotoneGraphemes, `1` = MonotoneCharacters, `2` = Characters.
/// `replace_ctrl`: non-zero replaces `< 0x20` with space (canvas/measure semantics).
#[unsafe(no_mangle)]
pub extern "C" fn shp_shape(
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
    with_state(|s| {
        let n = text_len.min(s.text_u16.len());
        let cl = match cluster_level {
            1 => BufferClusterLevel::MonotoneCharacters,
            2 => BufferClusterLevel::Characters,
            _ => BufferClusterLevel::MonotoneGraphemes,
        };
        let bf = BufferFlags::from_bits_truncate(flags);
        s.reg.shape_utf16(
            font_id,
            &s.text_u16[..n],
            from,
            to,
            decode_dir(dir),
            script_from_tag(script_tag),
            lang_id,
            feat_id,
            cl,
            bf,
            replace_ctrl != 0,
            &mut s.shape_out,
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_shape_out_ptr() -> *const i32 {
    with_state(|s| s.shape_out.as_ptr())
}

/// Shapes and measures `shp_text_buf[from..to]` in one WASM call.
/// Writes `[advance, inkLeft, inkRight, inkTop, inkBottom]` as 5 `f64`s at
/// `shp_measure_out_ptr`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_measure(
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
    with_state(|s| {
        let n = text_len.min(s.text_u16.len());
        let classes = if has_classes != 0 {
            let cn = n.min(s.classes.len());
            Some(&s.classes[..cn])
        } else {
            None
        };
        let res = s.reg.measure_utf16(
            font_id,
            &s.text_u16[..n],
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
        );
        s.measure_out = [res.advance, res.ink_left, res.ink_right, res.ink_top, res.ink_bottom];
        1
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_measure_out_ptr() -> *const f64 {
    with_state(|s| s.measure_out.as_ptr())
}

/// Fast scalar advance in font units for `shp_text_buf[from..to]`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_measure_advance(
    font_id: u32,
    text_len: usize,
    from: usize,
    to: usize,
    dir: u32,
    script_tag: u32,
    lang_id: u32,
    feat_id: u32,
) -> i32 {
    with_state(|s| {
        let n = text_len.min(s.text_u16.len());
        s.reg.measure_advance_utf16(
            font_id,
            &s.text_u16[..n],
            from,
            to,
            decode_dir(dir),
            script_from_tag(script_tag),
            lang_id,
            feat_id,
        )
    })
}

/// Batch word measurement for `word_count` `[from, to]` pairs in `shp_ranges_buf`.
/// Advances are written to `shp_batch_out_ptr`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_measure_words_batch(
    font_id: u32,
    text_len: usize,
    word_count: usize,
    dir: u32,
    script_tag: u32,
    lang_id: u32,
    feat_id: u32,
) -> usize {
    with_state(|s| {
        let n = text_len.min(s.text_u16.len());
        let rlen = (word_count * 2).min(s.ranges_u32.len());
        s.reg.measure_words_batch_utf16(
            font_id,
            &s.text_u16[..n],
            &s.ranges_u32[..rlen],
            decode_dir(dir),
            script_from_tag(script_tag),
            lang_id,
            feat_id,
            &mut s.batch_out,
        )
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_batch_out_ptr() -> *const i32 {
    with_state(|s| s.batch_out.as_ptr())
}

// ---------------------------------------------------------------------------
// Glyph extents, outlines, and colour painting
// ---------------------------------------------------------------------------

/// Writes `[x_bearing, y_bearing, width, height]` at `shp_extents_out_ptr`.
/// Returns `1` when the glyph has non-empty ink extents, `0` otherwise.
#[unsafe(no_mangle)]
pub extern "C" fn shp_glyph_extents(font_id: u32, glyph_id: u32) -> u32 {
    with_state(|s| {
        if let Some(ext) = s.reg.glyph_extents(font_id, glyph_id as u16) {
            s.extents_out = ext;
            1
        } else {
            0
        }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_extents_out_ptr() -> *const i32 {
    with_state(|s| s.extents_out.as_ptr())
}

/// Outlines `glyph_id` of `font_id` into `shp_outline_cmds_ptr` /
/// `shp_outline_coords_ptr`. Returns the command count.
#[unsafe(no_mangle)]
pub extern "C" fn shp_glyph_outline(font_id: u32, glyph_id: u32) -> usize {
    with_state(|s| s.reg.glyph_outline(font_id, glyph_id as u16, &mut s.outline))
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_outline_cmds_ptr() -> *const u8 {
    with_state(|s| s.outline.cmds.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_outline_coords_ptr() -> *const f32 {
    with_state(|s| s.outline.coords.as_ptr())
}

/// Paints colour glyph `glyph_id` of `font_id` (`foreground_rgba` = `0xRRGGBBAA`).
/// Returns the `u32` word length of `shp_paint_ops_ptr`.
#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_glyph(font_id: u32, glyph_id: u32, palette: u32, foreground_rgba: u32) -> usize {
    with_state(|s| {
        let _ = s.reg.paint_glyph(font_id, glyph_id as u16, palette as u16, foreground_rgba, &mut s.paint);
        s.paint.ops.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_ops_ptr() -> *const u32 {
    with_state(|s| s.paint.ops.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_floats_ptr() -> *const f32 {
    with_state(|s| s.paint.floats.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_stops_ptr() -> *const u32 {
    with_state(|s| s.paint.stops.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_path_cmds_ptr() -> *const u8 {
    with_state(|s| s.paint.path_cmds.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_path_coords_ptr() -> *const f32 {
    with_state(|s| s.paint.path_coords.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn shp_paint_blobs_ptr() -> *const u8 {
    with_state(|s| s.paint.blobs.as_ptr())
}
