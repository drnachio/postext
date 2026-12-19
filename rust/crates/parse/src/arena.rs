//! Flat-buffer `ParsedChapter` arena for zero-allocation WASM <-> JS transfer
//! and direct consumption by future Phase 5 `rust/crates/layout` (#2407).

/// Number of `u32` words per block record in `blocks_u32`.
pub const BLOCK_STRIDE: usize = 12;
/// Number of `u32` words per span record in `spans_u32`.
pub const SPAN_STRIDE: usize = 6;
/// Number of `u32` words per attribute record in `attrs_u32`.
pub const ATTR_STRIDE: usize = 8;
/// Number of `u32` words per issue record in `issues_u32`.
pub const ISSUE_STRIDE: usize = 6;
/// Number of `u32` words in `meta_u32`.
pub const META_LEN: usize = 16;

// ---------------------------------------------------------------------------
// Parse option bit flags (JS -> Rust)
// ---------------------------------------------------------------------------
pub const OPT_FENCES: u32 = 1 << 0;
pub const OPT_INDENTED_CODE: u32 = 1 << 1;
pub const OPT_SCORES: u32 = 1 << 2;
pub const OPT_DIAGRAMS: u32 = 1 << 3;
pub const OPT_PLUS_UNDERLINE: u32 = 1 << 4;
pub const OPT_GFM: u32 = 1 << 5;
pub const OPT_EDITING: u32 = 1 << 6;
pub const OPT_HAS_CODE_CALLOUTS: u32 = 1 << 7;
pub const OPT_HAS_DIAGRAM_INPUTS: u32 = 1 << 8;

// ---------------------------------------------------------------------------
// Block kinds (w0)
// ---------------------------------------------------------------------------
pub const BLK_PARAGRAPH: u32 = 0;
pub const BLK_HEADING: u32 = 1;
pub const BLK_BLOCKQUOTE: u32 = 2;
pub const BLK_LIST_ITEM: u32 = 3;
pub const BLK_MATH_DISPLAY: u32 = 4;
pub const BLK_RESOURCE: u32 = 5;
pub const BLK_DIRECTIVE: u32 = 6;
pub const BLK_CONTAINER_START: u32 = 7;
pub const BLK_CONTAINER_END: u32 = 8;
pub const BLK_CODE: u32 = 9;
pub const BLK_VERSE_BAYT: u32 = 10;
/// Emitted only by the explicit in-process extension API. The final word
/// identifies the first source line. The regular arena ABI never emits it.
pub const BLK_EXTENSION: u32 = 11;

// ---------------------------------------------------------------------------
// Block flags (w1)
// ---------------------------------------------------------------------------
pub const BFLAG_PLAIN_IDENTITY: u32 = 1 << 0;
pub const BFLAG_TS_INLINE: u32 = 1 << 1;
pub const BFLAG_CONTINUES_PARA: u32 = 1 << 2;
pub const BFLAG_GFM_BREAK: u32 = 1 << 3;
pub const BFLAG_TASK_CHECKED: u32 = 1 << 4;
pub const BFLAG_HAS_START_NUMBER: u32 = 1 << 5;
pub const BFLAG_HAS_FN_DEF: u32 = 1 << 6;
pub const BFLAG_TEXT_IN_POOL: u32 = 1 << 7;
pub const BFLAG_LINE_FEED_AFTER: u32 = 1 << 8;
pub const BFLAG_HAS_ATTR_SOURCES: u32 = 1 << 9;
pub const BFLAG_MULTILINE: u32 = 1 << 10;
pub const BFLAG_HAS_SLOT: u32 = 1 << 11;
/// Bits 12..13: `list_kind` (0 = unordered, 1 = ordered, 2 = task)
pub const BFLAG_LIST_KIND_SHIFT: u32 = 12;
/// Bits 14..16: `depth` (1..=5)
pub const BFLAG_LIST_DEPTH_SHIFT: u32 = 14;
/// Bit 17: resourceBlock has `resourceLink`
pub const BFLAG_HAS_RESOURCE_LINK: u32 = 1 << 17;

// ---------------------------------------------------------------------------
// Span flags (w0)
// ---------------------------------------------------------------------------
pub const SFLAG_BOLD: u32 = 1 << 0;
pub const SFLAG_ITALIC: u32 = 1 << 1;
pub const SFLAG_TEXT_IN_POOL: u32 = 1 << 2;
pub const SFLAG_RUBY: u32 = 1 << 3;
pub const SFLAG_RUBY_GROUP: u32 = 1 << 4;
pub const SFLAG_RUBY_RT_IN_POOL: u32 = 1 << 5;
pub const SFLAG_SEP_TAB: u32 = 1 << 6;
pub const SFLAG_SEP_NL: u32 = 1 << 7;

// ---------------------------------------------------------------------------
// Attribute flags (w6)
// ---------------------------------------------------------------------------
pub const AFLAG_QUOTED: u32 = 1 << 0;
pub const AFLAG_FLAG: u32 = 1 << 1;
pub const AFLAG_KEY_IN_POOL: u32 = 1 << 2;
pub const AFLAG_VAL_IN_POOL: u32 = 1 << 3;
pub const AFLAG_IS_ID_SHORTHAND: u32 = 1 << 4;
pub const AFLAG_IS_FN_DEF: u32 = 1 << 5;
pub const AFLAG_IS_SLOT: u32 = 1 << 6;
pub const AFLAG_IS_RESOURCE_LINK: u32 = 1 << 7;

// ---------------------------------------------------------------------------
// Issue kinds (w0)
// ---------------------------------------------------------------------------
pub const ISSUE_UNCLOSED_MATH_BLOCK: u32 = 0;
pub const ISSUE_UNCLOSED_CONTAINER: u32 = 1;
pub const ISSUE_STRAY_FENCE: u32 = 2;

// ---------------------------------------------------------------------------
// Contents flags bitmask (meta[12])
// ---------------------------------------------------------------------------
pub const CF_HAS_TOC: u32 = 1 << 0;
pub const CF_HAS_INDEX: u32 = 1 << 1;
pub const CF_HAS_SOLUTIONS: u32 = 1 << 2;
pub const CF_HAS_GLOSSARY: u32 = 1 << 3;
pub const CF_HAS_RESOURCE: u32 = 1 << 4;
pub const CF_HAS_VERSE: u32 = 1 << 5;
pub const CF_HAS_MATH_DISPLAY: u32 = 1 << 6;
pub const CF_HAS_BACKTICK: u32 = 1 << 7;
pub const CF_HAS_CONTAINER_ID: u32 = 1 << 8;
pub const CF_HAS_DIR_OR_LANG: u32 = 1 << 9;
pub const CF_HAS_QUOTES: u32 = 1 << 10;
pub const CF_HAS_FOOTNOTE_DEF: u32 = 1 << 11;
pub const CF_HAS_CODE_BLOCK: u32 = 1 << 12;
pub const CF_HAS_HEADING: u32 = 1 << 13;

// ---------------------------------------------------------------------------
// Directive & Container name IDs (must match parseWasm.ts tables!)
// ---------------------------------------------------------------------------
pub const DIR_PAGEBREAK: u32 = 0;
pub const DIR_NUMBERING: u32 = 1;
pub const DIR_COLUMNBREAK: u32 = 2;
pub const DIR_SPACE: u32 = 3;
pub const DIR_TOC: u32 = 4;
pub const DIR_INDEX: u32 = 5;
pub const DIR_BIBLIOGRAPHY: u32 = 6;
pub const DIR_REFERENCES: u32 = 7;
pub const DIR_VERSE: u32 = 8;
pub const DIR_PAGE: u32 = 9;
pub const DIR_STRIP: u32 = 10;
pub const DIR_FIGURE: u32 = 11;
pub const DIR_SOLUTIONS: u32 = 12;
pub const DIR_TERMS: u32 = 13;
pub const DIR_GLOSSARY: u32 = 14;

pub fn directive_name_id(name: &str) -> Option<u32> {
    match name {
        "pagebreak" => Some(DIR_PAGEBREAK),
        "numbering" => Some(DIR_NUMBERING),
        "columnbreak" => Some(DIR_COLUMNBREAK),
        "space" => Some(DIR_SPACE),
        "toc" => Some(DIR_TOC),
        "index" => Some(DIR_INDEX),
        "bibliography" => Some(DIR_BIBLIOGRAPHY),
        "references" => Some(DIR_REFERENCES),
        "verse" => Some(DIR_VERSE),
        "page" => Some(DIR_PAGE),
        "strip" => Some(DIR_STRIP),
        "figure" => Some(DIR_FIGURE),
        "solutions" => Some(DIR_SOLUTIONS),
        "terms" => Some(DIR_TERMS),
        "glossary" => Some(DIR_GLOSSARY),
        _ => None,
    }
}

pub fn is_one_line_directive(id: u32) -> bool {
    matches!(
        id,
        DIR_PAGEBREAK
            | DIR_NUMBERING
            | DIR_COLUMNBREAK
            | DIR_SPACE
            | DIR_TOC
            | DIR_INDEX
            | DIR_BIBLIOGRAPHY
            | DIR_SOLUTIONS
    )
}

pub const CONT_CALLOUT: u32 = 0;
pub const CONT_PARAGRAPHS: u32 = 1;
pub const CONT_PART: u32 = 2;
pub const CONT_COLUMNS: u32 = 3;
pub const CONT_PAPER: u32 = 4;
pub const CONT_DIECUT: u32 = 5;
pub const CONT_FRAME: u32 = 6;
pub const CONT_ABSTRACT: u32 = 7;
pub const CONT_ACKNOWLEDGMENTS: u32 = 8;
pub const CONT_ACKNOWLEDGEMENTS: u32 = 9;
pub const CONT_DATA_AVAILABILITY: u32 = 10;
pub const CONT_CONFLICT: u32 = 11;
pub const CONT_SUPPLEMENTARY: u32 = 12;

/// Containers supported natively by Rust (complex containers like `exercise`,
/// `solution`, `hint`, `module` return `None` here and trigger TS fallback).
pub fn native_container_name_id(name: &str) -> Option<u32> {
    match name {
        "callout" => Some(CONT_CALLOUT),
        "paragraphs" => Some(CONT_PARAGRAPHS),
        "part" => Some(CONT_PART),
        "columns" => Some(CONT_COLUMNS),
        "paper" => Some(CONT_PAPER),
        "diecut" => Some(CONT_DIECUT),
        "frame" => Some(CONT_FRAME),
        "abstract" => Some(CONT_ABSTRACT),
        "acknowledgments" => Some(CONT_ACKNOWLEDGMENTS),
        "acknowledgements" => Some(CONT_ACKNOWLEDGEMENTS),
        "data-availability" => Some(CONT_DATA_AVAILABILITY),
        "conflict" => Some(CONT_CONFLICT),
        "supplementary" => Some(CONT_SUPPLEMENTARY),
        _ => None,
    }
}

pub fn is_fallback_container_name(name: &str) -> bool {
    matches!(name, "exercise" | "solution" | "hint" | "module")
}

/// Reusable arena storing one parsed chapter in flat typed arrays.
pub struct ChapterArena {
    pub blocks_u32: Vec<u32>,
    pub spans_u32: Vec<u32>,
    pub attrs_u32: Vec<u32>,
    pub smap_u32: Vec<u32>,
    pub issues_u32: Vec<u32>,
    pub strings_u8: Vec<u8>,
    pub meta_u32: [u32; META_LEN],
    pub contents_flags: u32,
    pub rust_inline_blocks: u32,
    pub ts_inline_blocks: u32,
}

impl Default for ChapterArena {
    fn default() -> Self {
        Self::new()
    }
}

impl ChapterArena {
    pub fn new() -> Self {
        Self {
            blocks_u32: Vec::new(),
            spans_u32: Vec::new(),
            attrs_u32: Vec::new(),
            smap_u32: Vec::new(),
            issues_u32: Vec::new(),
            strings_u8: Vec::new(),
            meta_u32: [0; META_LEN],
            contents_flags: 0,
            rust_inline_blocks: 0,
            ts_inline_blocks: 0,
        }
    }

    pub fn clear(&mut self) {
        self.blocks_u32.clear();
        self.spans_u32.clear();
        self.attrs_u32.clear();
        self.smap_u32.clear();
        self.issues_u32.clear();
        self.strings_u8.clear();
        self.contents_flags = 0;
        self.rust_inline_blocks = 0;
        self.ts_inline_blocks = 0;
    }

    #[inline]
    pub fn block_count(&self) -> u32 {
        (self.blocks_u32.len() / BLOCK_STRIDE) as u32
    }

    #[inline]
    pub fn span_count(&self) -> u32 {
        (self.spans_u32.len() / SPAN_STRIDE) as u32
    }

    #[inline]
    pub fn attr_count(&self) -> u32 {
        (self.attrs_u32.len() / ATTR_STRIDE) as u32
    }

    #[inline]
    pub fn issue_count(&self) -> u32 {
        (self.issues_u32.len() / ISSUE_STRIDE) as u32
    }

    #[inline]
    pub fn push_pool_str(&mut self, s: &str) -> (u32, u32) {
        let off = self.strings_u8.len() as u32;
        self.strings_u8.extend_from_slice(s.as_bytes());
        (off, s.len() as u32)
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn push_block(
        &mut self,
        kind: u32,
        flags: u32,
        src_start: u32,
        src_end: u32,
        text_a: u32,
        text_b: u32,
        span_start: u32,
        span_count: u32,
        attr_start: u32,
        attr_count: u32,
        smap_start: u32,
        meta: u32,
    ) {
        self.blocks_u32.extend_from_slice(&[
            kind, flags, src_start, src_end, text_a, text_b, span_start, span_count, attr_start, attr_count,
            smap_start, meta,
        ]);
    }

    #[inline]
    pub fn push_span(&mut self, flags: u32, text_a: u32, text_b: u32, aux_a: u32, aux_b: u32, aux_c: u32) {
        self.spans_u32.extend_from_slice(&[flags, text_a, text_b, aux_a, aux_b, aux_c]);
    }

    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn push_attr(
        &mut self,
        key_a: u32,
        key_b: u32,
        val_a: u32,
        val_b: u32,
        abs_val_start: u32,
        abs_val_end: u32,
        flags: u32,
    ) {
        self.attrs_u32.extend_from_slice(&[key_a, key_b, val_a, val_b, abs_val_start, abs_val_end, flags, 0]);
    }

    #[inline]
    pub fn push_issue(&mut self, kind: u32, src_start: u32, src_end: u32, aux_a: u32, aux_b: u32, flags: u32) {
        self.issues_u32.extend_from_slice(&[kind, src_start, src_end, aux_a, aux_b, flags]);
    }

    /// Populates `meta_u32` with all current buffer pointers, lengths, and flags.
    pub fn finalize_meta(&mut self) {
        self.meta_u32 = [
            self.blocks_u32.as_ptr() as usize as u32,
            self.block_count(),
            self.spans_u32.as_ptr() as usize as u32,
            self.span_count(),
            self.attrs_u32.as_ptr() as usize as u32,
            self.attr_count(),
            self.smap_u32.as_ptr() as usize as u32,
            self.smap_u32.len() as u32,
            self.issues_u32.as_ptr() as usize as u32,
            self.issue_count(),
            self.strings_u8.as_ptr() as usize as u32,
            self.strings_u8.len() as u32,
            self.contents_flags,
            self.rust_inline_blocks,
            self.ts_inline_blocks,
            0,
        ];
    }
}
