//! Minimal, zero-dependency dynamic N-API v8 bindings (#2409).
//!
//! Resolves the ~25 N-API C symbols once at `napi_register_module_v1` time from
//! the host Node.js or Bun binary (`dlsym(RTLD_DEFAULT, ...)` on Unix,
//! `GetProcAddress(GetModuleHandleA(NULL), ...)` on Windows). That eliminates
//! link-time undefined symbols across macOS, Linux (glibc/musl), and Windows so
//! `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass
//! cleanly with zero custom linker flags or proc-macro dependencies.

#![allow(non_camel_case_types, dead_code, clippy::missing_transmute_annotations)]

use std::ffi::{CStr, c_char, c_void};
use std::sync::OnceLock;

pub type napi_env = *mut c_void;
pub type napi_value = *mut c_void;
pub type napi_ref = *mut c_void;
pub type napi_callback_info = *mut c_void;
pub type napi_status = i32;
pub type napi_typedarray_type = i32;

pub const NAPI_OK: napi_status = 0;

pub const NAPI_UINT8_ARRAY: napi_typedarray_type = 1;
pub const NAPI_UINT16_ARRAY: napi_typedarray_type = 4;
pub const NAPI_INT32_ARRAY: napi_typedarray_type = 5;
pub const NAPI_UINT32_ARRAY: napi_typedarray_type = 6;
pub const NAPI_FLOAT32_ARRAY: napi_typedarray_type = 7;
pub const NAPI_FLOAT64_ARRAY: napi_typedarray_type = 8;

pub const NAPI_DEFAULT: u32 = 0;
pub const NAPI_WRITABLE: u32 = 1 << 0;
pub const NAPI_ENUMERABLE: u32 = 1 << 1;
pub const NAPI_CONFIGURABLE: u32 = 1 << 2;
pub const NAPI_DEFAULT_JSPROPERTY: u32 = NAPI_WRITABLE | NAPI_ENUMERABLE | NAPI_CONFIGURABLE;

pub type napi_callback = Option<unsafe extern "C" fn(napi_env, napi_callback_info) -> napi_value>;
pub type napi_cleanup_hook = Option<unsafe extern "C" fn(*mut c_void)>;

#[repr(C)]
pub struct napi_property_descriptor {
    pub utf8name: *const c_char,
    pub name: napi_value,
    pub method: napi_callback,
    pub getter: napi_callback,
    pub setter: napi_callback,
    pub value: napi_value,
    pub attributes: u32,
    pub data: *mut c_void,
}

pub struct NapiFns {
    pub define_properties:
        unsafe extern "C" fn(napi_env, napi_value, usize, *const napi_property_descriptor) -> napi_status,
    pub get_cb_info: unsafe extern "C" fn(
        napi_env,
        napi_callback_info,
        *mut usize,
        *mut napi_value,
        *mut napi_value,
        *mut *mut c_void,
    ) -> napi_status,
    pub get_undefined: unsafe extern "C" fn(napi_env, *mut napi_value) -> napi_status,
    pub get_null: unsafe extern "C" fn(napi_env, *mut napi_value) -> napi_status,
    pub get_boolean: unsafe extern "C" fn(napi_env, bool, *mut napi_value) -> napi_status,
    pub get_value_bool: unsafe extern "C" fn(napi_env, napi_value, *mut bool) -> napi_status,
    pub get_value_int32: unsafe extern "C" fn(napi_env, napi_value, *mut i32) -> napi_status,
    pub get_value_uint32: unsafe extern "C" fn(napi_env, napi_value, *mut u32) -> napi_status,
    pub get_value_double: unsafe extern "C" fn(napi_env, napi_value, *mut f64) -> napi_status,
    pub get_value_string_utf8:
        unsafe extern "C" fn(napi_env, napi_value, *mut c_char, usize, *mut usize) -> napi_status,
    pub create_int32: unsafe extern "C" fn(napi_env, i32, *mut napi_value) -> napi_status,
    pub create_uint32: unsafe extern "C" fn(napi_env, u32, *mut napi_value) -> napi_status,
    pub create_double: unsafe extern "C" fn(napi_env, f64, *mut napi_value) -> napi_status,
    pub create_object: unsafe extern "C" fn(napi_env, *mut napi_value) -> napi_status,
    pub create_array_with_length: unsafe extern "C" fn(napi_env, usize, *mut napi_value) -> napi_status,
    pub get_array_length: unsafe extern "C" fn(napi_env, napi_value, *mut u32) -> napi_status,
    pub get_element: unsafe extern "C" fn(napi_env, napi_value, u32, *mut napi_value) -> napi_status,
    pub set_element: unsafe extern "C" fn(napi_env, napi_value, u32, napi_value) -> napi_status,
    pub set_named_property: unsafe extern "C" fn(napi_env, napi_value, *const c_char, napi_value) -> napi_status,
    pub create_arraybuffer: unsafe extern "C" fn(napi_env, usize, *mut *mut c_void, *mut napi_value) -> napi_status,
    pub create_typedarray:
        unsafe extern "C" fn(napi_env, napi_typedarray_type, usize, napi_value, usize, *mut napi_value) -> napi_status,
    pub get_typedarray_info: unsafe extern "C" fn(
        napi_env,
        napi_value,
        *mut napi_typedarray_type,
        *mut usize,
        *mut *mut c_void,
        *mut napi_value,
        *mut usize,
    ) -> napi_status,
    pub is_typedarray: unsafe extern "C" fn(napi_env, napi_value, *mut bool) -> napi_status,
    pub create_reference: unsafe extern "C" fn(napi_env, napi_value, u32, *mut napi_ref) -> napi_status,
    pub delete_reference: unsafe extern "C" fn(napi_env, napi_ref) -> napi_status,
    pub get_reference_value: unsafe extern "C" fn(napi_env, napi_ref, *mut napi_value) -> napi_status,
    pub add_env_cleanup_hook: Option<unsafe extern "C" fn(napi_env, napi_cleanup_hook, *mut c_void) -> napi_status>,
}

// SAFETY: NapiFns only holds C function pointers resolved from the host process image.
unsafe impl Sync for NapiFns {}
unsafe impl Send for NapiFns {}

static FNS: OnceLock<NapiFns> = OnceLock::new();

#[cfg(unix)]
unsafe fn resolve_symbol(name: &CStr) -> *mut c_void {
    unsafe extern "C" {
        fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    }
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    ))]
    const RTLD_DEFAULT: *mut c_void = (-2isize) as *mut c_void;
    #[cfg(not(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd"
    )))]
    const RTLD_DEFAULT: *mut c_void = std::ptr::null_mut();

    unsafe { dlsym(RTLD_DEFAULT, name.as_ptr()) }
}

#[cfg(windows)]
unsafe fn resolve_symbol(name: &CStr) -> *mut c_void {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetModuleHandleA(lp_module_name: *const c_char) -> *mut c_void;
        fn GetProcAddress(h_module: *mut c_void, lp_proc_name: *const c_char) -> *mut c_void;
    }
    unsafe {
        let hmod = GetModuleHandleA(std::ptr::null());
        if hmod.is_null() {
            return std::ptr::null_mut();
        }
        GetProcAddress(hmod, name.as_ptr())
    }
}

macro_rules! load_fn {
    ($sym:literal) => {{
        let ptr = unsafe { resolve_symbol(CStr::from_bytes_with_nul_unchecked(concat!($sym, "\0").as_bytes())) };
        assert!(!ptr.is_null(), concat!("postext-native: missing N-API symbol ", $sym));
        unsafe { std::mem::transmute(ptr) }
    }};
}

macro_rules! load_opt_fn {
    ($sym:literal) => {{
        let ptr = unsafe { resolve_symbol(CStr::from_bytes_with_nul_unchecked(concat!($sym, "\0").as_bytes())) };
        if ptr.is_null() { None } else { Some(unsafe { std::mem::transmute(ptr) }) }
    }};
}

pub fn fns() -> &'static NapiFns {
    FNS.get_or_init(|| NapiFns {
        define_properties: load_fn!("napi_define_properties"),
        get_cb_info: load_fn!("napi_get_cb_info"),
        get_undefined: load_fn!("napi_get_undefined"),
        get_null: load_fn!("napi_get_null"),
        get_boolean: load_fn!("napi_get_boolean"),
        get_value_bool: load_fn!("napi_get_value_bool"),
        get_value_int32: load_fn!("napi_get_value_int32"),
        get_value_uint32: load_fn!("napi_get_value_uint32"),
        get_value_double: load_fn!("napi_get_value_double"),
        get_value_string_utf8: load_fn!("napi_get_value_string_utf8"),
        create_int32: load_fn!("napi_create_int32"),
        create_uint32: load_fn!("napi_create_uint32"),
        create_double: load_fn!("napi_create_double"),
        create_object: load_fn!("napi_create_object"),
        create_array_with_length: load_fn!("napi_create_array_with_length"),
        get_array_length: load_fn!("napi_get_array_length"),
        get_element: load_fn!("napi_get_element"),
        set_element: load_fn!("napi_set_element"),
        set_named_property: load_fn!("napi_set_named_property"),
        create_arraybuffer: load_fn!("napi_create_arraybuffer"),
        create_typedarray: load_fn!("napi_create_typedarray"),
        get_typedarray_info: load_fn!("napi_get_typedarray_info"),
        is_typedarray: load_fn!("napi_is_typedarray"),
        create_reference: load_fn!("napi_create_reference"),
        delete_reference: load_fn!("napi_delete_reference"),
        get_reference_value: load_fn!("napi_get_reference_value"),
        add_env_cleanup_hook: load_opt_fn!("napi_add_env_cleanup_hook"),
    })
}
