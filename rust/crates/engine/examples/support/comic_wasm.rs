//! Test-only exchange buffer. Exported names are private to this
//! standalone module. No pointer from an untrusted caller is read.
use postext_engine::language::CjkWords;
use serde_json::{Value, json};
use std::cell::RefCell;

thread_local! {
    static DATA:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}

// The runner requests a transfer buffer, writes a single fixture and
// reads the result before the next request. These attributes reserve
// the three unique test ABI symbols. Rust owns and bounds every slice.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_buffer(len: u32) -> *mut u8 {
    DATA.with_borrow_mut(|bytes| {
        if len > 16 << 20 {
            return std::ptr::null_mut();
        }
        bytes.resize(len as usize, 0);
        bytes.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_run() -> usize {
    DATA.with_borrow_mut(|bytes| {
        let row: Value = serde_json::from_slice(bytes).expect("fixture");
        let control: Value = if row.get("locale").is_some() || row.get("ink").is_some() {
            super::project(&row, &mut ()).expect("lettering")
        } else {
            let text = row["text"].as_str().unwrap();
            CjkWords::default().segment(text).iter().map(|w| json!([w.end.utf16, w.word])).collect()
        };
        bytes.clear();
        serde_json::to_writer(&mut *bytes, &json!({"key":row["key"],"control":control})).unwrap();
        bytes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_result() -> *const u8 {
    DATA.with_borrow(|bytes| bytes.as_ptr())
}
