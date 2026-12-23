//! Test-only buffer with a hard size bound. The symbols are unique
//! to this example binary. No external pointer is dereferenced. Copy input
//! into the returned buffer before loading. Read results before reuse.
use super::{Arc, Document, Revision, apply, observed, shared};
use std::cell::RefCell;

struct Replay {
    source: Option<Document>,
    buffer: Vec<u8>,
    input: Arc<[u8]>,
    result: Option<postext_engine::Result<Revision>>,
}

thread_local! {
    static REPLAY: RefCell<Replay> = RefCell::new(Replay {
        source: None, buffer:Vec::new(), input:Arc::default(), result:None,
    });
}

#[unsafe(no_mangle)]
pub extern "C" fn review_buffer(size: usize) -> *mut u8 {
    REPLAY.with_borrow_mut(|r| {
        if size > 1 << 20 {
            return std::ptr::null_mut();
        }
        r.buffer.resize(size, 0);
        r.buffer.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn review_source() {
    REPLAY.with_borrow_mut(|r| {
        let rows: Vec<serde_json::Value> = serde_json::from_slice(&r.buffer).unwrap();
        r.source = Some(shared::project(&rows).unwrap());
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn review_load() {
    REPLAY.with_borrow_mut(|r| r.input = Arc::from(r.buffer.as_slice()))
}

#[unsafe(no_mangle)]
pub extern "C" fn review_run() {
    REPLAY.with_borrow_mut(|r| r.result = Some(apply(&r.input, r.source.as_ref().unwrap())))
}

#[unsafe(no_mangle)]
pub extern "C" fn review_result() -> usize {
    REPLAY.with_borrow_mut(|r| {
        r.buffer = serde_json::to_vec(&observed(r.result.as_ref().unwrap())).unwrap();
        r.buffer.len()
    })
}
