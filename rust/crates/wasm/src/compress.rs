//! DEFLATE, zlib, and PKZIP codec over the WASM C ABI (#2404).
//!
//! JavaScript stages input bytes into `cmp_in_buf`, invokes one of
//! `cmp_inflate_raw`, `cmp_deflate_raw`, `cmp_unzlib`, `cmp_zlib`, `cmp_zip`,
//! or `cmp_unzip`, and reads output bytes from `cmp_out_ptr` (`cmp_out_len`).

use std::cell::UnsafeCell;

use postext_compress::{CompressError, ZipEntryInput, deflate_raw, inflate_raw, unzip, unzlib, zip, zlib};

struct Scratch {
    input: Vec<u8>,
    output: Vec<u8>,
    last_err: u32,
}

impl Scratch {
    const fn new() -> Self {
        Self { input: Vec::new(), output: Vec::new(), last_err: 0 }
    }

    fn set_result(&mut self, res: Result<Vec<u8>, CompressError>) -> u32 {
        match res {
            Ok(bytes) => {
                self.output = bytes;
                self.last_err = 0;
                1
            }
            Err(err) => {
                self.output.clear();
                self.last_err = err.code();
                0
            }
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

/// Scratch input buffer for staging bytes before a `cmp_*` call.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_in_buf(len: usize) -> *mut u8 {
    with_scratch(|s| {
        s.input.resize(len, 0);
        s.input.as_mut_ptr()
    })
}

/// Pointer to the output bytes from the last successful `cmp_*` call.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_out_ptr() -> *const u8 {
    with_scratch(|s| s.output.as_ptr())
}

/// Byte length of the output buffer from the last successful `cmp_*` call.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_out_len() -> usize {
    with_scratch(|s| s.output.len())
}

/// Error code from the last `cmp_*` call (`0` = ok).
#[unsafe(no_mangle)]
pub extern "C" fn cmp_last_err() -> u32 {
    with_scratch(|s| s.last_err)
}

/// Inflates raw DEFLATE bytes in `cmp_in_buf[..in_len]`.
/// `max_out == 0` means unbounded; otherwise fails with error code 3 if exceeded.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_inflate_raw(in_len: usize, max_out: usize) -> u32 {
    with_scratch(|s| {
        let n = in_len.min(s.input.len());
        let res = inflate_raw(&s.input[..n], max_out);
        s.set_result(res)
    })
}

/// Deflates `cmp_in_buf[..in_len]` into a raw DEFLATE stream at `level` (`0..=9`).
#[unsafe(no_mangle)]
pub extern "C" fn cmp_deflate_raw(in_len: usize, level: u32) -> u32 {
    with_scratch(|s| {
        let n = in_len.min(s.input.len());
        s.output = deflate_raw(&s.input[..n], level.min(9) as u8);
        s.last_err = 0;
        1
    })
}

/// Inflates a zlib stream in `cmp_in_buf[..in_len]`, verifying header & Adler-32.
/// `max_out == 0` means unbounded; otherwise fails with error code 3 if exceeded.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_unzlib(in_len: usize, max_out: usize) -> u32 {
    with_scratch(|s| {
        let n = in_len.min(s.input.len());
        let res = unzlib(&s.input[..n], max_out);
        s.set_result(res)
    })
}

/// Compresses `cmp_in_buf[..in_len]` into a zlib stream at `level` (`0..=9`).
#[unsafe(no_mangle)]
pub extern "C" fn cmp_zlib(in_len: usize, level: u32) -> u32 {
    with_scratch(|s| {
        let n = in_len.min(s.input.len());
        s.output = zlib(&s.input[..n], level.min(9) as u8);
        s.last_err = 0;
        1
    })
}

fn read_u16_le(buf: &[u8], pos: usize) -> Option<u16> {
    let slice = buf.get(pos..pos + 2)?;
    Some(u16::from_le_bytes([slice[0], slice[1]]))
}

fn read_u32_le(buf: &[u8], pos: usize) -> Option<u32> {
    let slice = buf.get(pos..pos + 4)?;
    Some(u32::from_le_bytes([slice[0], slice[1], slice[2], slice[3]]))
}

/// Creates a PKZIP archive from a packed manifest in `cmp_in_buf[..in_len]`:
/// `count: u32`, then `count` entries of:
/// `name_len: u32, data_len: u32, level: u8, reserved: u8, dos_time: u16, dos_date: u16, name, data`.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_zip(in_len: usize) -> u32 {
    with_scratch(|s| {
        let n = in_len.min(s.input.len());
        let buf = &s.input[..n];
        let Some(count) = read_u32_le(buf, 0) else {
            return s.set_result(Err(CompressError::InvalidZip));
        };
        let mut pos = 4usize;
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let Some(name_len) = read_u32_le(buf, pos).map(|v| v as usize) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            let Some(data_len) = read_u32_le(buf, pos + 4).map(|v| v as usize) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            let Some(&level) = buf.get(pos + 8) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            let Some(dos_time) = read_u16_le(buf, pos + 10) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            let Some(dos_date) = read_u16_le(buf, pos + 12) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            let name_start = pos + 14;
            let Some(data_start) = name_start.checked_add(name_len) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            let Some(next_pos) = data_start.checked_add(data_len) else {
                return s.set_result(Err(CompressError::InvalidZip));
            };
            if next_pos > buf.len() {
                return s.set_result(Err(CompressError::InvalidZip));
            }
            entries.push(ZipEntryInput {
                name: &buf[name_start..data_start],
                data: &buf[data_start..next_pos],
                level,
                dos_time,
                dos_date,
            });
            pos = next_pos;
        }
        let archive = zip(&entries);
        s.output = archive;
        s.last_err = 0;
        1
    })
}

/// Unzips a PKZIP archive in `cmp_in_buf[..in_len]`, writing a packed result into
/// `cmp_out_ptr`: `count: u32`, then `count` entries of `name_len: u32, data_len: u32, name, data`.
#[unsafe(no_mangle)]
pub extern "C" fn cmp_unzip(in_len: usize, max_out: usize) -> u32 {
    with_scratch(|s| {
        let n = in_len.min(s.input.len());
        let entries = match unzip(&s.input[..n], max_out) {
            Ok(e) => e,
            Err(err) => return s.set_result(Err(err)),
        };
        let mut total = 4usize;
        for e in &entries {
            total += 8 + e.name.len() + e.data.len();
        }
        let mut out = Vec::with_capacity(total);
        out.extend_from_slice(&(entries.len() as u32).to_le_bytes());
        for e in entries {
            out.extend_from_slice(&(e.name.len() as u32).to_le_bytes());
            out.extend_from_slice(&(e.data.len() as u32).to_le_bytes());
            out.extend_from_slice(&e.name);
            out.extend_from_slice(&e.data);
        }
        s.output = out;
        s.last_err = 0;
        1
    })
}
