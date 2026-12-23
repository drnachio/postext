//! Test ABI for the self-contained fixture. The symbols are reserved
//! by this binary. The host can select output indices but cannot pass an
//! address to Rust. Read the result before the next request.
use super::{input, outputs};
use postext_engine::{CancellationToken, Diagnostic, ExportOptions, Snapshot};
use std::cell::RefCell;

struct Runner {
    view: Snapshot,
    options: Vec<ExportOptions>,
    cancel: CancellationToken,
    bytes: Vec<u8>,
    diagnostics: Vec<Diagnostic>,
    messages: String,
}
thread_local! {
    static RUNNER: RefCell<Option<Runner>> = const { RefCell::new(None) };
}

#[unsafe(no_mangle)]
pub extern "C" fn title_load(variant: usize, suite: u32) -> usize {
    let words = variant >= 2;
    let Some((span, fixture)) = super::samples(words, suite).into_iter().nth(if words { variant - 2 } else { variant })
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
        *current = Some(Runner {
            view,
            options,
            cancel: CancellationToken::new(),
            bytes: Vec::new(),
            diagnostics: Vec::new(),
            messages: String::new(),
        });
    });
    outputs().len()
}

#[unsafe(no_mangle)]
pub extern "C" fn title_export(index: usize) -> usize {
    RUNNER.with_borrow_mut(|current| {
        let Some((runner, (_, format))) = current.as_mut().zip(outputs().get(index).copied()) else {
            return 0;
        };
        let output = runner.view.export_with(format, &runner.options[index], &runner.cancel, |_| {}).unwrap();
        runner.bytes = output.bytes;
        runner.diagnostics = output.diagnostics;
        runner.bytes.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn title_bytes() -> *const u8 {
    RUNNER.with_borrow(|current| current.as_ref().map_or(std::ptr::null(), |r| r.bytes.as_ptr()))
}

// Same comparison log as the native example. Format it off the timed path.
// This is an assertion aid for a single build, not an interchange format.
#[unsafe(no_mangle)]
pub extern "C" fn title_diagnostics() -> usize {
    RUNNER.with_borrow_mut(|current| {
        let Some(runner) = current.as_mut() else { return 0 };
        runner.messages = format!("{:?}", runner.diagnostics);
        runner.messages.len()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn title_diagnostic_bytes() -> *const u8 {
    RUNNER.with_borrow(|current| current.as_ref().map_or(std::ptr::null(), |r| r.messages.as_ptr()))
}
