//! N-API callbacks for Rayon multi-threaded batch kernels and thread control (#2409).

use std::ffi::{CStr, c_char, c_void};
use std::ptr;

use postext_colorlut::AxisTable;

use crate::napi_addon::{arg_u32, get_args, ret_u32, ret_undef};
use crate::napi_sys::{
    NAPI_FLOAT32_ARRAY, NAPI_INT32_ARRAY, NAPI_OK, NAPI_UINT8_ARRAY, NAPI_UINT16_ARRAY, NAPI_UINT32_ARRAY, fns,
    napi_callback_info, napi_env, napi_typedarray_type, napi_value,
};
use crate::parallel::{
    get_threads, gf_scan_batch, measure_words_parallel, parse_chapters_batch, proof_rgba_parallel,
    separate_rgba_parallel, set_threads,
};
use crate::sub_shaping::decode_dir;

unsafe fn read_js_string(env: napi_env, val: napi_value) -> Option<String> {
    let api = fns();
    let mut byte_len: usize = 0;
    if unsafe { (api.get_value_string_utf8)(env, val, ptr::null_mut(), 0, &mut byte_len) } != NAPI_OK {
        return None;
    }
    let mut buf = vec![0u8; byte_len + 1];
    let mut copied: usize = 0;
    if unsafe { (api.get_value_string_utf8)(env, val, buf.as_mut_ptr() as *mut c_char, buf.len(), &mut copied) }
        != NAPI_OK
    {
        return None;
    }
    buf.truncate(copied);
    String::from_utf8(buf).ok()
}

unsafe fn read_typedarray<'a, T>(env: napi_env, val: napi_value, expected_ty: napi_typedarray_type) -> Option<&'a [T]> {
    let api = fns();
    let mut is_ta = false;
    if unsafe { (api.is_typedarray)(env, val, &mut is_ta) } != NAPI_OK || !is_ta {
        return None;
    }
    let mut ty: napi_typedarray_type = 0;
    let mut len: usize = 0;
    let mut data: *mut c_void = ptr::null_mut();
    let mut ab: napi_value = ptr::null_mut();
    let mut byte_offset: usize = 0;
    if unsafe { (api.get_typedarray_info)(env, val, &mut ty, &mut len, &mut data, &mut ab, &mut byte_offset) }
        != NAPI_OK
    {
        return None;
    }
    // Accept Uint8ClampedArray (2) wherever Uint8Array (1) is requested.
    let ok_ty = ty == expected_ty || (expected_ty == NAPI_UINT8_ARRAY && ty == 2);
    if !ok_ty {
        return None;
    }
    if len == 0 || data.is_null() {
        return Some(&[]);
    }
    Some(unsafe { std::slice::from_raw_parts(data as *const T, len) })
}

unsafe fn create_typedarray_copy<T: Copy>(env: napi_env, ty: napi_typedarray_type, src: &[T]) -> napi_value {
    let api = fns();
    let byte_len = std::mem::size_of_val(src);
    let mut raw_ptr: *mut c_void = ptr::null_mut();
    let mut ab: napi_value = ptr::null_mut();
    if unsafe { (api.create_arraybuffer)(env, byte_len, &mut raw_ptr, &mut ab) } != NAPI_OK {
        return unsafe { ret_undef(env) };
    }
    if byte_len > 0 && !raw_ptr.is_null() {
        unsafe {
            ptr::copy_nonoverlapping(src.as_ptr() as *const u8, raw_ptr as *mut u8, byte_len);
        }
    }
    let mut ta: napi_value = ptr::null_mut();
    let _ = unsafe { (api.create_typedarray)(env, ty, src.len(), ab, 0, &mut ta) };
    ta
}

unsafe fn set_prop(env: napi_env, obj: napi_value, name: &CStr, val: napi_value) {
    let _ = unsafe { (fns().set_named_property)(env, obj, name.as_ptr(), val) };
}

pub unsafe extern "C" fn cb_native_version(env: napi_env, _info: napi_callback_info) -> napi_value {
    unsafe { ret_u32(env, 1) }
}

pub unsafe extern "C" fn cb_native_get_threads(env: napi_env, _info: napi_callback_info) -> napi_value {
    unsafe { ret_u32(env, get_threads() as u32) }
}

pub unsafe extern "C" fn cb_native_set_threads(env: napi_env, info: napi_callback_info) -> napi_value {
    let (argv, argc, _) = unsafe { get_args::<1>(env, info) };
    let asked = if argc >= 1 { unsafe { arg_u32(env, argv[0]) as usize } } else { 0 };
    unsafe { ret_u32(env, set_threads(asked) as u32) }
}

/// `prs_parse_chapters_batch(chapters: string[], optionsFlags: number | Uint32Array, threads?: number)`
///
/// Returns `Array<null | { blocks, spans, attrs, smap, issues, strings, contentsFlags, rustInline, tsInline }>`.
pub unsafe extern "C" fn cb_prs_parse_chapters_batch(env: napi_env, info: napi_callback_info) -> napi_value {
    let api = fns();
    let (argv, argc, _) = unsafe { get_args::<3>(env, info) };
    if argc < 2 {
        return unsafe { ret_undef(env) };
    }
    let mut len: u32 = 0;
    if unsafe { (api.get_array_length)(env, argv[0], &mut len) } != NAPI_OK {
        return unsafe { ret_undef(env) };
    }
    let count = len as usize;
    let mut owned_chapters = Vec::with_capacity(count);
    for i in 0..count {
        let mut elem: napi_value = ptr::null_mut();
        if unsafe { (api.get_element)(env, argv[0], i as u32, &mut elem) } != NAPI_OK {
            return unsafe { ret_undef(env) };
        }
        owned_chapters.push(unsafe { read_js_string(env, elem) }.unwrap_or_default());
    }

    let flags: Vec<u32> = if let Some(arr) = unsafe { read_typedarray::<u32>(env, argv[1], NAPI_UINT32_ARRAY) } {
        arr.to_vec()
    } else {
        vec![unsafe { arg_u32(env, argv[1]) }; count]
    };
    let threads = if argc >= 3 && !argv[2].is_null() { unsafe { arg_u32(env, argv[2]) as usize } } else { 0 };

    let refs: Vec<&str> = owned_chapters.iter().map(String::as_str).collect();
    let parsed = parse_chapters_batch(&refs, &flags, threads);

    let mut out_arr: napi_value = ptr::null_mut();
    if unsafe { (api.create_array_with_length)(env, count, &mut out_arr) } != NAPI_OK {
        return unsafe { ret_undef(env) };
    }
    let mut js_null: napi_value = ptr::null_mut();
    let _ = unsafe { (api.get_null)(env, &mut js_null) };

    for (i, maybe_arena) in parsed.into_iter().enumerate() {
        let Some(arena) = maybe_arena else {
            let _ = unsafe { (api.set_element)(env, out_arr, i as u32, js_null) };
            continue;
        };
        // Pack all 6 flat arrays of this chapter into one contiguous ArrayBuffer.
        let b_bytes = arena.blocks_u32.len() * 4;
        let sp_bytes = arena.spans_u32.len() * 4;
        let a_bytes = arena.attrs_u32.len() * 4;
        let sm_bytes = arena.smap_u32.len() * 4;
        let is_bytes = arena.issues_u32.len() * 4;
        let st_bytes = arena.strings_u8.len();
        let total = (b_bytes + sp_bytes + a_bytes + sm_bytes + is_bytes + st_bytes + 3) & !3;

        let mut raw_ptr: *mut c_void = ptr::null_mut();
        let mut ab: napi_value = ptr::null_mut();
        if unsafe { (api.create_arraybuffer)(env, total, &mut raw_ptr, &mut ab) } != NAPI_OK {
            let _ = unsafe { (api.set_element)(env, out_arr, i as u32, js_null) };
            continue;
        }
        let mut off = 0usize;
        let base = raw_ptr as *mut u8;
        let mut copy_and_view = |src_ptr: *const u8, byte_len: usize, ty: napi_typedarray_type, elem_len: usize| {
            let start = off;
            if byte_len > 0 && !base.is_null() {
                unsafe {
                    ptr::copy_nonoverlapping(src_ptr, base.add(start), byte_len);
                }
            }
            off += byte_len;
            let mut ta: napi_value = ptr::null_mut();
            let _ = unsafe { (api.create_typedarray)(env, ty, elem_len, ab, start, &mut ta) };
            ta
        };
        let blocks_ta =
            copy_and_view(arena.blocks_u32.as_ptr() as *const u8, b_bytes, NAPI_UINT32_ARRAY, arena.blocks_u32.len());
        let spans_ta =
            copy_and_view(arena.spans_u32.as_ptr() as *const u8, sp_bytes, NAPI_UINT32_ARRAY, arena.spans_u32.len());
        let attrs_ta =
            copy_and_view(arena.attrs_u32.as_ptr() as *const u8, a_bytes, NAPI_UINT32_ARRAY, arena.attrs_u32.len());
        let smap_ta =
            copy_and_view(arena.smap_u32.as_ptr() as *const u8, sm_bytes, NAPI_UINT32_ARRAY, arena.smap_u32.len());
        let issues_ta =
            copy_and_view(arena.issues_u32.as_ptr() as *const u8, is_bytes, NAPI_UINT32_ARRAY, arena.issues_u32.len());
        let strings_ta = copy_and_view(arena.strings_u8.as_ptr(), st_bytes, NAPI_UINT8_ARRAY, arena.strings_u8.len());

        let mut obj: napi_value = ptr::null_mut();
        let _ = unsafe { (api.create_object)(env, &mut obj) };
        unsafe {
            set_prop(env, obj, c"blocks", blocks_ta);
            set_prop(env, obj, c"spans", spans_ta);
            set_prop(env, obj, c"attrs", attrs_ta);
            set_prop(env, obj, c"smap", smap_ta);
            set_prop(env, obj, c"issues", issues_ta);
            set_prop(env, obj, c"strings", strings_ta);
            set_prop(env, obj, c"contentsFlags", ret_u32(env, arena.contents_flags));
            set_prop(env, obj, c"rustInline", ret_u32(env, arena.rust_inline_blocks));
            set_prop(env, obj, c"tsInline", ret_u32(env, arena.ts_inline_blocks));
            let _ = (api.set_element)(env, out_arr, i as u32, obj);
        }
    }
    out_arr
}

/// `cl_separate_rgba_parallel(lut: Float32Array, size: number, rgba: Uint8Array, flattenAlpha: boolean, threads?: number)`
///
/// Returns `{ cmyk: Uint8Array, alpha?: Uint8Array }`.
pub unsafe extern "C" fn cb_cl_separate_rgba_parallel(env: napi_env, info: napi_callback_info) -> napi_value {
    let api = fns();
    let (argv, argc, _) = unsafe { get_args::<5>(env, info) };
    if argc < 4 {
        return unsafe { ret_undef(env) };
    }
    let Some(lut) = (unsafe { read_typedarray::<f32>(env, argv[0], NAPI_FLOAT32_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let size = unsafe { arg_u32(env, argv[1]) as usize };
    let Some(rgba) = (unsafe { read_typedarray::<u8>(env, argv[2], NAPI_UINT8_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let mut flatten = false;
    let _ = unsafe { (api.get_value_bool)(env, argv[3], &mut flatten) };
    let threads = if argc >= 5 && !argv[4].is_null() { unsafe { arg_u32(env, argv[4]) as usize } } else { 0 };

    let pixels = rgba.len() / 4;
    let bytes = pixels * 4;
    let table = AxisTable::build(size);
    let mut cmyk = vec![0u8; bytes];
    let mut alpha = if flatten { Vec::new() } else { vec![255u8; pixels] };
    let has_alpha = if flatten {
        separate_rgba_parallel(lut, size, &table, rgba, true, &mut cmyk, None, threads)
    } else {
        separate_rgba_parallel(lut, size, &table, rgba, false, &mut cmyk, Some(&mut alpha), threads)
    };

    let mut obj: napi_value = ptr::null_mut();
    let _ = unsafe { (api.create_object)(env, &mut obj) };
    unsafe {
        set_prop(env, obj, c"cmyk", create_typedarray_copy(env, NAPI_UINT8_ARRAY, &cmyk));
        if !flatten && has_alpha {
            set_prop(env, obj, c"alpha", create_typedarray_copy(env, NAPI_UINT8_ARRAY, &alpha));
        }
    }
    obj
}

/// `cl_proof_rgba_parallel(lut: Float32Array, size: number, rgba: Uint8Array, threads?: number) -> Uint8Array`
pub unsafe extern "C" fn cb_cl_proof_rgba_parallel(env: napi_env, info: napi_callback_info) -> napi_value {
    let (argv, argc, _) = unsafe { get_args::<4>(env, info) };
    if argc < 3 {
        return unsafe { ret_undef(env) };
    }
    let Some(lut) = (unsafe { read_typedarray::<f32>(env, argv[0], NAPI_FLOAT32_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let size = unsafe { arg_u32(env, argv[1]) as usize };
    let Some(rgba) = (unsafe { read_typedarray::<u8>(env, argv[2], NAPI_UINT8_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let threads = if argc >= 4 && !argv[3].is_null() { unsafe { arg_u32(env, argv[3]) as usize } } else { 0 };
    let pixels = rgba.len() / 4;
    let table = AxisTable::build(size);
    let mut out = vec![0u8; pixels * 4];
    proof_rgba_parallel(lut, size, &table, rgba, &mut out, threads);
    unsafe { create_typedarray_copy(env, NAPI_UINT8_ARRAY, &out) }
}

/// `meas_gf_scan_batch(coverages: Uint32Array[], texts: Uint16Array[], slotCovIds: Uint32Array, threads?: number) -> Uint32Array[]`
pub unsafe extern "C" fn cb_meas_gf_scan_batch(env: napi_env, info: napi_callback_info) -> napi_value {
    let api = fns();
    let (argv, argc, _) = unsafe { get_args::<4>(env, info) };
    if argc < 3 {
        return unsafe { ret_undef(env) };
    }
    let mut cov_len: u32 = 0;
    let mut txt_len: u32 = 0;
    if unsafe { (api.get_array_length)(env, argv[0], &mut cov_len) } != NAPI_OK
        || unsafe { (api.get_array_length)(env, argv[1], &mut txt_len) } != NAPI_OK
    {
        return unsafe { ret_undef(env) };
    }
    let mut coverages = Vec::with_capacity(cov_len as usize);
    for i in 0..cov_len {
        let mut el: napi_value = ptr::null_mut();
        let _ = unsafe { (api.get_element)(env, argv[0], i, &mut el) };
        coverages.push(unsafe { read_typedarray::<u32>(env, el, NAPI_UINT32_ARRAY) }.unwrap_or(&[]));
    }
    let mut texts = Vec::with_capacity(txt_len as usize);
    for i in 0..txt_len {
        let mut el: napi_value = ptr::null_mut();
        let _ = unsafe { (api.get_element)(env, argv[1], i, &mut el) };
        texts.push(unsafe { read_typedarray::<u16>(env, el, NAPI_UINT16_ARRAY) }.unwrap_or(&[]));
    }
    let Some(slot_covs) = (unsafe { read_typedarray::<u32>(env, argv[2], NAPI_UINT32_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let threads = if argc >= 4 && !argv[3].is_null() { unsafe { arg_u32(env, argv[3]) as usize } } else { 0 };
    let results = gf_scan_batch(&coverages, &texts, slot_covs, threads);
    let mut out_arr: napi_value = ptr::null_mut();
    if unsafe { (api.create_array_with_length)(env, results.len(), &mut out_arr) } != NAPI_OK {
        return unsafe { ret_undef(env) };
    }
    for (i, missing) in results.iter().enumerate() {
        let ta = unsafe { create_typedarray_copy(env, NAPI_UINT32_ARRAY, missing) };
        let _ = unsafe { (api.set_element)(env, out_arr, i as u32, ta) };
    }
    out_arr
}

/// `shp_measure_words_parallel(fontId, textU16, rangesU32, dir, scriptTag, langId, featId, threads?) -> Int32Array`
pub unsafe extern "C" fn cb_shp_measure_words_parallel(env: napi_env, info: napi_callback_info) -> napi_value {
    let (argv, argc, eng_ptr) = unsafe { get_args::<8>(env, info) };
    if argc < 7 {
        return unsafe { ret_undef(env) };
    }
    let eng = unsafe { &*eng_ptr };
    let font_id = unsafe { arg_u32(env, argv[0]) };
    let Some(text_u16) = (unsafe { read_typedarray::<u16>(env, argv[1], NAPI_UINT16_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let Some(ranges_u32) = (unsafe { read_typedarray::<u32>(env, argv[2], NAPI_UINT32_ARRAY) }) else {
        return unsafe { ret_undef(env) };
    };
    let dir = decode_dir(unsafe { arg_u32(env, argv[3]) });
    let script_tag = unsafe { arg_u32(env, argv[4]) };
    let lang_id = unsafe { arg_u32(env, argv[5]) };
    let feat_id = unsafe { arg_u32(env, argv[6]) };
    let threads = if argc >= 8 && !argv[7].is_null() { unsafe { arg_u32(env, argv[7]) as usize } } else { 0 };
    let advances = measure_words_parallel(
        &eng.shaping.store,
        font_id,
        text_u16,
        ranges_u32,
        dir,
        script_tag,
        lang_id,
        feat_id,
        threads,
    );
    unsafe { create_typedarray_copy(env, NAPI_INT32_ARRAY, &advances) }
}
