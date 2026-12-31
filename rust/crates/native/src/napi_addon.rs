//! N-API v8 module entrypoint (`napi_register_module_v1`) exposing the
//! `NativeEngine` linear-memory ABI and Rayon parallel batch entrypoints (#2409).

use std::ffi::{CStr, c_char, c_void};
use std::ptr;

use crate::engine::NativeEngine;
use crate::heap::{BackingStore, INITIAL_HEAP_BYTES};
use crate::napi_parallel::{
    cb_cl_proof_rgba_parallel, cb_cl_separate_rgba_parallel, cb_meas_gf_scan_batch, cb_native_get_threads,
    cb_native_set_threads, cb_native_version, cb_prs_parse_chapters_batch, cb_shp_measure_words_parallel,
};
use crate::napi_sys::{
    NAPI_DEFAULT_JSPROPERTY, NAPI_OK, fns, napi_callback_info, napi_env, napi_property_descriptor, napi_ref, napi_value,
};

/// JS-owned `ArrayBuffer` backing store for [`crate::heap::LinearHeap`].
struct NapiArrayBufferStore {
    env: napi_env,
    memory_ref: napi_ref,
    buffer_ref: napi_ref,
    ptr: *mut u8,
    len: usize,
}

impl NapiArrayBufferStore {
    unsafe fn create(env: napi_env, memory_obj: napi_value, initial: usize) -> Option<Self> {
        let api = fns();
        let mut raw_ptr: *mut c_void = ptr::null_mut();
        let mut ab: napi_value = ptr::null_mut();
        if unsafe { (api.create_arraybuffer)(env, initial, &mut raw_ptr, &mut ab) } != NAPI_OK || raw_ptr.is_null() {
            return None;
        }
        let prop = c"buffer";
        if unsafe { (api.set_named_property)(env, memory_obj, prop.as_ptr(), ab) } != NAPI_OK {
            return None;
        }
        let mut memory_ref: napi_ref = ptr::null_mut();
        let mut buffer_ref: napi_ref = ptr::null_mut();
        if unsafe { (api.create_reference)(env, memory_obj, 1, &mut memory_ref) } != NAPI_OK {
            return None;
        }
        if unsafe { (api.create_reference)(env, ab, 1, &mut buffer_ref) } != NAPI_OK {
            unsafe { (api.delete_reference)(env, memory_ref) };
            return None;
        }
        Some(Self { env, memory_ref, buffer_ref, ptr: raw_ptr as *mut u8, len: initial })
    }
}

impl BackingStore for NapiArrayBufferStore {
    #[inline]
    fn as_mut_ptr(&mut self) -> *mut u8 {
        self.ptr
    }

    #[inline]
    fn len(&self) -> usize {
        self.len
    }

    fn grow(&mut self, min_bytes: usize) -> bool {
        let next = min_bytes.next_power_of_two().max(self.len.saturating_mul(2));
        if next > (u32::MAX as usize - 64) {
            return false;
        }
        let api = fns();
        let mut new_ptr: *mut c_void = ptr::null_mut();
        let mut new_ab: napi_value = ptr::null_mut();
        if unsafe { (api.create_arraybuffer)(self.env, next, &mut new_ptr, &mut new_ab) } != NAPI_OK
            || new_ptr.is_null()
        {
            return false;
        }
        unsafe {
            ptr::copy_nonoverlapping(self.ptr, new_ptr as *mut u8, self.len);
        }
        let mut mem_obj: napi_value = ptr::null_mut();
        if unsafe { (api.get_reference_value)(self.env, self.memory_ref, &mut mem_obj) } != NAPI_OK || mem_obj.is_null()
        {
            return false;
        }
        if unsafe { (api.set_named_property)(self.env, mem_obj, c"buffer".as_ptr(), new_ab) } != NAPI_OK {
            return false;
        }
        let mut new_ref: napi_ref = ptr::null_mut();
        if unsafe { (api.create_reference)(self.env, new_ab, 1, &mut new_ref) } != NAPI_OK {
            return false;
        }
        let old_ref = self.buffer_ref;
        self.buffer_ref = new_ref;
        self.ptr = new_ptr as *mut u8;
        self.len = next;
        unsafe {
            (api.delete_reference)(self.env, old_ref);
        }
        true
    }
}

// ---------------------------------------------------------------------------
// Argument extraction & return helpers
// ---------------------------------------------------------------------------

/// Reads up to `N` arguments of a callback and the engine bound to it as the
/// callback's `data`.
///
/// The engine comes back as `None` when N-API hands no `data` (null), so no
/// caller ever dereferences a null pointer.
///
/// # Safety
/// `env` and `info` must be the ones N-API passed to the running callback.
/// A non-null `data` is the `Box<NativeEngine>` leaked by
/// [`napi_register_module_v1`]: it stays alive until the environment's cleanup
/// hook frees it, after which N-API runs no more callbacks of this module.
/// Callbacks run one at a time on the JS thread, so the `&mut` is unique for
/// the duration of the call.
#[inline]
pub unsafe fn get_args<'a, const N: usize>(
    env: napi_env,
    info: napi_callback_info,
) -> ([napi_value; N], usize, Option<&'a mut NativeEngine>) {
    let mut argc = N;
    let mut argv = [ptr::null_mut(); N];
    let mut data: *mut c_void = ptr::null_mut();
    unsafe {
        (fns().get_cb_info)(env, info, &mut argc, argv.as_mut_ptr(), ptr::null_mut(), &mut data);
    }
    let engine = data as *mut NativeEngine;
    let engine = if engine.is_null() { None } else { Some(unsafe { &mut *engine }) };
    (argv, argc, engine)
}

#[inline]
pub unsafe fn arg_u32(env: napi_env, v: napi_value) -> u32 {
    if v.is_null() {
        return 0;
    }
    let mut out = 0u32;
    unsafe {
        (fns().get_value_uint32)(env, v, &mut out);
    }
    out
}

#[inline]
pub unsafe fn arg_i32(env: napi_env, v: napi_value) -> i32 {
    if v.is_null() {
        return 0;
    }
    let mut out = 0i32;
    unsafe {
        (fns().get_value_int32)(env, v, &mut out);
    }
    out
}

#[inline]
pub unsafe fn arg_f64(env: napi_env, v: napi_value) -> f64 {
    if v.is_null() {
        return 0.0;
    }
    let mut out = 0.0f64;
    unsafe {
        (fns().get_value_double)(env, v, &mut out);
    }
    out
}

#[inline]
pub unsafe fn ret_u32(env: napi_env, v: u32) -> napi_value {
    let mut out: napi_value = ptr::null_mut();
    unsafe {
        (fns().create_uint32)(env, v, &mut out);
    }
    out
}

#[inline]
pub unsafe fn ret_i32(env: napi_env, v: i32) -> napi_value {
    let mut out: napi_value = ptr::null_mut();
    unsafe {
        (fns().create_int32)(env, v, &mut out);
    }
    out
}

#[inline]
pub unsafe fn ret_f64(env: napi_env, v: f64) -> napi_value {
    let mut out: napi_value = ptr::null_mut();
    unsafe {
        (fns().create_double)(env, v, &mut out);
    }
    out
}

#[inline]
pub unsafe fn ret_undef(env: napi_env) -> napi_value {
    let mut out: napi_value = ptr::null_mut();
    unsafe {
        (fns().get_undefined)(env, &mut out);
    }
    out
}

// ---------------------------------------------------------------------------
// Declarative binding macros for zero-boilerplate ABI callbacks
// ---------------------------------------------------------------------------

macro_rules! parse_arg {
    ($env:expr, $val:expr, u32) => {
        unsafe { arg_u32($env, $val) }
    };
    ($env:expr, $val:expr, usize) => {
        unsafe { arg_u32($env, $val) as usize }
    };
    ($env:expr, $val:expr, i32) => {
        unsafe { arg_i32($env, $val) }
    };
    ($env:expr, $val:expr, f64) => {
        unsafe { arg_f64($env, $val) }
    };
}

macro_rules! make_ret {
    ($env:expr, $res:expr, u32) => {
        unsafe { ret_u32($env, $res) }
    };
    ($env:expr, $res:expr, usize) => {
        unsafe { ret_u32($env, $res as u32) }
    };
    ($env:expr, $res:expr, i32) => {
        unsafe { ret_i32($env, $res) }
    };
    ($env:expr, $res:expr, f64) => {
        unsafe { ret_f64($env, $res) }
    };
    ($env:expr, $res:expr, ()) => {{
        let _ = $res;
        unsafe { ret_undef($env) }
    }};
}

macro_rules! count_args {
    () => { 0usize };
    ($head:tt $(, $tail:tt)*) => { 1usize + count_args!($($tail),*) };
}

macro_rules! define_callbacks {
    ($( $(#[$meta:meta])* $fn_name:ident ( $( $arg_idx:tt : $arg_ty:tt ),* ) -> $ret_ty:tt ; )*) => {
        $(
            $(#[$meta])*
            #[allow(unused_variables, unused_mut)]
            unsafe extern "C" fn $fn_name(env: napi_env, info: napi_callback_info) -> napi_value {
                const ARGC: usize = count_args!($($arg_ty),*);
                let (argv, _n, eng) = unsafe { get_args::<ARGC>(env, info) };
                let Some(eng) = eng else {
                    return unsafe { ret_undef(env) };
                };
                let res = eng.$fn_name($( parse_arg!(env, argv[$arg_idx], $arg_ty) ),*);
                make_ret!(env, res, $ret_ty)
            }
        )*

        fn descriptors(eng_ptr: *mut c_void) -> Vec<napi_property_descriptor> {
            let mut list = vec![
                $(
                    $(#[$meta])*
                    napi_property_descriptor {
                        utf8name: concat!(stringify!($fn_name), "\0").as_ptr() as *const c_char,
                        name: ptr::null_mut(),
                        method: Some($fn_name),
                        getter: None,
                        setter: None,
                        value: ptr::null_mut(),
                        attributes: NAPI_DEFAULT_JSPROPERTY,
                        data: eng_ptr,
                    },
                )*
            ];
            let extras: &[(&CStr, unsafe extern "C" fn(napi_env, napi_callback_info) -> napi_value)] = &[
                (c"native_version", cb_native_version),
                (c"native_get_threads", cb_native_get_threads),
                (c"native_set_threads", cb_native_set_threads),
                (c"prs_parse_chapters_batch", cb_prs_parse_chapters_batch),
                (c"cl_separate_rgba_parallel", cb_cl_separate_rgba_parallel),
                (c"cl_proof_rgba_parallel", cb_cl_proof_rgba_parallel),
                (c"meas_gf_scan_batch", cb_meas_gf_scan_batch),
                (c"shp_measure_words_parallel", cb_shp_measure_words_parallel),
            ];
            for &(name, cb) in extras {
                list.push(napi_property_descriptor {
                    utf8name: name.as_ptr(),
                    name: ptr::null_mut(),
                    method: Some(cb),
                    getter: None,
                    setter: None,
                    value: ptr::null_mut(),
                    attributes: NAPI_DEFAULT_JSPROPERTY,
                    data: eng_ptr,
                });
            }
            list
        }
    };
}

define_callbacks! {
    // The full engine is an opt-in addon. No editorial operation lives here.
    #[cfg(feature = "session")] px_version() -> u32;
    #[cfg(feature = "session")] px_new() -> u32;
    #[cfg(feature = "session")] px_close(0: u32) -> u32;
    #[cfg(feature = "session")] px_prepare(0: u32, 1: u32) -> u32;
    #[cfg(feature = "session")] px_call(0: u32, 1: u32) -> u32;
    #[cfg(feature = "session")] px_len(0: u32) -> u32;
    #[cfg(feature = "session")] px_data(0: u32) -> u32;
    // Line breaking
    lb_new() -> u32;
    lb_free(0: u32) -> ();
    lb_items(0: u32, 1: usize) -> u32;
    lb_widths(0: u32, 1: usize) -> u32;
    lb_avoid(0: u32, 1: usize) -> u32;
    lb_fixed(0: u32, 1: usize) -> u32;
    lb_set_options(0: u32, 1: i32, 2: f64, 3: f64, 4: f64, 5: f64, 6: f64, 7: f64, 8: i32, 9: f64, 10: f64, 11: f64, 12: u32) -> ();
    lb_set_stacks(0: u32, 1: u32, 2: f64) -> ();
    lb_set_hyphen_rules(0: u32, 1: u32, 2: f64, 3: f64, 4: f64) -> ();
    lb_edges(0: u32, 1: usize) -> u32;
    lb_break(0: u32) -> usize;
    lb_breaks(0: u32) -> u32;

    // BiDi
    bidi_text_buf(0: usize) -> u32;
    bidi_isolates_buf(0: usize) -> u32;
    bidi_resolve(0: usize, 1: i32, 2: usize, 3: u32) -> u32;
    bidi_classes_in_buf(0: usize) -> u32;
    bidi_levels_in_buf(0: usize) -> u32;
    bidi_resolve_classes(0: usize, 1: i32, 2: u32) -> u32;
    bidi_levels_ptr() -> u32;
    bidi_classes_ptr() -> u32;
    bidi_line_levels(0: u32, 1: usize, 2: usize) -> usize;
    bidi_line_levels_ptr() -> u32;
    bidi_visual_order(0: usize, 1: usize, 2: usize) -> usize;
    bidi_order_ptr() -> u32;

    // Color LUT
    cl_gray_dot_value(0: f64, 1: f64, 2: f64) -> u32;
    cl_lut_buf(0: usize) -> u32;
    cl_set_lut(0: usize, 1: usize) -> u32;
    cl_rgba_buf(0: usize) -> u32;
    cl_out_ptr() -> u32;
    cl_alpha_ptr() -> u32;
    cl_separate_rgba(0: usize, 1: u32) -> u32;
    cl_proof_rgba(0: usize) -> u32;

    // Compress / PKZIP
    cmp_in_buf(0: usize) -> u32;
    cmp_out_ptr() -> u32;
    cmp_out_len() -> usize;
    cmp_last_err() -> u32;
    cmp_inflate_raw(0: usize, 1: usize) -> u32;
    cmp_deflate_raw(0: usize, 1: u32) -> u32;
    cmp_unzlib(0: usize, 1: usize) -> u32;
    cmp_zlib(0: usize, 1: u32) -> u32;
    cmp_zip(0: usize) -> u32;
    cmp_unzip(0: usize, 1: usize) -> u32;

    // Hyphenation
    hy_buf(0: usize) -> u32;
    hy_load(0: u32, 1: usize) -> u32;
    hy_free(0: u32) -> ();
    hy_word_buf(0: usize) -> u32;
    hy_hyphenate(0: u32, 1: usize, 2: u32, 3: u32) -> usize;
    hy_breaks_ptr() -> u32;

    // Kashida
    ka_text_buf(0: usize) -> u32;
    ka_find_points(0: usize, 1: u32) -> usize;
    ka_out_ptr() -> u32;

    // WOFF2
    woff2_in_buf(0: usize) -> u32;
    woff2_decompress(0: usize) -> usize;
    woff2_out_ptr() -> u32;
    woff2_clear() -> ();

    // SEA Word Segmentation
    ws_alpha_buf(0: usize) -> u32;
    ws_words_buf(0: usize) -> u32;
    ws_load(0: usize, 1: u32, 2: usize, 3: u32) -> u32;
    ws_free(0: u32) -> ();
    ws_text_buf(0: usize) -> u32;
    ws_segment(0: u32, 1: usize) -> usize;
    ws_breaks_ptr() -> u32;

    // Shaping
    shp_bytes_buf(0: usize) -> u32;
    shp_text_buf(0: usize) -> u32;
    shp_classes_buf(0: usize) -> u32;
    shp_tags_buf(0: usize) -> u32;
    shp_u32_vals_buf(0: usize) -> u32;
    shp_f32_vals_buf(0: usize) -> u32;
    shp_ranges_buf(0: usize) -> u32;
    shp_cps_buf(0: usize) -> u32;
    shp_create_face(0: usize, 1: u32) -> u32;
    shp_destroy_face(0: u32) -> ();
    shp_face_upem(0: u32) -> u32;
    shp_create_font(0: u32) -> u32;
    shp_destroy_font(0: u32) -> ();
    shp_set_variations(0: u32, 1: usize) -> u32;
    shp_intern_language(0: usize) -> u32;
    shp_intern_features(0: usize) -> u32;
    shp_has_glyph(0: u32, 1: u32) -> u32;
    shp_cmap_batch(0: u32, 1: usize) -> usize;
    shp_cmap_out_ptr() -> u32;
    shp_variation_axes(0: u32) -> usize;
    shp_axes_tags_ptr() -> u32;
    shp_axes_vals_ptr() -> u32;
    shp_shape(0: u32, 1: usize, 2: usize, 3: usize, 4: u32, 5: u32, 6: u32, 7: u32, 8: u32, 9: u32, 10: u32) -> usize;
    shp_shape_out_ptr() -> u32;
    shp_measure(0: u32, 1: usize, 2: usize, 3: usize, 4: u32, 5: u32, 6: u32, 7: u32, 8: f64, 9: f64, 10: u32, 11: u32) -> u32;
    shp_measure_out_ptr() -> u32;
    shp_measure_advance(0: u32, 1: usize, 2: usize, 3: usize, 4: u32, 5: u32, 6: u32, 7: u32) -> i32;
    shp_measure_words_batch(0: u32, 1: usize, 2: usize, 3: u32, 4: u32, 5: u32, 6: u32) -> usize;
    shp_batch_out_ptr() -> u32;
    shp_glyph_extents(0: u32, 1: u32) -> u32;
    shp_extents_out_ptr() -> u32;
    shp_glyph_outline(0: u32, 1: u32) -> usize;
    shp_outline_cmds_ptr() -> u32;
    shp_outline_coords_ptr() -> u32;
    shp_paint_glyph(0: u32, 1: u32, 2: u32, 3: u32) -> usize;
    shp_paint_ops_ptr() -> u32;
    shp_paint_floats_ptr() -> u32;
    shp_paint_stops_ptr() -> u32;
    shp_paint_path_cmds_ptr() -> u32;
    shp_paint_path_coords_ptr() -> u32;
    shp_paint_blobs_ptr() -> u32;

    // Measurement / Glyph fallback / Arabic marks / Rich & CJK
    meas_clear_caches() -> ();
    meas_u16_buf(0: usize) -> u32;
    meas_u32_buf(0: usize) -> u32;
    meas_f64_buf(0: usize) -> u32;
    meas_fonts_u32_buf(0: usize) -> u32;
    meas_fonts_f64_buf(0: usize) -> u32;
    meas_gf_clear_coverages() -> ();
    meas_gf_register_coverage(0: usize) -> u32;
    meas_gf_reset_session() -> ();
    meas_gf_add_slot(0: u32) -> u32;
    meas_gf_feed_u16(0: u32, 1: usize) -> ();
    meas_gf_missing_len(0: u32) -> usize;
    meas_gf_missing_ptr(0: u32) -> u32;
    meas_am_lines_u32_buf(0: usize) -> u32;
    meas_am_lines_f64_buf(0: usize) -> u32;
    meas_am_segs_u32_buf(0: usize) -> u32;
    meas_am_segs_f64_buf(0: usize) -> u32;
    meas_am_process(0: usize, 1: usize, 2: usize, 3: usize, 4: usize) -> u32;
    meas_am_mark_ink_ptr() -> u32;
    meas_am_cand_count() -> usize;
    meas_am_cand_u32_ptr() -> u32;
    meas_am_cand_f64_ptr() -> u32;
    meas_rp_stage(0: usize, 1: usize, 2: usize, 3: usize, 4: usize) -> u32;
    meas_rp_out_info_ptr() -> u32;
    meas_rp_measure(0: usize, 1: usize, 2: usize, 3: u32) -> u32;
    meas_cjk_stage(0: usize, 1: usize, 2: usize, 3: usize, 4: usize) -> u32;
    meas_cjk_out_info_ptr() -> u32;
    meas_cjk_compose(0: usize, 1: usize, 2: usize) -> u32;

    // Parser
    prs_stage_utf8(0: usize) -> u32;
    prs_parse_chapter(0: usize, 1: u32) -> u32;
    prs_code_tokens(0: usize, 1: usize) -> u32;
    prs_out_blocks_ptr() -> u32;
    prs_out_spans_ptr() -> u32;
    prs_out_meta_ptr() -> u32;

    // Layout / pagination / VDT
    layout_note_rows(0: f64, 1: f64, 2: f64, 3: f64, 4: usize) -> u32;
    layout_choose_split(0: u32, 1: u32, 2: u32, 3: u32, 4: f64, 5: u32, 6: f64, 7: f64) -> u32;
    layout_flow_blocks_u32_buf(0: usize) -> u32;
    layout_flow_blocks_f64_buf(0: usize) -> u32;
    layout_paginate_flow(0: usize, 1: f64, 2: f64, 3: f64, 4: u32, 5: u32, 6: u32, 7: f64, 8: f64, 9: u32, 10: u32, 11: u32) -> u32;
    layout_flow_blocks_consumed() -> u32;
    layout_flow_slices_u32_ptr() -> u32;
    layout_flow_slices_f64_ptr() -> u32;
    layout_flow_cursor_u32_ptr() -> u32;
    layout_flow_cursor_f64_ptr() -> u32;
    layout_balance_buf(0: usize) -> u32;
    layout_balance_height(0: usize, 1: u32, 2: f64, 3: f64) -> f64;
    layout_orient_counts_buf(0: usize) -> u32;
    layout_orient_in_offsets_buf(0: usize) -> u32;
    layout_orient_in_lens_buf(0: usize) -> u32;
    layout_orient_in_data_buf(0: usize) -> u32;
    layout_orient_mirrored(0: usize) -> u32;
    layout_orient_out_status_ptr() -> u32;
    layout_orient_out_offsets_ptr() -> u32;
    layout_orient_out_lens_ptr() -> u32;
    layout_orient_out_data_ptr() -> u32;
    layout_vdt_bytes_buf(0: usize) -> u32;
    layout_vdt_hash64(0: usize, 1: usize) -> u32;
    layout_vdt_hash64_hi() -> u32;
    layout_vdt_verify_frame(0: usize) -> u32;
    layout_vdt_i32_buf(0: usize) -> u32;
    layout_vdt_delta_encode(0: usize) -> u32;
    layout_vdt_delta_decode(0: usize, 1: usize) -> u32;
    layout_vdt_out_bytes_ptr() -> u32;
    layout_vdt_out_i32_ptr() -> u32;
}

unsafe extern "C" fn cleanup_engine(arg: *mut c_void) {
    if !arg.is_null() {
        unsafe {
            drop(Box::from_raw(arg as *mut NativeEngine));
        }
    }
}

/// Standard N-API v8 module registration entrypoint (loaded by Node.js & Bun).
///
/// # Safety
/// Called by the Node.js or Bun N-API loader with valid `env` and `exports`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn napi_register_module_v1(env: napi_env, exports: napi_value) -> napi_value {
    let api = fns();
    let mut memory_obj: napi_value = ptr::null_mut();
    if unsafe { (api.create_object)(env, &mut memory_obj) } != NAPI_OK {
        return exports;
    }
    let Some(store) = (unsafe { NapiArrayBufferStore::create(env, memory_obj, INITIAL_HEAP_BYTES) }) else {
        return exports;
    };
    if unsafe { (api.set_named_property)(env, exports, c"memory".as_ptr(), memory_obj) } != NAPI_OK {
        return exports;
    }
    let engine = Box::new(NativeEngine::new(Box::new(store)));
    let eng_ptr = Box::into_raw(engine) as *mut c_void;
    let descs = descriptors(eng_ptr);
    let _ = unsafe { (api.define_properties)(env, exports, descs.len(), descs.as_ptr()) };
    if let Some(add_hook) = api.add_env_cleanup_hook {
        let _ = unsafe { add_hook(env, Some(cleanup_engine), eng_ptr) };
    }
    exports
}
