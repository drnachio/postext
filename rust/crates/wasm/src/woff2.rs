//! Pure-Rust WOFF2 decompression over the WASM C ABI (#2406).
//!
//! Uses `wuff` (MIT) + `brotli-decompressor` inside the unified `postext-wasm`
//! binary so WOFF2 font decoding works synchronously and asynchronously in
//! every host (Node, Bun, browser, worker, CDN) without Emscripten `wawoff2`.

use std::cell::UnsafeCell;

struct Scratch {
    input: Vec<u8>,
    output: Vec<u8>,
}

impl Scratch {
    const fn new() -> Self {
        Self { input: Vec::new(), output: Vec::new() }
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

/// Scratch input buffer for staging WOFF2 bytes before `woff2_decompress`.
#[unsafe(no_mangle)]
pub extern "C" fn woff2_in_buf(len: usize) -> *mut u8 {
    with_scratch(|s| {
        s.input.resize(len, 0);
        s.input.as_mut_ptr()
    })
}

/// Decompresses the WOFF2 binary staged in `woff2_in_buf[..len]` to raw
/// TrueType/OpenType bytes. Returns the output byte length on success, or `0`
/// on invalid input.
#[unsafe(no_mangle)]
pub extern "C" fn woff2_decompress(len: usize) -> usize {
    with_scratch(|s| {
        let n = len.min(s.input.len());
        match wuff::decompress_woff2(&s.input[..n]) {
            Ok(bytes) => {
                let out_len = bytes.len();
                s.output = bytes;
                out_len
            }
            Err(_) => {
                s.output.clear();
                0
            }
        }
    })
}

/// Pointer to the decompressed TTF/OTF bytes from the last `woff2_decompress`.
#[unsafe(no_mangle)]
pub extern "C" fn woff2_out_ptr() -> *const u8 {
    with_scratch(|s| s.output.as_ptr())
}

/// Releases the WOFF2 staging and output buffers back to linear memory.
#[unsafe(no_mangle)]
pub extern "C" fn woff2_clear() {
    with_scratch(|s| {
        s.input = Vec::new();
        s.output = Vec::new();
    });
}
