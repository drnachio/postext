//! Unicode 18 UAX #9 BiDi over the WASM C ABI (#2201).
//!
//! JavaScript writes a paragraph's UTF-16 code units into `bidi_text_buf` (and
//! any directional isolates into `bidi_isolates_buf`), calls `bidi_resolve`,
//! and copies `levels` (`bidi_levels_ptr`) and `classes` (`bidi_classes_ptr`).
//! Class-only resolution (`BidiTest.txt`), L1 (`bidi_line_levels`), and L2
//! (`bidi_visual_order`) are also exposed over the same reusable scratch buffers.

use std::cell::UnsafeCell;

use postext_bidi::{Isolate, WorkBuf, line_levels, resolve_classes, resolve_paragraph, visual_order};

struct Scratch {
    text: Vec<u16>,
    isolates_raw: Vec<u32>,
    isolates: Vec<Isolate>,
    classes: Vec<u8>,
    levels: Vec<u8>,
    line_out: Vec<u8>,
    order_out: Vec<u32>,
    work: WorkBuf,
}

impl Scratch {
    const fn new() -> Self {
        Self {
            text: Vec::new(),
            isolates_raw: Vec::new(),
            isolates: Vec::new(),
            classes: Vec::new(),
            levels: Vec::new(),
            line_out: Vec::new(),
            order_out: Vec::new(),
            work: WorkBuf::new(),
        }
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

/// Scratch UTF-16 buffer for staging paragraph text before `bidi_resolve`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_text_buf(len: usize) -> *mut u16 {
    with_scratch(|s| {
        s.text.resize(len, 0);
        s.text.as_mut_ptr()
    })
}

/// Scratch `u32` buffer for staging `count` isolates as `[start, end, rtl]` triples.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_isolates_buf(count: usize) -> *mut u32 {
    with_scratch(|s| {
        s.isolates_raw.resize(count * 3, 0);
        s.isolates_raw.as_mut_ptr()
    })
}

/// Resolves the paragraph staged in `bidi_text_buf` (`0..text_len`) with
/// `isolates_count` triples from `bidi_isolates_buf`.
///
/// `base_level`: `-1` for auto, `0` for LTR, `1` for RTL.
/// `arabic_lead`: nonzero for `BidiOptions.arabicNumbers`.
/// Returns the resolved `paragraph_level` (`0` or `1`); outputs are read from
/// `bidi_levels_ptr` and `bidi_classes_ptr` (each `text_len` bytes).
#[unsafe(no_mangle)]
pub extern "C" fn bidi_resolve(text_len: usize, base_level: i32, isolates_count: usize, arabic_lead: u32) -> u32 {
    with_scratch(|s| {
        let n = text_len.min(s.text.len());
        s.isolates.clear();
        let max_iso = isolates_count.min(s.isolates_raw.len() / 3);
        for k in 0..max_iso {
            let base = k * 3;
            s.isolates.push(Isolate {
                start: s.isolates_raw[base],
                end: s.isolates_raw[base + 1],
                rtl: s.isolates_raw[base + 2] != 0,
            });
        }
        let bl = base_level.clamp(-1, 1) as i8;
        let par = resolve_paragraph(
            &s.text[..n],
            bl,
            &s.isolates,
            arabic_lead != 0,
            &mut s.work,
            &mut s.classes,
            &mut s.levels,
        );
        u32::from(par)
    })
}

/// Scratch byte buffer for staging class codes before `bidi_resolve_classes`
/// or `bidi_line_levels`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_classes_in_buf(len: usize) -> *mut u8 {
    with_scratch(|s| {
        s.classes.resize(len, 0);
        s.classes.as_mut_ptr()
    })
}

/// Scratch byte buffer for staging embedding levels before `bidi_line_levels`
/// or `bidi_visual_order`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_levels_in_buf(len: usize) -> *mut u8 {
    with_scratch(|s| {
        s.levels.resize(len, 0);
        s.levels.as_mut_ptr()
    })
}

/// Resolves class codes staged in `bidi_classes_in_buf` (`0..len`) without
/// character text (skips N0 bracket pairing, matching `BidiTest.txt`).
/// Returns the resolved `paragraph_level` (`0` or `1`); levels are at
/// `bidi_levels_ptr`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_resolve_classes(len: usize, base_level: i32, arabic_lead: u32) -> u32 {
    with_scratch(|s| {
        let n = len.min(s.classes.len());
        let bl = base_level.clamp(-1, 1) as i8;
        let par = resolve_classes(&s.classes[..n], bl, None, None, arabic_lead != 0, &mut s.work, &mut s.levels);
        u32::from(par)
    })
}

/// Pointer to the resolved `u8` embedding levels from the last `bidi_resolve`
/// or `bidi_resolve_classes`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_levels_ptr() -> *const u8 {
    with_scratch(|s| s.levels.as_ptr())
}

/// Pointer to the original `u8` `Bidi_Class` codes from the last `bidi_resolve`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_classes_ptr() -> *const u8 {
    with_scratch(|s| s.classes.as_ptr())
}

/// Applies rule L1 to `levels[start..end]` and `classes[start..end]` currently
/// staged in `bidi_levels_in_buf`/`bidi_classes_in_buf` (or produced by
/// `bidi_resolve`), writing the adjusted line levels into `bidi_line_levels_ptr`
/// and returning their length.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_line_levels(par_level: u32, start: usize, end: usize) -> usize {
    with_scratch(|s| {
        line_levels(par_level as u8, &s.levels, &s.classes, start, end, &mut s.line_out);
        s.line_out.len()
    })
}

/// Pointer to the `u8` line levels written by the last `bidi_line_levels`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_line_levels_ptr() -> *const u8 {
    with_scratch(|s| s.line_out.as_ptr())
}

/// Applies rule L2 to `levels[start..end]` staged in `bidi_levels_in_buf`
/// (with total buffer slice `0..len`), writing visual-order `u32` indices into
/// `bidi_order_ptr` and returning their count.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_visual_order(len: usize, start: usize, end: usize) -> usize {
    with_scratch(|s| {
        let n = len.min(s.levels.len());
        visual_order(&s.levels[..n], start, end, &mut s.order_out);
        s.order_out.len()
    })
}

/// Pointer to the `u32` visual-order indices written by the last `bidi_visual_order`.
#[unsafe(no_mangle)]
pub extern "C" fn bidi_order_ptr() -> *const u32 {
    with_scratch(|s| s.order_out.as_ptr())
}
