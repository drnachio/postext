//! Enriched-Markdown chapter parser (`prs_*`) over [`NativeEngine`].

use postext_parse::arena::META_LEN;

use crate::engine::NativeEngine;

impl NativeEngine {
    pub fn prs_stage_utf8(&mut self, byte_len: usize) -> u32 {
        self.parse.utf8_in.ensure(&mut self.heap, byte_len)
    }

    pub fn prs_code_tokens(&mut self, name_len: usize, byte_len: usize) -> u32 {
        let bytes = self.parse.utf8_in.as_slice::<u8>(&self.heap);
        let Some(words) = self.parse.tokens.classify(bytes, name_len, byte_len) else {
            return 0;
        };
        self.parse.token_words.write_slice(&mut self.heap, words)
    }

    pub fn prs_parse_chapter(&mut self, byte_len: usize, options_flags: u32) -> u32 {
        let ok = {
            let bytes = self.parse.utf8_in.as_slice::<u8>(&self.heap);
            let len = byte_len.min(bytes.len());
            let Ok(src) = std::str::from_utf8(&bytes[..len]) else {
                return 0;
            };
            self.parse.parser.parse(src, options_flags, &mut self.parse.arena)
        };
        if !ok {
            return 0;
        }
        let arena = &self.parse.arena;
        let blocks_off = self.parse.blocks.write_slice(&mut self.heap, &arena.blocks_u32);
        let spans_off = self.parse.spans.write_slice(&mut self.heap, &arena.spans_u32);
        let attrs_off = self.parse.attrs.write_slice(&mut self.heap, &arena.attrs_u32);
        let smap_off = self.parse.smap.write_slice(&mut self.heap, &arena.smap_u32);
        let issues_off = self.parse.issues.write_slice(&mut self.heap, &arena.issues_u32);
        let strings_off = self.parse.strings.write_slice(&mut self.heap, &arena.strings_u8);
        let meta: [u32; META_LEN] = [
            blocks_off,
            arena.block_count(),
            spans_off,
            arena.span_count(),
            attrs_off,
            arena.attr_count(),
            smap_off,
            arena.smap_u32.len() as u32,
            issues_off,
            arena.issue_count(),
            strings_off,
            arena.strings_u8.len() as u32,
            arena.contents_flags,
            arena.rust_inline_blocks,
            arena.ts_inline_blocks,
            0,
        ];
        self.heap.write_at(self.parse.meta_off, &meta);
        1
    }

    pub fn prs_out_blocks_ptr(&self) -> u32 {
        self.parse.blocks.offset
    }

    pub fn prs_out_spans_ptr(&self) -> u32 {
        self.parse.spans.offset
    }

    pub fn prs_out_meta_ptr(&self) -> u32 {
        self.parse.meta_off
    }
}
