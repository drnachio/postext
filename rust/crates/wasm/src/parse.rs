//! Enriched-Markdown chapter parser over the WASM C ABI (#2407).

use std::cell::UnsafeCell;

use postext_parse::{ChapterArena, ChapterParser, code::TokenBuffer};

struct ParseState {
    utf8_in: Vec<u8>,
    parser: ChapterParser,
    tokens: TokenBuffer,
    arena: ChapterArena,
}

impl ParseState {
    fn new() -> Self {
        Self {
            utf8_in: Vec::new(),
            parser: ChapterParser::new(),
            tokens: TokenBuffer::default(),
            arena: ChapterArena::new(),
        }
    }
}

thread_local! {
    static PARSE_STATE: UnsafeCell<Option<ParseState>> = const { UnsafeCell::new(None) };
}

fn with_parse<R>(f: impl FnOnce(&mut ParseState) -> R) -> R {
    PARSE_STATE.with(|cell| {
        // SAFETY: WASM calls are single-threaded and non-reentrant.
        let slot = unsafe { &mut *cell.get() };
        let state = slot.get_or_insert_with(ParseState::new);
        f(state)
    })
}

/// Ensures the UTF-8 staging buffer can hold at least `byte_len` bytes and
/// returns a mutable pointer into WASM linear memory for `TextEncoder.encodeInto`.
#[unsafe(no_mangle)]
pub extern "C" fn prs_stage_utf8(byte_len: usize) -> *mut u8 {
    with_parse(|s| {
        if s.utf8_in.len() < byte_len {
            s.utf8_in.resize(byte_len, 0);
        }
        s.utf8_in.as_mut_ptr()
    })
}

/// Classify a staged language name followed by listing text. Returns a
/// pointer to [count, end_utf16, kind, ...] or null for unsupported input.
/// The buffer is borrowed until the next call to this function.
#[unsafe(no_mangle)]
pub extern "C" fn prs_code_tokens(name_len: usize, byte_len: usize) -> *const u32 {
    with_parse(|s| s.tokens.classify(&s.utf8_in, name_len, byte_len).map_or(std::ptr::null(), |v| v.as_ptr()))
}

/// Parses the staged UTF-8 chapter (`byte_len` bytes) with `options_flags`.
/// Returns `1` if the chapter was parsed in Rust (outputs ready in `prs_out_*`),
/// or `0` if the chapter requires TypeScript fallback.
#[unsafe(no_mangle)]
pub extern "C" fn prs_parse_chapter(byte_len: usize, options_flags: u32) -> u32 {
    with_parse(|s| {
        let len = byte_len.min(s.utf8_in.len());
        let Ok(src) = std::str::from_utf8(&s.utf8_in[..len]) else {
            return 0;
        };
        if s.parser.parse(src, options_flags, &mut s.arena) { 1 } else { 0 }
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn prs_out_blocks_ptr() -> *const u32 {
    with_parse(|s| s.arena.blocks_u32.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn prs_out_spans_ptr() -> *const u32 {
    with_parse(|s| s.arena.spans_u32.as_ptr())
}

#[unsafe(no_mangle)]
pub extern "C" fn prs_out_meta_ptr() -> *const u32 {
    with_parse(|s| s.arena.meta_u32.as_ptr())
}
