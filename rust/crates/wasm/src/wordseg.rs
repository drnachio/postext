//! SEA word segmentation over the WASM C ABI (#2201).
//!
//! JavaScript stages `ALPHABET` UTF-16 code units in `ws_alpha_buf` and the
//! inflated front-coded ASCII `WORDS` bytes in `ws_words_buf`, calls `ws_load`
//! once per script to build a flat CSR trie in linear memory (eliminating the
//! multi-MB V8 `Set<string>`), then writes each run's UTF-16 code units into
//! `ws_text_buf`, calls `ws_segment`, and reads relative UTF-16 break offsets
//! from `ws_breaks_ptr`.

use std::cell::UnsafeCell;

use postext_wordseg::{WordSegDict, WorkBuf};

struct Scratch {
    alpha: Vec<u16>,
    words: Vec<u8>,
    text: Vec<u16>,
    work: WorkBuf,
    breaks: Vec<u32>,
}

impl Scratch {
    const fn new() -> Self {
        Self { alpha: Vec::new(), words: Vec::new(), text: Vec::new(), work: WorkBuf::new(), breaks: Vec::new() }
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

/// Scratch UTF-16 buffer for staging `ALPHABET` before `ws_load`.
#[unsafe(no_mangle)]
pub extern "C" fn ws_alpha_buf(len: usize) -> *mut u16 {
    with_scratch(|s| {
        s.alpha.resize(len, 0);
        s.alpha.as_mut_ptr()
    })
}

/// Scratch byte buffer for staging front-coded ASCII `WORDS` before `ws_load`.
#[unsafe(no_mangle)]
pub extern "C" fn ws_words_buf(len: usize) -> *mut u8 {
    with_scratch(|s| {
        s.words.resize(len, 0);
        s.words.as_mut_ptr()
    })
}

/// Compiles the staged `alpha[..alpha_len]` and `words[..words_len]` into a
/// `WordSegDict` in linear memory and returns an owned pointer.
#[unsafe(no_mangle)]
pub extern "C" fn ws_load(alpha_len: usize, prefix: u32, words_len: usize, longest: u32) -> *mut WordSegDict {
    with_scratch(|s| {
        let alpha = &s.alpha[..alpha_len.min(s.alpha.len())];
        let words = &s.words[..words_len.min(s.words.len())];
        let dict = WordSegDict::from_packed(alpha, prefix as usize, words, longest as usize);
        // Release the staging buffer memory after compilation so linear memory
        // stays compact (Khmer's inflated ASCII stream is ~350 KB).
        s.words = Vec::new();
        Box::into_raw(Box::new(dict))
    })
}

/// Frees a `WordSegDict` returned by `ws_load`.
///
/// # Safety
/// `dict` must come from `ws_load` (or be null) and not be used afterwards.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_free(dict: *mut WordSegDict) {
    if !dict.is_null() {
        drop(unsafe { Box::from_raw(dict) });
    }
}

/// Scratch UTF-16 buffer for staging a script run of `len` code units.
#[unsafe(no_mangle)]
pub extern "C" fn ws_text_buf(len: usize) -> *mut u16 {
    with_scratch(|s| {
        s.text.resize(len, 0);
        s.text.as_mut_ptr()
    })
}

/// Segments the `len` UTF-16 code units staged via `ws_text_buf`, writing
/// relative break offsets into `ws_breaks_ptr` and returning the break count.
///
/// # Safety
/// `dict` must be a valid pointer returned by `ws_load`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn ws_segment(dict: *const WordSegDict, len: usize) -> usize {
    if dict.is_null() {
        return 0;
    }
    let dict = unsafe { &*dict };
    with_scratch(|s| {
        let n = len.min(s.text.len());
        dict.segment(&s.text[..n], &mut s.work, &mut s.breaks)
    })
}

/// Pointer to the relative `u32` break offsets written by the last `ws_segment`.
#[unsafe(no_mangle)]
pub extern "C" fn ws_breaks_ptr() -> *const u32 {
    with_scratch(|s| s.breaks.as_ptr())
}
