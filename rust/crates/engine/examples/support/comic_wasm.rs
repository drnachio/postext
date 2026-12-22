//! Test-only exchange buffer. Exported names are private to this
//! standalone module. No pointer from an untrusted caller is read.
use postext_engine::language::CjkWords;
use serde_json::{Value, json};
use std::cell::RefCell;

thread_local! {
    static LETTERING: RefCell<Option<super::setting::Replay>> = const { RefCell::new(None) };
    static DATA:RefCell<Vec<u8>>=const{RefCell::new(Vec::new())};
}

// The runner requests a transfer buffer, writes a single fixture and
// reads the result before the next request. These attributes reserve
// the unique test ABI symbols. Rust owns and bounds every slice.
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

// The descriptor occupies the first n bytes, followed by the raw
// OpenType or WOFF2 file. No JSON expansion of font bytes is needed.
#[unsafe(no_mangle)]
pub extern "C" fn fixture_face(n: u32, mode: u32) -> bool {
    DATA.with_borrow(|bytes| {
        let Some((info, data)) = bytes.split_at_checked(n as usize) else { return false };
        let Ok(face) = serde_json::from_slice::<Value>(info) else { return false };
        LETTERING.with_borrow_mut(|ctx| {
            let replay = ctx.get_or_insert_with(Default::default);
            replay.typeset = mode == 1;
            replay.glyphs = mode == 2 || mode == 5;
            replay.drawing = mode == 7;
            replay.alternatives = mode == 4;
            replay.register(&face, data).is_ok()
        })
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn fixture_run(solve: u32) -> usize {
    DATA.with_borrow_mut(|bytes| {
        let row: Value = serde_json::from_slice(bytes).expect("fixture");
        let control: Value =
            if let Some(result) = LETTERING.with_borrow_mut(|ctx| ctx.as_mut().map(|r| r.project(&row, &mut ()))) {
                result.expect("setting")
            } else if row.get("panel").is_some()
                || row.get("settings").is_some()
                || row.get("locale").is_some()
                || row.get("ink").is_some()
            {
                super::project(&row, &mut (), solve != 0).expect("lettering")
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
