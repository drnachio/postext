//! Test ABI for the self-contained fixture. The three symbols are reserved
//! by this binary. The host can select output indices but cannot pass an
//! address to Rust. Read the result before the next request.
use super::{input, outputs};
use postext_engine::{CancellationToken, ExportOptions, Snapshot};
use std::cell::RefCell;

struct Runner {
    view: Snapshot,
    options: Vec<ExportOptions>,
    cancel: CancellationToken,
    bytes: Vec<u8>,
}
thread_local! {
    static RUNNER: RefCell<Option<Runner>> = const { RefCell::new(None) };
}

#[unsafe(no_mangle)]
pub extern "C" fn title_load(variant: usize, boxes: u32) -> usize {
    let words = variant >= 2;
    let Some((span, fixture)) =
        super::samples(words, boxes != 0).into_iter().nth(if words { variant - 2 } else { variant })
    else {
        return 0;
    };
    let (engine, doc) = input::book(if words { "column" } else { &span }, &fixture).unwrap();
    let view = engine.compose(&doc).unwrap();
    if !words {
        assert_eq!(view.page_count(), 2);
    }
    let options = outputs().iter().map(|(name, _)| input::options(&fixture, name)).collect();
    RUNNER.with_borrow_mut(|current| {
        *current = Some(Runner { view, options, cancel: CancellationToken::new(), bytes: Vec::new() });
    });
    outputs().len()
}

#[unsafe(no_mangle)]
pub extern "C" fn title_export(index: usize) -> usize {
    RUNNER.with_borrow_mut(|current| {
        let Some((runner, (_, format))) = current.as_mut().zip(outputs().get(index).copied()) else {
            return 0;
        };
        runner.bytes = runner.view.export_with(format, &runner.options[index], &runner.cancel, |_| {}).unwrap().bytes;
        runner.bytes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn title_bytes() -> *const u8 {
    RUNNER.with_borrow(|current| current.as_ref().map_or(std::ptr::null(), |r| r.bytes.as_ptr()))
}
