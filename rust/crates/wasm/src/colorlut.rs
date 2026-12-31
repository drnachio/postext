//! Tetrahedral 3D RGB LUT separation (CMYK) and soft-proofing (sRGB) over the
//! WASM C ABI (#2350).

use std::cell::UnsafeCell;

use postext_colorlut::{AxisTable, proof_rgba_with_table, separate_rgba_with_table};

struct Scratch {
    lut: Vec<f32>,
    lut_size: usize,
    lut_channels: usize,
    table: Option<AxisTable>,
    rgba: Vec<u8>,
    out: Vec<u8>,
    alpha: Vec<u8>,
}

impl Scratch {
    const fn new() -> Self {
        Self {
            lut: Vec::new(),
            lut_size: 0,
            lut_channels: 0,
            table: None,
            rgba: Vec::new(),
            out: Vec::new(),
            alpha: Vec::new(),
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

/// One sample of the black-only ramp, in DeviceGray byte units.
#[unsafe(no_mangle)]
pub extern "C" fn cl_gray_dot_value(y: f64, solid: f64, gain: f64) -> u32 {
    u32::from(postext_colorlut::gray_dot_value(y, solid, gain))
}

/// Scratch `f32` buffer for uploading a flattened `size³ × channels` LUT.
#[unsafe(no_mangle)]
pub extern "C" fn cl_lut_buf(len: usize) -> *mut f32 {
    with_scratch(|s| {
        s.lut.resize(len, 0.0);
        s.lut.as_mut_ptr()
    })
}

/// Commits the LUT currently staged in `cl_lut_buf` with grid `size` and
/// `channels` (`3` for soft-proof RGB, `4` for CMYK separation). Returns `1`
/// on success, `0` if invalid.
#[unsafe(no_mangle)]
pub extern "C" fn cl_set_lut(size: usize, channels: usize) -> u32 {
    with_scratch(|s| {
        let required = size.checked_mul(size).and_then(|v| v.checked_mul(size)).and_then(|v| v.checked_mul(channels));
        let Some(req) = required else {
            return 0;
        };
        if size < 2 || (channels != 3 && channels != 4) || s.lut.len() < req {
            return 0;
        }
        if s.lut_size != size || s.table.is_none() {
            s.table = Some(AxisTable::build(size));
        }
        s.lut_size = size;
        s.lut_channels = channels;
        1
    })
}

/// Scratch RGBA byte buffer for staging a chunk of input pixels (`pixels * 4` bytes).
#[unsafe(no_mangle)]
pub extern "C" fn cl_rgba_buf(len_bytes: usize) -> *mut u8 {
    with_scratch(|s| {
        s.rgba.resize(len_bytes, 0);
        s.rgba.as_mut_ptr()
    })
}

/// Pointer to the output buffer (`pixels * 4` bytes: CMYK for `cl_separate_rgba`,
/// proofed RGBA for `cl_proof_rgba`).
#[unsafe(no_mangle)]
pub extern "C" fn cl_out_ptr() -> *const u8 {
    with_scratch(|s| s.out.as_ptr())
}

/// Pointer to the alpha plane (`pixels` bytes) written by `cl_separate_rgba`
/// when `flatten_alpha == 0`.
#[unsafe(no_mangle)]
pub extern "C" fn cl_alpha_ptr() -> *const u8 {
    with_scratch(|s| s.alpha.as_ptr())
}

/// Separates `pixels` RGBA pixels from `cl_rgba_buf` through the active
/// 4-channel LUT into `cl_out_ptr` (and `cl_alpha_ptr` when `flatten_alpha == 0`).
/// Returns `1` iff `flatten_alpha == 0` and any pixel had `alpha < 255`.
#[unsafe(no_mangle)]
pub extern "C" fn cl_separate_rgba(pixels: usize, flatten_alpha: u32) -> u32 {
    with_scratch(|s| {
        if s.lut_channels != 4 || s.lut_size < 2 {
            return 0;
        }
        let Some(table) = s.table.as_ref() else {
            return 0;
        };
        let n = pixels.min(s.rgba.len() / 4);
        let bytes = n * 4;
        s.out.resize(bytes, 0);
        let flatten = flatten_alpha != 0;
        let has_alpha = if flatten {
            separate_rgba_with_table(&s.lut, s.lut_size, table, &s.rgba[..bytes], true, &mut s.out[..bytes], None)
        } else {
            s.alpha.resize(n, 255);
            separate_rgba_with_table(
                &s.lut,
                s.lut_size,
                table,
                &s.rgba[..bytes],
                false,
                &mut s.out[..bytes],
                Some(&mut s.alpha[..n]),
            )
        };
        u32::from(has_alpha)
    })
}

/// Soft-proofs `pixels` RGBA pixels from `cl_rgba_buf` through the active
/// 3-channel LUT into `cl_out_ptr`, preserving each pixel's alpha channel.
/// Returns `1` on success, `0` if no 3-channel LUT is loaded.
#[unsafe(no_mangle)]
pub extern "C" fn cl_proof_rgba(pixels: usize) -> u32 {
    with_scratch(|s| {
        if s.lut_channels != 3 || s.lut_size < 2 {
            return 0;
        }
        let Some(table) = s.table.as_ref() else {
            return 0;
        };
        let n = pixels.min(s.rgba.len() / 4);
        let bytes = n * 4;
        s.out.resize(bytes, 0);
        proof_rgba_with_table(&s.lut, s.lut_size, table, &s.rgba[..bytes], &mut s.out[..bytes]);
        1
    })
}
