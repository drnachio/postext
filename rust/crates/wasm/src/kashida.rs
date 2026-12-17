//! Arabic kashida pattern engine over the WASM C ABI (#2350).

use std::cell::UnsafeCell;

use postext_kashida::{KashidaPoint, WorkBuf, find_kashida_points};

struct Scratch {
    text: Vec<u16>,
    points: Vec<KashidaPoint>,
    out_raw: Vec<u32>,
    work: WorkBuf,
}

impl Scratch {
    const fn new() -> Self {
        Self { text: Vec::new(), points: Vec::new(), out_raw: Vec::new(), work: WorkBuf::new() }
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

/// Scratch UTF-16 buffer for staging a word before `ka_find_points`.
#[unsafe(no_mangle)]
pub extern "C" fn ka_text_buf(len: usize) -> *mut u16 {
    with_scratch(|s| {
        s.text.resize(len, 0);
        s.text.as_mut_ptr()
    })
}

/// Finds kashida insertion points for `text[..text_len]` under built-in
/// `preset_id` (`0` = naskh, `1` = simple, `2` = nastaliq).
///
/// Writes `[offset, index, priority]` triples into `ka_out_ptr` and returns
/// the number of points found.
#[unsafe(no_mangle)]
pub extern "C" fn ka_find_points(text_len: usize, preset_id: u32) -> usize {
    with_scratch(|s| {
        let n = text_len.min(s.text.len());
        find_kashida_points(&s.text[..n], preset_id, &mut s.work, &mut s.points);
        s.out_raw.clear();
        s.out_raw.reserve(s.points.len() * 3);
        for p in &s.points {
            s.out_raw.push(p.offset);
            s.out_raw.push(p.index);
            s.out_raw.push(u32::from(p.priority));
        }
        s.points.len()
    })
}

/// Pointer to flat `[offset, index, priority]` `u32` triples written by the
/// last `ka_find_points`.
#[unsafe(no_mangle)]
pub extern "C" fn ka_out_ptr() -> *const u32 {
    with_scratch(|s| s.out_raw.as_ptr())
}
