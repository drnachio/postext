//! Single-pass Enriched-Markdown block scanner (#2407).
//!
//! Mirrors the exact dispatch order and semantics of
//! `packages/postext/src/parse/blockParser.ts` and its sub-modules, producing
//! flat-buffer records in `ChapterArena` plus an exact `contentsFlags` bitmask.

use crate::arena::{
    AFLAG_FLAG, AFLAG_IS_FN_DEF, AFLAG_IS_ID_SHORTHAND, AFLAG_IS_SLOT, AFLAG_QUOTED, BFLAG_CONTINUES_PARA,
    BFLAG_GFM_BREAK, BFLAG_HAS_ATTR_SOURCES, BFLAG_HAS_FN_DEF, BFLAG_HAS_SLOT, BFLAG_HAS_START_NUMBER,
    BFLAG_LINE_FEED_AFTER, BFLAG_LIST_DEPTH_SHIFT, BFLAG_LIST_KIND_SHIFT, BFLAG_MULTILINE, BFLAG_PLAIN_IDENTITY,
    BFLAG_TASK_CHECKED, BFLAG_TEXT_IN_POOL, BFLAG_TS_INLINE, BLK_BLOCKQUOTE, BLK_CONTAINER_END, BLK_CONTAINER_START,
    BLK_DIRECTIVE, BLK_HEADING, BLK_LIST_ITEM, BLK_MATH_DISPLAY, BLK_PARAGRAPH, BLK_RESOURCE, BLK_VERSE_BAYT,
    CF_HAS_CONTAINER_ID, CF_HAS_DIR_OR_LANG, CF_HAS_FOOTNOTE_DEF, CF_HAS_GLOSSARY, CF_HAS_HEADING, CF_HAS_INDEX,
    CF_HAS_MATH_DISPLAY, CF_HAS_RESOURCE, CF_HAS_SOLUTIONS, CF_HAS_TOC, CF_HAS_VERSE, ChapterArena, DIR_FIGURE,
    DIR_GLOSSARY, DIR_INDEX, DIR_PAGE, DIR_REFERENCES, DIR_SOLUTIONS, DIR_SPACE, DIR_STRIP, DIR_TERMS, DIR_TOC,
    DIR_VERSE, ISSUE_STRAY_FENCE, ISSUE_UNCLOSED_CONTAINER, ISSUE_UNCLOSED_MATH_BLOCK, OPT_EDITING, OPT_FENCES,
    OPT_GFM, OPT_INDENTED_CODE, OPT_PLUS_UNDERLINE, SFLAG_SEP_NL, SFLAG_SEP_TAB, directive_name_id,
    is_fallback_container_name, is_one_line_directive, native_container_name_id,
};
use crate::attrs::{AttrToken, match_heading_attrs, scan_directive_attrs};
use crate::edges::{
    is_blank_line, is_js_whitespace, trim_js_bounds, trim_line, trim_line_bounds, trim_line_start_byte,
};
use crate::inline::{InlineOutcome, parse_inline_slice, scan_text_flags};
use crate::utf16::{LineSpan, index_lines, utf16_len};

/// Maximum list nesting depth (`MAX_LIST_DEPTH` in `listNesting.ts`).
const MAX_LIST_DEPTH: usize = 5;
const NEST_STEP: usize = 2;
const TAB_STOP: usize = 4;

struct OpenContainer {
    id: u32,
    name_id: u32,
    src_start: u32,
    src_end: u32,
}

/// Reusable chapter parser holding scratch buffers across chapters so parsing
/// a whole book performs zero per-chapter scratch allocations once warmed.
pub struct ChapterParser {
    lines: Vec<LineSpan>,
    container_stack: Vec<OpenContainer>,
    open_list_items: Vec<usize>,
    attr_tokens: Vec<AttrToken>,
}

impl Default for ChapterParser {
    fn default() -> Self {
        Self::new()
    }
}

impl ChapterParser {
    pub fn new() -> Self {
        Self { lines: Vec::new(), container_stack: Vec::new(), open_list_items: Vec::new(), attr_tokens: Vec::new() }
    }

    /// Parses `src` into `arena` with `options_flags`.
    /// Returns `true` if the chapter was parsed in Rust (individual blocks may
    /// carry `BFLAG_TS_INLINE` for complex inline markup), or `false` if the
    /// chapter uses a construct delegated to the TypeScript parser.
    pub fn parse(&mut self, src: &str, options_flags: u32, arena: &mut ChapterArena) -> bool {
        self.parse_impl::<false>(src, options_flags, arena, |_, _| None)
    }

    /// Scan with an in-process handler for extended blocks. At a nonempty
    /// line the handler may consume a contiguous range by returning its
    /// exclusive end line. The caller owns the payload keyed by start line.
    /// All other blocks keep their original arena representation. The handler
    /// is responsible for fences, GFM links, special directives, composed
    /// pages, exercises and indented code when enabled.
    pub fn parse_extended(
        &mut self,
        src: &str,
        options_flags: u32,
        arena: &mut ChapterArena,
        read: impl FnMut(&[LineSpan], usize) -> Option<usize>,
    ) -> bool {
        self.parse_impl::<true>(src, options_flags, arena, read)
    }

    fn parse_impl<const EXTENDED: bool>(
        &mut self,
        src: &str,
        options_flags: u32,
        arena: &mut ChapterArena,
        mut read: impl FnMut(&[LineSpan], usize) -> Option<usize>,
    ) -> bool {
        arena.clear();
        self.container_stack.clear();
        self.open_list_items.clear();

        // Editing mode and indented-code mode are rare and delegate cleanly to TS.
        if !EXTENDED && (options_flags & (OPT_EDITING | OPT_INDENTED_CODE)) != 0 {
            return false;
        }

        let fences = (options_flags & OPT_FENCES) != 0;
        let gfm = (options_flags & OPT_GFM) != 0;
        let plus_underline = (options_flags & OPT_PLUS_UNDERLINE) != 0;

        let (total_u16, has_bracket_colon) = index_lines(src, &mut self.lines);
        let line_count = self.lines.len();

        // Under GFM, check if the chapter contains any link reference definition (`]:`).
        // Fast O(1) skip when `]:` never appeared during `index_lines`!
        if !EXTENDED && gfm && has_bracket_colon && has_gfm_link_definition(src, &self.lines) {
            return false;
        }

        let mut i = 0usize;
        let mut next_container_id = 1u32;
        // A bare run of four or more colons interrupts a paragraph
        // only when it closes the active composed page. The handler
        // owns the individual opening and closing markers.
        let mut page_colons = 0usize;
        let mut last_display_end: isize = -2;
        let mut interrupting_display_at: isize = -1;
        let mut last_block_is_list = false;

        while i < line_count {
            let ls = self.lines[i];
            let line = ls.slice(src);
            let (ta, tb) = trim_line_bounds(line);

            // 1. Blank line
            if ta == tb {
                i += 1;
                continue;
            }
            let trimmed = &line[ta..tb];

            if EXTENDED && let Some(end) = read(&self.lines, i) {
                if end <= i || end > line_count {
                    return false;
                }
                if trimmed.starts_with("::::") {
                    if is_page_fence(trimmed) {
                        page_colons = trimmed.bytes().take_while(|&b| b == b':').count();
                    } else if trimmed.len() == page_colons && is_long_close(trimmed) {
                        page_colons = 0;
                    }
                }
                arena.push_block(
                    crate::arena::BLK_EXTENSION,
                    0,
                    ls.u16_start,
                    self.lines[end - 1].u16_end,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    0,
                    i as u32,
                );
                i = end;
                last_block_is_list = false;
                continue;
            }

            // 2. Code fence (` ``` ` or `~~~`) -> delegate chapter to TS for
            // full score/diagram/callout/slot/unclosedCodeBlock fidelity.
            if !EXTENDED && fences && is_code_fence_open(line) {
                return false;
            }

            // 3. GFM block checks (thematic break, pipe table, block image)
            if gfm {
                if is_thematic_break(line) {
                    arena.push_block(
                        BLK_DIRECTIVE,
                        BFLAG_GFM_BREAK,
                        ls.u16_start,
                        ls.u16_end,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                        DIR_SPACE,
                    );
                    last_block_is_list = false;
                    i += 1;
                    continue;
                }
                if !EXTENDED && (may_open_pipe_table(src, &self.lines, i) || is_gfm_block_image_candidate(trimmed)) {
                    return false;
                }
            }

            // 4. Display math (`$$ ... $$` single-line or `$$` multi-line fence)
            // Fast O(1) first-byte guard: skip lines that cannot start with `$` after JS whitespace.
            let first_tb = trimmed.as_bytes()[0];
            if first_tb == b'$' || matches!(first_tb, 0xC2 | 0xE1 | 0xE2 | 0xE3 | 0xEF) {
                if let Some((tex_start, tex_end)) = match_block_math_single(line) {
                    let tex_u16_start = ls.u16_at(src, tex_start);
                    let tex_u16_end = ls.u16_at(src, tex_end);
                    arena.contents_flags |= CF_HAS_MATH_DISPLAY;
                    arena.push_block(
                        BLK_MATH_DISPLAY,
                        0,
                        ls.u16_start,
                        ls.u16_end,
                        tex_u16_start,
                        tex_u16_end,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                    );
                    if (i as isize) == interrupting_display_at || (i as isize) == last_display_end + 1 {
                        last_display_end = i as isize;
                    }
                    last_block_is_list = false;
                    i += 1;
                    continue;
                }

                if is_block_math_fence(line) {
                    let start_idx = i;
                    i += 1;
                    let mut closed = false;
                    while i < line_count {
                        if is_block_math_fence(self.lines[i].slice(src)) {
                            closed = true;
                            break;
                        }
                        i += 1;
                    }
                    let src_start = self.lines[start_idx].u16_start;
                    let src_end = if closed { self.lines[i].u16_end } else { self.lines[i - 1].u16_end };
                    // Join tex lines with '\n' in pool (or empty if 0 lines)
                    let (tex_off, tex_len) = join_lines_into_pool(src, &self.lines[start_idx + 1..i], arena);
                    arena.contents_flags |= CF_HAS_MATH_DISPLAY;
                    if !closed {
                        arena.push_issue(ISSUE_UNCLOSED_MATH_BLOCK, src_start, src_end, tex_off, tex_len, 1);
                    }
                    arena.push_block(
                        BLK_MATH_DISPLAY,
                        BFLAG_TEXT_IN_POOL,
                        src_start,
                        src_end,
                        tex_off,
                        tex_len,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                    );
                    if (start_idx as isize) == interrupting_display_at || (start_idx as isize) == last_display_end + 1 {
                        last_display_end = if closed { i as isize } else { (i as isize) - 1 };
                    }
                    if closed {
                        i += 1;
                    }
                    last_block_is_list = false;
                    continue;
                }
            }

            // 5. `::resource{id="..."}` (and fallback for `slot`/`link` variant)
            if trimmed.starts_with("::resource") {
                if let Some((id_rel_start, id_rel_end)) = match_simple_resource_directive(trimmed) {
                    let id_u16_start = ls.u16_at(src, ta + id_rel_start);
                    let id_u16_end = ls.u16_at(src, ta + id_rel_end);
                    arena.contents_flags |= CF_HAS_RESOURCE;
                    arena.push_block(
                        BLK_RESOURCE,
                        0,
                        ls.u16_start,
                        ls.u16_end,
                        id_u16_start,
                        id_u16_end,
                        0,
                        0,
                        0,
                        0,
                        0,
                        0,
                    );
                    last_block_is_list = false;
                    i += 1;
                    continue;
                }
                if !EXTENDED && (trimmed.contains("slot") || trimmed.contains("link")) {
                    return false;
                }
            }

            // 6. Fence lines (`::::page`, `:::`, `:::name{...}`, `::bank`)
            if !EXTENDED && trimmed.starts_with("::::") && (is_page_fence(trimmed) || is_long_close(trimmed)) {
                return false;
            }
            if trimmed.starts_with(":::") {
                if is_container_close(trimmed) {
                    if let Some(open) = self.container_stack.pop() {
                        let meta = (open.name_id << 24) | (open.id & 0x00FF_FFFF);
                        arena.push_block(BLK_CONTAINER_END, 0, ls.u16_start, ls.u16_end, 0, 0, 0, 0, 0, 0, 0, meta);
                        last_block_is_list = false;
                        i += 1;
                        continue;
                    }
                    if let Some(dir_id) = one_line_directive_before(src, &self.lines, i) {
                        arena.push_issue(ISSUE_STRAY_FENCE, ls.u16_start, ls.u16_end, dir_id, 0, 0);
                        last_block_is_list = false;
                        i += 1;
                        continue;
                    }
                } else if let Some((name, attrs_range)) = match_directive_line(trimmed) {
                    // Check special multi-line directives first
                    if let Some(dir_id) = directive_name_id(name) {
                        if matches!(dir_id, DIR_PAGE | DIR_STRIP | DIR_FIGURE | DIR_REFERENCES | DIR_TERMS) {
                            return false;
                        }
                        if dir_id == DIR_VERSE {
                            let attrs_blob = attrs_range.map_or("", |(s, e)| &trimmed[s..e]);
                            let blob_abs_u16 = attrs_range.map_or(ls.u16_start, |(s, _)| ls.u16_at(src, ta + s));
                            let Some(next_i) =
                                self.parse_verse_bayt(src, i, attrs_blob, blob_abs_u16, plus_underline, arena)
                            else {
                                return false;
                            };
                            last_block_is_list = false;
                            i = next_i;
                            continue;
                        }
                        // Single-line known directive
                        let attrs_blob = attrs_range.map_or("", |(s, e)| &trimmed[s..e]);
                        let blob_abs_u16 = attrs_range.map_or(ls.u16_start, |(s, _)| ls.u16_at(src, ta + s));
                        let (attr_start, attr_count, _, _, _) =
                            self.emit_directive_attrs(attrs_blob, blob_abs_u16, arena, false);
                        match dir_id {
                            DIR_TOC => arena.contents_flags |= CF_HAS_TOC,
                            DIR_INDEX => arena.contents_flags |= CF_HAS_INDEX,
                            DIR_SOLUTIONS => arena.contents_flags |= CF_HAS_SOLUTIONS,
                            DIR_GLOSSARY => arena.contents_flags |= CF_HAS_GLOSSARY,
                            _ => {}
                        }
                        arena.push_block(
                            BLK_DIRECTIVE,
                            0,
                            ls.u16_start,
                            ls.u16_end,
                            0,
                            0,
                            0,
                            0,
                            attr_start,
                            attr_count,
                            0,
                            dir_id,
                        );
                        last_block_is_list = false;
                        i += 1;
                        continue;
                    }

                    // Complex containers (exercise/solution/hint/module) -> delegate chapter
                    if is_fallback_container_name(name) {
                        return false;
                    }

                    // Known native container
                    if let Some(cont_id) = native_container_name_id(name) {
                        let cid = next_container_id;
                        next_container_id += 1;
                        let attrs_blob = attrs_range.map_or("", |(s, e)| &trimmed[s..e]);
                        let blob_abs_u16 = attrs_range.map_or(ls.u16_start, |(s, _)| ls.u16_at(src, ta + s));
                        let (attr_start, attr_count, has_id, has_dir_lang, has_slot) =
                            self.emit_directive_attrs(attrs_blob, blob_abs_u16, arena, true);
                        if has_id {
                            arena.contents_flags |= CF_HAS_CONTAINER_ID;
                        }
                        if has_dir_lang {
                            arena.contents_flags |= CF_HAS_DIR_OR_LANG;
                        }
                        let mut bflags = 0u32;
                        if attrs_range.is_some() && attr_count > 0 {
                            bflags |= BFLAG_HAS_ATTR_SOURCES;
                        }
                        if has_slot {
                            bflags |= BFLAG_HAS_SLOT;
                        }
                        self.container_stack.push(OpenContainer {
                            id: cid,
                            name_id: cont_id,
                            src_start: ls.u16_start,
                            src_end: ls.u16_end,
                        });
                        let meta = (cont_id << 24) | (cid & 0x00FF_FFFF);
                        arena.push_block(
                            BLK_CONTAINER_START,
                            bflags,
                            ls.u16_start,
                            ls.u16_end,
                            0,
                            0,
                            0,
                            0,
                            attr_start,
                            attr_count,
                            0,
                            meta,
                        );
                        last_block_is_list = false;
                        i += 1;
                        continue;
                    }
                }
            }

            // 7. Heading (`#{1,6}[ \t\u3000]+.+`)
            if trimmed.starts_with('#')
                && let Some((level, content_start_in_trimmed)) = match_heading(trimmed)
            {
                let content_byte_in_line = ta + content_start_in_trimmed;
                let mut raw_content = &trimmed[content_start_in_trimmed..];
                let content_abs_u16 = ls.u16_at(src, content_byte_in_line);
                let mut src_end = ls.u16_end;

                let mut attr_start = 0u32;
                let mut attr_count = 0u32;
                let mut bflags = 0u32;

                if let Some((title_end_byte, blob_start_rel, blob_end_rel)) =
                    match_heading_attrs(raw_content, &mut self.attr_tokens)
                {
                    let blob = &raw_content[blob_start_rel..blob_end_rel];
                    let blob_abs_u16 = content_abs_u16 + utf16_len(&raw_content.as_bytes()[..blob_start_rel]);
                    attr_start = arena.attr_count();
                    let mut has_slot = false;
                    let mut last_slot_idx: Option<usize> = None;
                    for (tidx, tok) in self.attr_tokens.iter().enumerate() {
                        if tok.invalid_key {
                            continue;
                        }
                        if !tok.is_id_shorthand && &blob[tok.key_start..tok.key_end] == "slot" {
                            last_slot_idx = Some(tidx);
                        }
                    }
                    for (tidx, tok) in self.attr_tokens.iter().enumerate() {
                        if tok.invalid_key {
                            continue;
                        }
                        let mut aflags = 0u32;
                        let (ka, kb) = if tok.is_id_shorthand {
                            aflags |= AFLAG_IS_ID_SHORTHAND;
                            (0, 0)
                        } else {
                            let k_u16_s = blob_abs_u16 + utf16_len(&blob.as_bytes()[..tok.key_start]);
                            let k_u16_e = k_u16_s + utf16_len(&blob.as_bytes()[tok.key_start..tok.key_end]);
                            let key_str = &blob[tok.key_start..tok.key_end];
                            if key_str == "dir" {
                                arena.contents_flags |= CF_HAS_DIR_OR_LANG;
                            }
                            (k_u16_s, k_u16_e)
                        };
                        if tok.quoted {
                            aflags |= AFLAG_QUOTED;
                        }
                        if tok.flag {
                            aflags |= AFLAG_FLAG;
                        }
                        if last_slot_idx == Some(tidx) {
                            let val_str = &blob[tok.val_start..tok.val_end];
                            if !val_str.trim().is_empty() {
                                aflags |= AFLAG_IS_SLOT;
                                has_slot = true;
                            }
                        }
                        let abs_vs = blob_abs_u16 + tok.val_start_u16;
                        let abs_ve = blob_abs_u16 + tok.val_end_u16;
                        arena.push_attr(ka, kb, abs_vs, abs_ve, abs_vs, abs_ve, aflags);
                        attr_count += 1;
                    }
                    // The value coordinates also cover unquoted values,
                    // shorthand ids (without '#') and the names of flags.
                    if attr_count > 0 {
                        bflags |= BFLAG_HAS_ATTR_SOURCES;
                    }
                    if has_slot {
                        bflags |= BFLAG_HAS_SLOT;
                    }
                    raw_content = &raw_content[..title_end_byte];
                    src_end = content_abs_u16 + utf16_len(raw_content.as_bytes());
                }

                arena.contents_flags |= CF_HAS_HEADING;
                let content_u16_len = utf16_len(raw_content.as_bytes());
                let content_u16_end = content_abs_u16 + content_u16_len;

                // Heading fast inline parse (exact match to headingLines.ts when no trailing whitespace mismatch)
                let outcome = if content_u16_end == src_end {
                    parse_inline_slice(arena, raw_content, content_abs_u16, plus_underline)
                } else {
                    scan_text_flags(raw_content, &mut arena.contents_flags);
                    InlineOutcome::NeedsTs
                };

                match outcome {
                    InlineOutcome::PlainIdentity => {
                        arena.rust_inline_blocks += 1;
                        arena.push_block(
                            BLK_HEADING,
                            bflags | BFLAG_PLAIN_IDENTITY,
                            ls.u16_start,
                            src_end,
                            content_abs_u16,
                            content_u16_end,
                            0,
                            0,
                            attr_start,
                            attr_count,
                            0,
                            level as u32,
                        );
                    }
                    InlineOutcome::ParsedSpans { span_start, span_count, smap_start } => {
                        arena.rust_inline_blocks += 1;
                        arena.push_block(
                            BLK_HEADING,
                            bflags,
                            ls.u16_start,
                            src_end,
                            content_abs_u16,
                            content_u16_end,
                            span_start,
                            span_count,
                            attr_start,
                            attr_count,
                            smap_start,
                            level as u32,
                        );
                    }
                    InlineOutcome::NeedsTs => {
                        arena.ts_inline_blocks += 1;
                        arena.push_block(
                            BLK_HEADING,
                            bflags | BFLAG_TS_INLINE,
                            ls.u16_start,
                            src_end,
                            content_abs_u16,
                            content_u16_end,
                            0,
                            0,
                            attr_start,
                            attr_count,
                            0,
                            level as u32,
                        );
                    }
                }
                last_block_is_list = false;
                i += 1;
                continue;
            }

            // 8. List items (unordered, ordered, task)
            if match_list_item(line).is_some() {
                if !last_block_is_list {
                    self.open_list_items.clear();
                }
                while i < line_count {
                    let cur_ls = self.lines[i];
                    let cur_raw = cur_ls.slice(src);
                    if let Some(item) = match_list_item(cur_raw) {
                        let col = indent_column(&cur_raw[..item.leading_end]);
                        while let Some(&top) = self.open_list_items.last() {
                            if col < top + NEST_STEP {
                                self.open_list_items.pop();
                            } else {
                                break;
                            }
                        }
                        self.open_list_items.push(col);
                        let depth = self.open_list_items.len().clamp(1, MAX_LIST_DEPTH) as u32;

                        let item_text = &cur_raw[item.text_start..];
                        let lead_bytes = trim_line_start_byte(item_text);
                        let written = &item_text[lead_bytes..];
                        let written_u16_start = cur_ls.u16_at(src, item.text_start + lead_bytes);

                        let mut bflags = (item.kind << BFLAG_LIST_KIND_SHIFT) | (depth << BFLAG_LIST_DEPTH_SHIFT);
                        if item.checked {
                            bflags |= BFLAG_TASK_CHECKED;
                        }
                        if item.has_start_number {
                            bflags |= BFLAG_HAS_START_NUMBER;
                        }
                        if i + 1 < line_count {
                            bflags |= BFLAG_LINE_FEED_AFTER;
                        }

                        // Notice: `written` runs to end of `cur_raw` (`cur_ls.u16_end`).
                        let outcome = parse_inline_slice(arena, written, written_u16_start, plus_underline);
                        match outcome {
                            InlineOutcome::PlainIdentity => {
                                arena.rust_inline_blocks += 1;
                                arena.push_block(
                                    BLK_LIST_ITEM,
                                    bflags | BFLAG_PLAIN_IDENTITY,
                                    cur_ls.u16_start,
                                    cur_ls.u16_end,
                                    written_u16_start,
                                    cur_ls.u16_end,
                                    0,
                                    0,
                                    0,
                                    0,
                                    0,
                                    item.start_number,
                                );
                            }
                            InlineOutcome::ParsedSpans { span_start, span_count, smap_start } => {
                                arena.rust_inline_blocks += 1;
                                arena.push_block(
                                    BLK_LIST_ITEM,
                                    bflags,
                                    cur_ls.u16_start,
                                    cur_ls.u16_end,
                                    written_u16_start,
                                    cur_ls.u16_end,
                                    span_start,
                                    span_count,
                                    0,
                                    0,
                                    smap_start,
                                    item.start_number,
                                );
                            }
                            InlineOutcome::NeedsTs => {
                                arena.ts_inline_blocks += 1;
                                arena.push_block(
                                    BLK_LIST_ITEM,
                                    bflags | BFLAG_TS_INLINE,
                                    cur_ls.u16_start,
                                    cur_ls.u16_end,
                                    written_u16_start,
                                    cur_ls.u16_end,
                                    0,
                                    0,
                                    0,
                                    0,
                                    0,
                                    item.start_number,
                                );
                            }
                        }
                        last_block_is_list = true;
                        i += 1;
                        continue;
                    }
                    // Allow a single blank line followed by another list item
                    if is_blank_line(cur_raw)
                        && i + 1 < line_count
                        && match_list_item(self.lines[i + 1].slice(src)).is_some()
                    {
                        i += 1;
                        continue;
                    }
                    break;
                }
                continue;
            }

            // 9. Blockquote (`>`)
            if trimmed.starts_with('>') {
                let start_idx = i;
                let mut last_idx = i;
                while i < line_count {
                    let ql = trim_line(self.lines[i].slice(src));
                    if !ql.starts_with('>') {
                        break;
                    }
                    scan_text_flags(ql, &mut arena.contents_flags);
                    last_idx = i;
                    i += 1;
                }
                let src_start = self.lines[start_idx].u16_start;
                let src_end = self.lines[last_idx].u16_end;
                let mut bflags = BFLAG_TS_INLINE;
                if last_idx > start_idx {
                    bflags |= BFLAG_MULTILINE;
                }
                if last_idx + 1 < line_count {
                    bflags |= BFLAG_LINE_FEED_AFTER;
                }
                arena.ts_inline_blocks += 1;
                arena.push_block(BLK_BLOCKQUOTE, bflags, src_start, src_end, src_start, src_end, 0, 0, 0, 0, 0, 0);
                last_block_is_list = false;
                continue;
            }

            // 10. Paragraph — collect consecutive non-blank, non-interrupting lines
            let start_idx = i;
            let mut last_idx = i;
            while i < line_count {
                let raw_l = self.lines[i].slice(src);
                let pl = trim_line(raw_l);
                if pl.is_empty() {
                    break;
                }
                if match_heading(pl).is_some() || pl.starts_with('>') || is_unordered_list_item(raw_l) {
                    break;
                }
                if i > start_idx {
                    if is_fence_line(pl)
                        || is_page_fence(pl)
                        || (EXTENDED && page_colons == pl.len() && is_long_close(pl))
                    {
                        break;
                    }
                    if fences && is_code_fence_open(raw_l) {
                        break;
                    }
                    if match_footnote_def(pl).is_some() {
                        break;
                    }
                    if gfm && (is_thematic_break(raw_l) || may_open_pipe_table(src, &self.lines, i)) {
                        if !EXTENDED && may_open_pipe_table(src, &self.lines, i) {
                            return false;
                        }
                        break;
                    }
                    if is_interrupting_math_single(raw_l)
                        || (is_block_math_fence(raw_l) && has_closing_math_fence(src, &self.lines, i))
                    {
                        interrupting_display_at = i as isize;
                        break;
                    }
                }
                last_idx = i;
                i += 1;
            }

            let first_ls = self.lines[start_idx];
            let first_raw = first_ls.slice(src);
            let (fta, ftb) = trim_line_bounds(first_raw);
            let first_pl = &first_raw[fta..ftb];

            // Check trailing `{breaks="..."}` on last line (rare #2285) -> delegate chapter
            let last_pl = trim_line(self.lines[last_idx].slice(src));
            if !EXTENDED && last_pl.ends_with('}') && last_pl.contains("breaks") {
                return false;
            }

            let mut src_start = first_ls.u16_start;
            let src_end = self.lines[last_idx].u16_end;
            let mut bflags = 0u32;
            let mut attr_start = 0u32;
            let mut attr_count = 0u32;

            let mut first_body_byte_in_line = fta;
            let mut has_fn_def = false;
            if let Some((id_end_in_pl, match_len_in_pl)) = match_footnote_def(first_pl) {
                has_fn_def = true;
                arena.contents_flags |= CF_HAS_FOOTNOTE_DEF;
                bflags |= BFLAG_HAS_FN_DEF;
                let def_u16_start = first_ls.u16_at(src, fta + 2); // past `[^`
                let def_u16_end = first_ls.u16_at(src, fta + id_end_in_pl);
                attr_start = arena.attr_count();
                arena.push_attr(0, 0, def_u16_start, def_u16_end, def_u16_start, def_u16_end, AFLAG_IS_FN_DEF);
                attr_count = 1;
                first_body_byte_in_line = fta + match_len_in_pl;
                src_start = first_ls.u16_at(src, first_body_byte_in_line);
            }

            if (start_idx as isize) == last_display_end + 1 && !has_fn_def {
                bflags |= BFLAG_CONTINUES_PARA;
            }
            if last_idx + 1 < line_count {
                bflags |= BFLAG_LINE_FEED_AFTER;
            }

            if last_idx == start_idx {
                let body_u16_start = first_ls.u16_at(src, first_body_byte_in_line);
                let body_u16_end = first_ls.u16_at(src, ftb);
                let outcome = if !has_fn_def
                    && first_body_byte_in_line == 0
                    && ftb == first_raw.len()
                    && first_ls.is_plain_safe()
                {
                    if first_ls.has_quotes() {
                        arena.contents_flags |= crate::arena::CF_HAS_QUOTES;
                    }
                    InlineOutcome::PlainIdentity
                } else {
                    let body_slice = &first_raw[first_body_byte_in_line..ftb];
                    parse_inline_slice(arena, body_slice, body_u16_start, plus_underline)
                };
                match outcome {
                    InlineOutcome::PlainIdentity => {
                        arena.rust_inline_blocks += 1;
                        arena.push_block(
                            BLK_PARAGRAPH,
                            bflags | BFLAG_PLAIN_IDENTITY,
                            src_start,
                            src_end,
                            body_u16_start,
                            body_u16_end,
                            0,
                            0,
                            attr_start,
                            attr_count,
                            0,
                            0,
                        );
                    }
                    InlineOutcome::ParsedSpans { span_start, span_count, smap_start } => {
                        arena.rust_inline_blocks += 1;
                        arena.push_block(
                            BLK_PARAGRAPH,
                            bflags,
                            src_start,
                            src_end,
                            body_u16_start,
                            body_u16_end,
                            span_start,
                            span_count,
                            attr_start,
                            attr_count,
                            smap_start,
                            0,
                        );
                    }
                    InlineOutcome::NeedsTs => {
                        arena.ts_inline_blocks += 1;
                        arena.push_block(
                            BLK_PARAGRAPH,
                            bflags | BFLAG_TS_INLINE,
                            src_start,
                            src_end,
                            body_u16_start,
                            body_u16_end,
                            0,
                            0,
                            attr_start,
                            attr_count,
                            0,
                            0,
                        );
                    }
                }
            } else {
                // Multi-line paragraph: scan flags and delegate inline joining to TS `breakingRun`.
                for line_span in &self.lines[start_idx..=last_idx] {
                    scan_text_flags(line_span.slice(src), &mut arena.contents_flags);
                }
                arena.ts_inline_blocks += 1;
                arena.push_block(
                    BLK_PARAGRAPH,
                    bflags | BFLAG_TS_INLINE | BFLAG_MULTILINE,
                    src_start,
                    src_end,
                    src_start,
                    src_end,
                    0,
                    0,
                    attr_start,
                    attr_count,
                    0,
                    0,
                );
            }
            last_block_is_list = false;
        }

        // Auto-close any open containers at EOF (innermost-first), matching blockParser.ts line 569.
        while let Some(open) = self.container_stack.pop() {
            let meta = (open.name_id << 24) | (open.id & 0x00FF_FFFF);
            arena.push_block(BLK_CONTAINER_END, 0, total_u16, total_u16, 0, 0, 0, 0, 0, 0, 0, meta);
            arena.push_issue(ISSUE_UNCLOSED_CONTAINER, open.src_start, open.src_end, open.name_id, open.id, 0);
        }

        arena.finalize_meta();
        true
    }

    /// Emits leniently-scanned directive/container attrs into `arena.attrs_u32`.
    /// Returns `(attr_start, attr_count, has_id, has_dir_or_lang, has_slot)`.
    fn emit_directive_attrs(
        &mut self,
        blob: &str,
        blob_abs_u16: u32,
        arena: &mut ChapterArena,
        is_container: bool,
    ) -> (u32, u32, bool, bool, bool) {
        let attr_start = arena.attr_count();
        if blob.is_empty() {
            return (attr_start, 0, false, false, false);
        }
        scan_directive_attrs(blob, &mut self.attr_tokens);
        let mut has_id = false;
        let mut has_dir_lang = false;
        let mut has_slot = false;
        let mut last_slot_idx: Option<usize> = None;

        if is_container {
            for (idx, tok) in self.attr_tokens.iter().enumerate() {
                if !tok.is_id_shorthand && &blob[tok.key_start..tok.key_end] == "slot" {
                    last_slot_idx = Some(idx);
                }
            }
        }

        for (idx, tok) in self.attr_tokens.iter().enumerate() {
            let mut aflags = 0u32;
            let (ka, kb) = if tok.is_id_shorthand {
                aflags |= AFLAG_IS_ID_SHORTHAND;
                if !blob[tok.val_start..tok.val_end].trim().is_empty() {
                    has_id = true;
                }
                (0, 0)
            } else {
                let k_u16_s = blob_abs_u16 + utf16_len(&blob.as_bytes()[..tok.key_start]);
                let k_u16_e = k_u16_s + utf16_len(&blob.as_bytes()[tok.key_start..tok.key_end]);
                let key_str = &blob[tok.key_start..tok.key_end];
                if key_str == "id" && !blob[tok.val_start..tok.val_end].trim().is_empty() {
                    has_id = true;
                } else if key_str == "dir" || key_str == "lang" {
                    has_dir_lang = true;
                }
                (k_u16_s, k_u16_e)
            };
            if tok.quoted {
                aflags |= AFLAG_QUOTED;
            }
            if tok.flag {
                aflags |= AFLAG_FLAG;
            }
            if last_slot_idx == Some(idx) && !blob[tok.val_start..tok.val_end].trim().is_empty() {
                aflags |= AFLAG_IS_SLOT;
                has_slot = true;
            }
            let abs_vs = blob_abs_u16 + tok.val_start_u16;
            let abs_ve = blob_abs_u16 + tok.val_end_u16;
            arena.push_attr(ka, kb, abs_vs, abs_ve, abs_vs, abs_ve, aflags);
        }

        let attr_count = arena.attr_count() - attr_start;
        (attr_start, attr_count, has_id, has_dir_lang, has_slot)
    }

    /// Parses a `:::verse` block in bayt layout (`||` or spaced `\\`).
    /// Returns `Some(next_line_idx)` on success, or `None` to delegate the
    /// chapter to TS (e.g. stanza line layout or complex inline markup inside a bayt).
    fn parse_verse_bayt(
        &mut self,
        src: &str,
        start: usize,
        attrs_blob: &str,
        blob_abs_u16: u32,
        plus_underline: bool,
        arena: &mut ChapterArena,
    ) -> Option<usize> {
        let line_count = self.lines.len();
        let mut end = start + 1;
        while end < line_count && !is_container_close(trim_js_slice(self.lines[end].slice(src))) {
            end += 1;
        }

        // Check `layout` attribute
        scan_directive_attrs(attrs_blob, &mut self.attr_tokens);
        let mut layout_val: Option<&str> = None;
        for tok in &self.attr_tokens {
            if !tok.is_id_shorthand && &attrs_blob[tok.key_start..tok.key_end] == "layout" {
                layout_val = Some(trim_js_slice(&attrs_blob[tok.val_start..tok.val_end]));
            }
        }
        let is_layout_bayt = layout_val.is_some_and(|v| v.eq_ignore_ascii_case("bayt"));
        let is_layout_lines = layout_val.is_some_and(|v| v.eq_ignore_ascii_case("lines"));
        let separated = (start + 1..end).any(|k| {
            let r = self.lines[k].slice(src);
            r.contains("||") || find_wiki_hemistich_sep(r).is_some()
        });
        if !(is_layout_bayt || (!is_layout_lines && separated)) {
            return None; // Stanza line layout -> TS
        }

        let (attr_start, attr_count, _, has_dir_lang, _) =
            self.emit_directive_attrs(attrs_blob, blob_abs_u16, arena, false);
        if has_dir_lang {
            arena.contents_flags |= CF_HAS_DIR_OR_LANG;
        }
        arena.contents_flags |= CF_HAS_VERSE;

        let span_start = arena.span_count();
        let smap_start = arena.smap_u32.len() as u32;
        let mut has_any_text = false;
        let mut last_line = start;

        for k in start + 1..end {
            let ls = self.lines[k];
            let raw = ls.slice(src);
            let (ja, jb) = trim_js_bounds(raw);
            if ja == jb {
                continue;
            }
            if has_any_text {
                arena.push_span(SFLAG_SEP_NL, 0, 0, 0, 0, 0);
                arena.smap_u32.push(ls.u16_start - 1);
            }
            let cut = raw.find("||").or_else(|| find_wiki_hemistich_sep(raw).map(|idx| idx + 1));

            if let Some(cut_byte) = cut {
                // Left hemistich
                let left_raw = &raw[..cut_byte];
                let (la, lb) = trim_js_bounds(left_raw);
                if la < lb {
                    let h_u16_s = ls.u16_at(src, la);
                    let h_u16_e = ls.u16_at(src, lb);
                    if !push_hemistich(arena, &left_raw[la..lb], h_u16_s, h_u16_e, plus_underline) {
                        return None;
                    }
                }
                // Separator `\t` mapped to `cut`
                let cut_u16 = ls.u16_at(src, cut_byte);
                arena.push_span(SFLAG_SEP_TAB, 0, 0, 0, 0, 0);
                arena.smap_u32.push(cut_u16);
                has_any_text = true;

                // Right hemistich
                let right_start = cut_byte + 2;
                if right_start < raw.len() {
                    let right_raw = &raw[right_start..];
                    let (ra, rb) = trim_js_bounds(right_raw);
                    if ra < rb {
                        let h_u16_s = ls.u16_at(src, right_start + ra);
                        let h_u16_e = ls.u16_at(src, right_start + rb);
                        if !push_hemistich(arena, &right_raw[ra..rb], h_u16_s, h_u16_e, plus_underline) {
                            return None;
                        }
                    }
                }
            } else {
                let h_u16_s = ls.u16_at(src, ja);
                let h_u16_e = ls.u16_at(src, jb);
                if !push_hemistich(arena, &raw[ja..jb], h_u16_s, h_u16_e, plus_underline) {
                    return None;
                }
                has_any_text = true;
            }
            last_line = k;
        }

        let closed = end < line_count;
        let next = if closed { end + 1 } else { end };
        if !has_any_text {
            return Some(next);
        }

        let span_count = arena.span_count() - span_start;
        let src_start = self.lines[start].u16_start;
        let src_end = if closed { self.lines[end].u16_end } else { self.lines[last_line].u16_end };
        arena.rust_inline_blocks += 1;
        arena.push_block(
            BLK_VERSE_BAYT,
            0,
            src_start,
            src_end,
            0,
            0,
            span_start,
            span_count,
            attr_start,
            attr_count,
            smap_start,
            0,
        );
        Some(next)
    }
}

/// Pushes one hemistich's spans + sourceMap into `arena`.
fn push_hemistich(arena: &mut ChapterArena, body: &str, u16_start: u32, u16_end: u32, plus_underline: bool) -> bool {
    match parse_inline_slice(arena, body, u16_start, plus_underline) {
        InlineOutcome::PlainIdentity => {
            arena.push_span(0, u16_start, u16_end, 0, 0, 0);
            let len = (u16_end - u16_start) as usize;
            arena.smap_u32.reserve(len);
            for k in u16_start..u16_end {
                arena.smap_u32.push(k);
            }
            true
        }
        InlineOutcome::ParsedSpans { .. } => true,
        InlineOutcome::NeedsTs => false,
    }
}

fn join_lines_into_pool(src: &str, lines: &[LineSpan], arena: &mut ChapterArena) -> (u32, u32) {
    let start = arena.strings_u8.len() as u32;
    for (idx, ls) in lines.iter().enumerate() {
        if idx > 0 {
            arena.strings_u8.push(b'\n');
        }
        arena.strings_u8.extend_from_slice(ls.slice(src).as_bytes());
    }
    let len = arena.strings_u8.len() as u32 - start;
    (start, len)
}

#[inline]
fn trim_js_slice(s: &str) -> &str {
    let (a, b) = trim_js_bounds(s);
    &s[a..b]
}

// ---------------------------------------------------------------------------
// Line-level pattern matchers (exact ports of blockParser.ts regexes)
// ---------------------------------------------------------------------------

/// `CODE_FENCE_OPEN_RE`: `^( {0,3})(`{3,}|~{3,})(.*)$` with no backtick in backtick-fence info.
fn is_code_fence_open(line: &str) -> bool {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    if i >= len {
        return false;
    }
    let ch = bytes[i];
    if ch != b'`' && ch != b'~' {
        return false;
    }
    let mut count = 0usize;
    while i < len && bytes[i] == ch {
        count += 1;
        i += 1;
    }
    if count < 3 {
        return false;
    }
    if ch == b'`' && bytes[i..].contains(&b'`') {
        return false;
    }
    true
}

/// `THEMATIC_BREAK_RE`: `^ {0,3}([-*_])(?:[ \t]*\1){2,}[ \t]*$`
fn is_thematic_break(line: &str) -> bool {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len && i < 3 && bytes[i] == b' ' {
        i += 1;
    }
    if i >= len {
        return false;
    }
    let ch = bytes[i];
    if ch != b'-' && ch != b'*' && ch != b'_' {
        return false;
    }
    let mut count = 0usize;
    while i < len {
        let b = bytes[i];
        if b == ch {
            count += 1;
        } else if b != b' ' && b != b'\t' {
            return false;
        }
        i += 1;
    }
    count >= 3
}

/// Fast check for GFM link definitions (`[label]: url`) outside code/math fences.
fn has_gfm_link_definition(src: &str, lines: &[LineSpan]) -> bool {
    let mut fence: Option<u8> = None;
    let mut in_math = false;
    for ls in lines {
        let line = ls.slice(src);
        let bytes = line.as_bytes();
        let mut p = 0usize;
        while p < bytes.len() && p < 3 && bytes[p] == b' ' {
            p += 1;
        }
        if p + 3 <= bytes.len()
            && ((bytes[p] == b'`' && bytes[p + 1] == b'`' && bytes[p + 2] == b'`')
                || (bytes[p] == b'~' && bytes[p + 1] == b'~' && bytes[p + 2] == b'~'))
        {
            let ch = bytes[p];
            if fence.is_none() {
                fence = Some(ch);
            } else if fence == Some(ch) {
                fence = None;
            }
            continue;
        }
        if fence.is_some() {
            continue;
        }
        if is_block_math_fence(line) {
            in_math = !in_math;
            continue;
        }
        if in_math {
            continue;
        }
        if p < bytes.len() && bytes[p] == b'[' && line.contains("]:") {
            // Conservative: if it starts with `[` (not `[^` or `[@`) and has `]:` followed by non-space, delegate!
            if p + 1 < bytes.len() && bytes[p + 1] != b'^' && bytes[p + 1] != b'@' {
                return true;
            }
        }
    }
    false
}

/// Fast O(1)-reject check whether line `k` might open a GFM pipe table or its `Table:` caption.
#[inline]
fn may_open_pipe_table(src: &str, lines: &[LineSpan], k: usize) -> bool {
    if lines[k].has_pipe()
        && k + 1 < lines.len()
        && lines[k + 1].has_pipe()
        && lines[k + 1].slice(src).as_bytes().contains(&b'-')
    {
        return true;
    }
    let cur = lines[k].slice(src);
    if cur.len() < 6 {
        return false;
    }
    let fb = cur.as_bytes()[0];
    if fb != b'T' && fb != b't' && fb > 0x20 && !matches!(fb, 0xC2 | 0xE1 | 0xE2 | 0xE3 | 0xEF) {
        return false;
    }
    let trimmed = trim_js_slice(cur);
    if trimmed.len() >= 6 && trimmed.as_bytes()[..6].eq_ignore_ascii_case(b"table:") {
        if k + 2 < lines.len()
            && lines[k + 1].has_pipe()
            && lines[k + 2].has_pipe()
            && lines[k + 2].slice(src).as_bytes().contains(&b'-')
        {
            return true;
        }
        if k + 3 < lines.len()
            && trim_js_slice(lines[k + 1].slice(src)).is_empty()
            && lines[k + 2].has_pipe()
            && lines[k + 3].has_pipe()
            && lines[k + 3].slice(src).as_bytes().contains(&b'-')
        {
            return true;
        }
    }
    false
}

#[inline]
fn is_gfm_block_image_candidate(trimmed: &str) -> bool {
    trimmed.starts_with("![") || trimmed.starts_with("[![")
}

/// `BLOCK_MATH_SINGLE_RE`: `^\s*\$\$([\s\S]+?)\$\$\s*$`
fn match_block_math_single(line: &str) -> Option<(usize, usize)> {
    let (a, b) = trim_js_bounds(line);
    if b - a <= 4 {
        return None;
    }
    let bytes = line.as_bytes();
    if bytes[a] == b'$' && bytes[a + 1] == b'$' && bytes[b - 2] == b'$' && bytes[b - 1] == b'$' {
        Some((a + 2, b - 2))
    } else {
        None
    }
}

/// `INTERRUPTING_MATH_SINGLE_RE`: single-line `$$...$$` with no `$$` inside.
fn is_interrupting_math_single(line: &str) -> bool {
    let Some((s, e)) = match_block_math_single(line) else {
        return false;
    };
    !line[s..e].contains("$$")
}

/// `BLOCK_MATH_FENCE_RE`: `^\s*\$\$\s*$`
#[inline]
fn is_block_math_fence(line: &str) -> bool {
    trim_js_slice(line) == "$$"
}

fn has_closing_math_fence(src: &str, lines: &[LineSpan], k: usize) -> bool {
    for ls in &lines[k + 1..] {
        let l = ls.slice(src);
        if is_blank_line(l) {
            return false;
        }
        if is_block_math_fence(l) {
            return true;
        }
    }
    false
}

/// `RESOURCE_DIRECTIVE_RE`: `^::resource\s*\{id="([^"]+)"\}\s*$`
fn match_simple_resource_directive(trimmed: &str) -> Option<(usize, usize)> {
    let rest = trimmed.strip_prefix("::resource")?;
    let mut p = "::resource".len();
    for ch in rest.chars() {
        if is_js_whitespace(ch) {
            p += ch.len_utf8();
        } else {
            break;
        }
    }
    let after = &trimmed[p..];
    if !after.starts_with("{id=\"") {
        return None;
    }
    let id_start = p + "{id=\"".len();
    let rel_quote = trimmed[id_start..].find('"')?;
    if rel_quote == 0 {
        return None;
    }
    let id_end = id_start + rel_quote;
    let tail = &trimmed[id_end + 1..];
    if !tail.starts_with('}') {
        return None;
    }
    if tail[1..].chars().all(is_js_whitespace) { Some((id_start, id_end)) } else { None }
}

/// `CONTAINER_CLOSE_RE`: `^:::\s*$`
#[inline]
fn is_container_close(trimmed: &str) -> bool {
    trimmed.strip_prefix(":::").is_some_and(|rest| rest.chars().all(is_js_whitespace))
}

/// `LONG_CLOSE_RE`: `^(:{4,})\s*$`
fn is_long_close(trimmed: &str) -> bool {
    let colons = trimmed.bytes().take_while(|&b| b == b':').count();
    colons >= 4 && trimmed[colons..].chars().all(is_js_whitespace)
}

/// `PAGE_FENCE_RE`: `^(:{4,})\s*page(?:\s*\{([^}]*)\})?\s*$`
pub fn is_page_fence(trimmed: &str) -> bool {
    let colons = trimmed.bytes().take_while(|&b| b == b':').count();
    if colons < 4 {
        return false;
    }
    let rest = trim_js_slice(&trimmed[colons..]);
    let Some(after) = rest.strip_prefix("page") else {
        return false;
    };
    let after = trim_js_slice(after);
    if after.is_empty() {
        return true;
    }
    after.starts_with('{') && after.ends_with('}') && !after[1..after.len() - 1].contains('}')
}

/// `DIRECTIVE_RE`: `^:::\s*([a-z][a-z0-9-]*)\s*(?:\{([^}]*)\}\s*)?$`
/// Returns `(name, Option<(blob_start, blob_end)>)` relative to `trimmed`.
fn match_directive_line(trimmed: &str) -> Option<(&str, Option<(usize, usize)>)> {
    if !trimmed.starts_with(":::") {
        return None;
    }
    let bytes = trimmed.as_bytes();
    let len = bytes.len();
    let mut p = 3usize;
    while p < len {
        let ch = trimmed[p..].chars().next().unwrap();
        if is_js_whitespace(ch) {
            p += ch.len_utf8();
        } else {
            break;
        }
    }
    if p >= len || !bytes[p].is_ascii_lowercase() {
        return None;
    }
    let name_start = p;
    p += 1;
    while p < len && (bytes[p].is_ascii_lowercase() || bytes[p].is_ascii_digit() || bytes[p] == b'-') {
        p += 1;
    }
    let name_end = p;
    while p < len {
        let ch = trimmed[p..].chars().next().unwrap();
        if is_js_whitespace(ch) {
            p += ch.len_utf8();
        } else {
            break;
        }
    }
    if p == len {
        return Some((&trimmed[name_start..name_end], None));
    }
    if bytes[p] != b'{' {
        return None;
    }
    let blob_start = p + 1;
    let rel_close = trimmed[blob_start..].find('}')?;
    let blob_end = blob_start + rel_close;
    let after = &trimmed[blob_end + 1..];
    if after.chars().all(is_js_whitespace) {
        Some((&trimmed[name_start..name_end], Some((blob_start, blob_end))))
    } else {
        None
    }
}

#[inline]
fn is_fence_line(trimmed: &str) -> bool {
    trimmed.starts_with(":::") && (is_container_close(trimmed) || match_directive_line(trimmed).is_some())
}

fn one_line_directive_before(src: &str, lines: &[LineSpan], at: usize) -> Option<u32> {
    let mut j = at;
    while j > 0 {
        j -= 1;
        let l = lines[j].slice(src);
        if is_blank_line(l) {
            continue;
        }
        let t = trim_js_slice(l);
        if let Some((name, _)) = match_directive_line(t)
            && let Some(dir_id) = directive_name_id(name)
            && is_one_line_directive(dir_id)
        {
            return Some(dir_id);
        }
        return None;
    }
    None
}

/// `HEADING_RE`: `^(#{1,6})[ \t\u3000]+(.+)$` on `trimmed`.
/// Returns `(level, content_start_byte_in_trimmed)`.
fn match_heading(trimmed: &str) -> Option<(usize, usize)> {
    let bytes = trimmed.as_bytes();
    let mut hashes = 0usize;
    while hashes < bytes.len() && hashes < 7 && bytes[hashes] == b'#' {
        hashes += 1;
    }
    if hashes == 0 || hashes > 6 || hashes >= bytes.len() {
        return None;
    }
    let mut p = hashes;
    while p < bytes.len() {
        let b = bytes[p];
        if b == b' ' || b == b'\t' {
            p += 1;
        } else if b == 0xE3 && p + 2 < bytes.len() && bytes[p + 1] == 0x80 && bytes[p + 2] == 0x80 {
            p += 3; // U+3000
        } else {
            break;
        }
    }
    if p == hashes || p >= bytes.len() {
        return None;
    }
    Some((hashes, p))
}

struct ListItemMatch {
    kind: u32, // 0 = unordered, 1 = ordered, 2 = task
    leading_end: usize,
    text_start: usize,
    start_number: u32,
    has_start_number: bool,
    checked: bool,
}

#[inline]
fn skip_list_ws(line: &str, mut p: usize) -> usize {
    let bytes = line.as_bytes();
    while p < bytes.len() {
        let b = bytes[p];
        if b == b' ' || b == b'\t' {
            p += 1;
        } else if b == 0xE3 && p + 2 < bytes.len() && bytes[p + 1] == 0x80 && bytes[p + 2] == 0x80 {
            p += 3;
        } else {
            break;
        }
    }
    p
}

#[inline]
fn take_one_list_ws(line: &str, p: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    if p >= bytes.len() {
        return None;
    }
    let b = bytes[p];
    if b == b' ' || b == b'\t' {
        Some(p + 1)
    } else if b == 0xE3 && p + 2 < bytes.len() && bytes[p + 1] == 0x80 && bytes[p + 2] == 0x80 {
        Some(p + 3)
    } else {
        None
    }
}

/// Exact match to `LIST_ITEM_RE`: `^([ \t\u3000]*)([-*+])[ \t\u3000](.*)$`
fn is_unordered_list_item(line: &str) -> bool {
    let p = skip_list_ws(line, 0);
    let bytes = line.as_bytes();
    if p >= bytes.len() {
        return false;
    }
    let b = bytes[p];
    if b != b'-' && b != b'*' && b != b'+' {
        return false;
    }
    take_one_list_ws(line, p + 1).is_some()
}

/// Matches `TASK_ITEM_RE`, `ORDERED_LIST_ITEM_RE`, or `LIST_ITEM_RE`.
fn match_list_item(line: &str) -> Option<ListItemMatch> {
    let leading_end = skip_list_ws(line, 0);
    let bytes = line.as_bytes();
    if leading_end >= bytes.len() {
        return None;
    }
    let b = bytes[leading_end];

    // Bullet or task item: `-`, `*`, `+`
    if b == b'-' || b == b'*' || b == b'+' {
        let after_bullet_ws = skip_list_ws(line, leading_end + 1);
        if after_bullet_ws > leading_end + 1
            && after_bullet_ws + 3 <= bytes.len()
            && bytes[after_bullet_ws] == b'['
            && matches!(bytes[after_bullet_ws + 1], b' ' | b'x' | b'X')
            && bytes[after_bullet_ws + 2] == b']'
            && let Some(text_start) = take_one_list_ws(line, after_bullet_ws + 3)
        {
            // Note: TASK_ITEM_RE only allows `[ \t\u3000]+` between bullet and `[x]`,
            // and `markerLength` in listLines.ts assumes 1 space after bullet; only handle
            // the standard 1-ws case identically (if multiple spaces before `[x]`, still matches `text_start`!).
            return Some(ListItemMatch {
                kind: 2,
                leading_end,
                text_start,
                start_number: 0,
                has_start_number: false,
                checked: bytes[after_bullet_ws + 1] != b' ',
            });
        }
        let text_start = take_one_list_ws(line, leading_end + 1)?;
        return Some(ListItemMatch {
            kind: 0,
            leading_end,
            text_start,
            start_number: 0,
            has_start_number: false,
            checked: false,
        });
    }

    // Ordered list item: ASCII `0-9`, Arabic-Indic `٠-٩` (U+0660..U+0669), or Persian `۰-۹` (U+06F0..U+06F9)
    let mut p = leading_end;
    let mut num: u64 = 0;
    let mut digit_kind: u8 = 0; // 1 = ASCII, 2 = Arabic-Indic, 3 = Persian
    while p < bytes.len() {
        let ch = line[p..].chars().next().unwrap();
        let (dk, dval) = match ch {
            '0'..='9' => (1, (ch as u32 - '0' as u32) as u64),
            '\u{0660}'..='\u{0669}' => (2, (ch as u32 - 0x0660) as u64),
            '\u{06F0}'..='\u{06F9}' => (3, (ch as u32 - 0x06F0) as u64),
            _ => break,
        };
        if digit_kind == 0 {
            digit_kind = dk;
        } else if digit_kind != dk {
            return None;
        }
        num = num.saturating_mul(10).saturating_add(dval);
        p += ch.len_utf8();
    }
    if digit_kind == 0 || p >= bytes.len() {
        return None;
    }
    if bytes[p] != b'.' && bytes[p] != b')' {
        return None;
    }
    let text_start = take_one_list_ws(line, p + 1)?;
    Some(ListItemMatch {
        kind: 1,
        leading_end,
        text_start,
        start_number: num.min(u32::MAX as u64) as u32,
        has_start_number: true,
        checked: false,
    })
}

#[inline]
fn indent_column(leading: &str) -> usize {
    let mut col = 0usize;
    for ch in leading.chars() {
        if ch == '\t' {
            col += TAB_STOP - (col % TAB_STOP);
        } else {
            col += 1;
        }
    }
    col
}

/// `FOOTNOTE_DEF_RE`: `^\[\^([\p{L}\p{N}_.:-]+)\]:[ \t]*`
/// Returns `Some((id_end_byte, total_match_len_byte))`.
fn match_footnote_def(pl: &str) -> Option<(usize, usize)> {
    if !pl.starts_with("[^") {
        return None;
    }
    let mut p = 2usize;
    let bytes = pl.as_bytes();
    while p < bytes.len() {
        let ch = pl[p..].chars().next().unwrap();
        if ch == '_' || ch == '.' || ch == ':' || ch == '-' || ch.is_alphabetic() || ch.is_numeric() {
            p += ch.len_utf8();
        } else {
            break;
        }
    }
    if p == 2 || p + 1 >= bytes.len() || bytes[p] != b']' || bytes[p + 1] != b':' {
        return None;
    }
    let id_end = p;
    let mut end = p + 2;
    while end < bytes.len() && (bytes[end] == b' ' || bytes[end] == b'\t') {
        end += 1;
    }
    Some((id_end, end))
}

/// `HEMISTICH_WIKI_RE`: `/\s\\\\\s/` — returns byte index of the leading whitespace char.
fn find_wiki_hemistich_sep(raw: &str) -> Option<usize> {
    let bytes = raw.as_bytes();
    let mut search = 0usize;
    while let Some(rel) = raw[search..].find("\\\\") {
        let idx = search + rel;
        if idx > 0 && idx + 2 < bytes.len() {
            let prev = raw[..idx].chars().next_back().unwrap();
            let next = raw[idx + 2..].chars().next().unwrap();
            if is_js_whitespace(prev) && is_js_whitespace(next) {
                return Some(idx - prev.len_utf8());
            }
        }
        search = idx + 1;
    }
    None
}
