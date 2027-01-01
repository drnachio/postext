//! Protocol 1. The session, document and geometry remain in Rust. Only
//! the explicitly requested result crosses the foreign function boundary.
//! Rust consumers should use postext-engine directly.
#![deny(unsafe_code, missing_docs)]

mod archive;
#[cfg(any(feature = "web", feature = "publication"))]
mod braille;
mod citation;
mod commands;
#[cfg(feature = "layout-ffi")]
pub mod ffi;
mod formula;
#[cfg(all(feature = "layout-ffi", target_arch = "wasm32"))]
mod heap;
#[cfg(feature = "idml-import")]
mod idml;
mod inspect;
mod interaction;
#[cfg(feature = "publication")]
mod output;
mod scores;
mod tree;
#[cfg(feature = "publication")]
mod word;

/// Low-level WebAssembly entry points for the JavaScript bindings. The
/// layout session and these functions share the same engine and memory.
#[cfg(all(feature = "web", target_arch = "wasm32"))]
pub use postext_wasm as kernels;

#[cfg(feature = "publication")]
use postext_engine::{Companion, Diagnostic};
use postext_engine::{Engine, Error, HeldTree, ProjectReader, Session, Workbench};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::{
    Arc,
    atomic::{AtomicU32, Ordering},
};

/// ABI and response schema version. Check before allocating a session.
pub const VERSION: u32 = 1;
/// Upper bound for an individual staged message, including any binary data.
pub const MAX_INPUT: usize = 512 * 1024 * 1024;
/// Upper bound for the control part of a message.
pub const MAX_HEADER: usize = 16 * 1024 * 1024;
/// Maximum data that can be copied to the host in one response.
pub const MAX_OUTPUT: usize = MAX_INPUT;
/// The payload contains a UTF-8 JSON result.
pub const JSON: u32 = 0;
/// The payload contains raw bytes, without framing or base64.
pub const BINARY: u32 = 1;
/// The payload is a UTF-8 object with stable code and diagnostic message.
pub const FAILURE: u32 = 2;
/// Expired, wrong-thread, or unprepared handle. No result can be read.
pub const INVALID: u32 = 3;

/// Allocate a process-local identifier without recycling closed IDs.
/// Zero means exhaustion. Instances of a WASM module have separate stores.
pub fn next_id() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    let mut id = NEXT.load(Ordering::Relaxed);
    while let Some(next) = id.checked_add(1) {
        match NEXT.compare_exchange_weak(id, next, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(id) => return id,
            Err(other) => id = other,
        }
    }
    0
}

/// Result of a single protocol request.
#[derive(Debug)]
pub struct Reply {
    /// JSON, BINARY or FAILURE.
    pub status: u32,
    /// Owned response, suitable for moving directly to the host.
    pub bytes: Vec<u8>,
}
impl Reply {
    fn json(value: Value) -> Self {
        Self { status: JSON, bytes: value.to_string().into_bytes() }
    }
    fn binary(bytes: Vec<u8>) -> Self {
        Self { status: BINARY, bytes }
    }
    fn error(error: Error) -> Self {
        let code = match error {
            Error::Cancelled => "cancelled",
            Error::InvalidPosition => "invalid-position",
            Error::StaleRevision => "stale-revision",
            Error::InvalidPath(_) => "invalid-path",
            Error::Archive(_) => "archive",
            Error::Manifest(_) => "manifest",
            Error::Version(_) => "version",
            Error::Configuration(_) => "configuration",
            Error::Limit(_) => "limit",
            Error::Resource(_) => "resource",
            Error::InvalidProfile(_) => "invalid-profile",
            Error::InvalidFont(_) => "invalid-font",
            Error::MissingFont(_) => "missing-font",
            Error::Layout(_) => "layout",
            Error::Unsupported(_) => "unsupported",
            Error::Export(_) => "export",
            _ => "engine",
        };
        let mut reply = Self::json(json!({"code":code,"message":error.to_string()}));
        reply.status = FAILURE;
        reply
    }
}

/// One isolated application, file provider and active composition.
/// No callbacks, filesystem access or shared mutable document state.
#[derive(Default)]
pub struct Host {
    engine: Engine,
    /// Rules of the standalone language queries. The active document
    /// always reads its own styles, never these caller preferences.
    word_rules: Arc<postext_engine::Hyphenation>,
    /// A separate paragraph worker that can run beside the active book.
    paragraphs: Option<(bool, Box<postext_engine::paragraph::ParagraphSession>)>,
    active: Option<Session>,
    /// What the last document measured, for the next one.
    last: Option<Workbench>,
    /// The last project, whose settings serve the next chapter of its book.
    reader: ProjectReader,
    archive: archive::Archive,
    files: BTreeMap<String, Arc<[u8]>>,
    file_bytes: usize,
    #[cfg(feature = "publication")]
    html: Option<Box<output::html::Series>>,
    #[cfg(feature = "publication")]
    companions: Vec<Companion>,
    #[cfg(feature = "publication")]
    scholarly: Option<Box<postext_engine::publication::scholarly::Prepared>>,
    #[cfg(feature = "publication")]
    word: Option<Box<postext_engine::publication::word::PreparedDocument>>,
    #[cfg(feature = "publication")]
    export_diagnostics: Vec<Diagnostic>,
    #[cfg(feature = "publication")]
    epub_report: serde_json::Value,
    held: Option<HeldTree>,
}

impl Host {
    /// Process a prepared input. The first header_bytes are a UTF-8
    /// control object. The remainder is the raw payload of that operation.
    pub fn call(&mut self, input: &[u8], header_bytes: usize) -> Reply {
        if input.len() > MAX_INPUT || header_bytes > MAX_HEADER {
            return Reply::error(Error::Limit("session input"));
        }
        let Some((header, payload)) = input.split_at_checked(header_bytes) else {
            return Reply::error(Error::InvalidPosition);
        };
        let value: Value = match serde_json::from_slice(header) {
            Ok(value) => value,
            Err(e) => return Reply::error(Error::Configuration(format!("invalid command: {e}"))),
        };
        match self.dispatch(&value, payload) {
            Ok(reply) if reply.bytes.len() <= MAX_OUTPUT => reply,
            Ok(_) => Reply::error(Error::Limit("session output")),
            Err(error) => Reply::error(error),
        }
    }
}
