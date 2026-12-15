//! TeX/Liang hyphenation over the WASM C ABI (#2190).
//!
//! JavaScript stages pattern UTF-8 bytes in `hy_buf`, calls `hy_load` to
//! compile a `HyphenDict` once per locale, then writes each lowercased word's
//! UTF-16 code units into `hy_word_buf`, calls `hy_hyphenate`, and reads the
//! UTF-16 break offsets from `hy_breaks_ptr`. All scratch buffers are reused
//! across calls with zero per-word allocations.

use std::cell::UnsafeCell;

use postext_hyphen::HyphenDict;

struct Scratch {
    raw: Vec<u8>,
    word: Vec<u16>,
    points: Vec<u8>,
    breaks: Vec<u16>,
}

impl Scratch {
    const fn new() -> Self {
        Self { raw: Vec::new(), word: Vec::new(), points: Vec::new(), breaks: Vec::new() }
    }
}

thread_local! {
    static SCRATCH: UnsafeCell<Scratch> = const { UnsafeCell::new(Scratch::new()) };
}

fn with_scratch<R>(f: impl FnOnce(&mut Scratch) -> R) -> R {
    SCRATCH.with(|cell| {
        // SAFETY: WASM calls are non-reentrant and single-threaded.
        f(unsafe { &mut *cell.get() })
    })
}

/// Scratch byte buffer for staging UTF-8 pattern data before `hy_load`.
#[unsafe(no_mangle)]
pub extern "C" fn hy_buf(len: usize) -> *mut u8 {
    with_scratch(|s| {
        s.raw.resize(len, 0);
        s.raw.as_mut_ptr()
    })
}

/// Compiles newline-separated UTF-8 patterns at `[ptr..ptr + len]` into a
/// `HyphenDict`. Returns null if the bytes are not valid UTF-8.
///
/// # Safety
/// `ptr` must be valid for reads of `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hy_load(ptr: *const u8, len: usize) -> *mut HyphenDict {
    let bytes = if len == 0 { &[] } else { unsafe { std::slice::from_raw_parts(ptr, len) } };
    let Ok(text) = std::str::from_utf8(bytes) else {
        return std::ptr::null_mut();
    };
    Box::into_raw(Box::new(HyphenDict::from_patterns(text)))
}

/// Frees a `HyphenDict` returned by `hy_load`.
///
/// # Safety
/// `dict` must come from `hy_load` (or be null) and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hy_free(dict: *mut HyphenDict) {
    if !dict.is_null() {
        drop(unsafe { Box::from_raw(dict) });
    }
}

/// Scratch UTF-16 buffer for staging a lowercased word of `len` code units.
/// Word-boundary `_` sentinels are pre-filled at both ends, and the returned
/// pointer points to the first word code unit so JavaScript writes `0..len`
/// with zero copying.
#[unsafe(no_mangle)]
pub extern "C" fn hy_word_buf(len: usize) -> *mut u16 {
    with_scratch(|s| {
        s.word.resize(len + 2, 0);
        s.word[0] = b'_' as u16;
        s.word[len + 1] = b'_' as u16;
        // SAFETY: `s.word.len() == len + 2 >= 2`, so offset 1 is in bounds.
        unsafe { s.word.as_mut_ptr().add(1) }
    })
}

/// Hyphenates the `word_len` UTF-16 code units staged via `hy_word_buf`,
/// writing UTF-16 break offsets into `hy_breaks_ptr` and returning the count.
///
/// # Safety
/// `dict` must be a valid pointer returned by `hy_load`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn hy_hyphenate(
    dict: *const HyphenDict,
    word_len: usize,
    left_min: u32,
    right_min: u32,
) -> usize {
    if dict.is_null() {
        return 0;
    }
    let dict = unsafe { &*dict };
    with_scratch(|s| {
        if s.word.len() < word_len + 2 {
            return 0;
        }
        dict.hyphenate_padded(
            &s.word[..word_len + 2],
            left_min as usize,
            right_min as usize,
            &mut s.points,
            &mut s.breaks,
        )
    })
}

/// Pointer to the UTF-16 break offsets written by the last `hy_hyphenate`.
#[unsafe(no_mangle)]
pub extern "C" fn hy_breaks_ptr() -> *const u16 {
    with_scratch(|s| s.breaks.as_ptr())
}
