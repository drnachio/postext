//! Shared C and WebAssembly ABI. The only unsafe attributes name exported
//! symbols. Rust never reconstructs an object or slice from a foreign pointer.
#![allow(unsafe_code)]
use super::{Host, INVALID, MAX_INPUT, Reply, VERSION, next_id};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::ptr;

// Only the packaged, split module needs an explicit link step. Its
// primary is import-free. The secondary installs the remaining functions
// into the table of this instance when the host instantiates it.
#[cfg(all(feature = "deferred-writers", target_arch = "wasm32"))]
thread_local! {
    static LINKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Mark this instance ready after instantiating the matching secondary
/// module with its exports. Do not call on a partial or failed link.
#[cfg(all(feature = "deferred-writers", target_arch = "wasm32"))]
#[unsafe(no_mangle)]
pub extern "C" fn px_writers_linked() {
    LINKED.set(true);
}

#[cfg(all(feature = "deferred-writers", target_arch = "wasm32"))]
pub(crate) fn writers_pending() -> bool {
    !LINKED.get()
}

#[derive(Default)]
struct Channel {
    host: Host,
    input: Vec<u8>,
    prepared: bool,
    output: Option<Reply>,
}
thread_local! {
    static CHANNELS:RefCell<BTreeMap<u32,Channel>>=const { RefCell::new(BTreeMap::new()) };
}
fn with<T>(id: u32, f: impl FnOnce(&mut Channel) -> T) -> Option<T> {
    CHANNELS.with_borrow_mut(|ports| ports.get_mut(&id).map(f))
}

/// Return the session protocol version.
#[unsafe(no_mangle)]
pub extern "C" fn px_version() -> u32 {
    VERSION
}

/// Allocate a handle local to this thread. Zero indicates exhaustion.
#[unsafe(no_mangle)]
pub extern "C" fn px_new() -> u32 {
    let id = next_id();
    if id != 0 {
        CHANNELS.with_borrow_mut(|ports| ports.insert(id, Channel::default()));
    }
    id
}

/// Drop all buffers and retained document data. Returns one on success.
#[unsafe(no_mangle)]
pub extern "C" fn px_close(id: u32) -> u32 {
    u32::from(CHANNELS.with_borrow_mut(|ports| ports.remove(&id).is_some()))
}

/// Return a writable buffer of exactly len bytes, or null on error. The
/// caller must fill it completely before px_call and may not continue to
/// access it afterwards. A new preparation discards the previous response.
#[unsafe(no_mangle)]
pub extern "C" fn px_prepare(id: u32, len: u32) -> *mut u8 {
    with(id, |port| {
        port.output = None;
        port.prepared = false;
        let size = len as usize;
        if !(1..=MAX_INPUT).contains(&size) {
            return ptr::null_mut();
        }
        if port.input.try_reserve(size.saturating_sub(port.input.len())).is_err() {
            return ptr::null_mut();
        }
        port.input.resize(size, 0);
        port.prepared = true;
        port.input.as_mut_ptr()
    })
    .unwrap_or(ptr::null_mut())
}

/// Consume the current request once. Returns the response status.
#[unsafe(no_mangle)]
pub extern "C" fn px_call(id: u32, header_bytes: u32) -> u32 {
    with(id, |port| {
        port.output = None;
        if !std::mem::take(&mut port.prepared) {
            return INVALID;
        }
        let reply = port.host.call(&port.input, header_bytes as usize);
        let status = reply.status;
        port.output = Some(reply);
        // Keep small command buffers hot without retaining an entire archive.
        if port.input.capacity() > 1024 * 1024 {
            port.input = Vec::new()
        }
        status
    })
    .unwrap_or(INVALID)
}

/// Current response length. Zero for an expired handle and an empty reply.
#[unsafe(no_mangle)]
pub extern "C" fn px_len(id: u32) -> u32 {
    with(id, |port| port.output.as_ref().map_or(0, |r| r.bytes.len() as u32)).unwrap_or(0)
}

/// Borrow the response until the next prepare, call or close on this
/// handle. Reacquire memory.buffer after calls that may grow WASM memory.
#[unsafe(no_mangle)]
pub extern "C" fn px_data(id: u32) -> *const u8 {
    with(id, |port| port.output.as_ref().map_or(ptr::null(), |r| r.bytes.as_ptr())).unwrap_or(ptr::null())
}
