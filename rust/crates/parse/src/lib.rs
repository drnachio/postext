//! postext Enriched-Markdown parser and exact UTF-16 source mapper (#2407).
//!
//! Zero-dependency pure Rust crate compiling cleanly to `wasm32-unknown-unknown`
//! inside `postext-wasm`, producing flat-buffer `ChapterArena` output and exact
//! JS UTF-16 `sourceStart`/`sourceEnd`/`sourceMap` offsets.

pub mod arena;
pub mod attrs;
pub mod blocks;
pub mod code;
pub mod edges;
pub mod inline;
pub mod utf16;

pub use arena::ChapterArena;
pub use blocks::ChapterParser;

#[cfg(test)]
mod tests {
    use super::arena::*;
    use super::*;

    #[test]
    fn headings_point_to_all_values_including_flags_and_short_ids() {
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        for (attr, expected) in [("#d", "d"), ("draft", "draft"), ("author=Doe", "Doe"), ("x=\"李 明\"", "李 明")] {
            let input = format!("## 🦉 {{{attr}}}");
            assert!(parser.parse(&input, OPT_FENCES | OPT_GFM, &mut arena));
            assert_ne!(arena.blocks_u32[1] & BFLAG_HAS_ATTR_SOURCES, 0, "{attr}");
            assert_eq!(arena.attr_count(), 1);
            let start = arena.attrs_u32[4] as usize;
            let end = arena.attrs_u32[5] as usize;
            let units: Vec<_> = input.encode_utf16().collect();
            assert_eq!(String::from_utf16(&units[start..end]).unwrap(), expected);
        }
        assert!(parser.parse("# Title", OPT_FENCES | OPT_GFM, &mut arena));
        assert_eq!(arena.blocks_u32[1] & BFLAG_HAS_ATTR_SOURCES, 0);
    }

    #[test]
    fn parses_arabic_chapter_with_heading_attrs_paragraphs_and_bayt_verse() {
        let md = concat!(
            ":::numbering{format=\"decimal\" startAt=1}\n\n",
            ":::part{number=\"١\" title=\"الجزء الأول\"}\n",
            "من الليلة ١ إلى الليلة ١٢٩\n",
            ":::\n\n",
            "# بسم الله الرحمن الرحيم {style=\"basmala\" toc=\"false\"}\n\n",
            "الحمد لله رب العالمين.\n\n",
            ":::verse{style=\"verse\"}\n",
            "أَشْرَقَتْ فِي الدُّجَى فَلَاحَ النَّهَارُ || وَاسْتَنَارَتْ بِنُورِهَا الْأَشْجَارُ\n",
            "مِنْ سَنَاهَا الشُّمُوسُ تُشْرِقُ لَمَّا || تَتَبَدَّى وَتَنْجَلِي الْأَقْمَارُ\n",
            ":::\n",
        );
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES | OPT_GFM, &mut arena));
        // Blocks: directive(numbering), containerStart(part), paragraph, containerEnd(part), heading, paragraph, verseBayt
        assert_eq!(arena.block_count(), 7);
        assert_eq!(arena.ts_inline_blocks, 0);
        assert_eq!(arena.rust_inline_blocks, 4); // para in part + heading + para + verse
        assert_ne!(arena.contents_flags & CF_HAS_VERSE, 0);
        assert_ne!(arena.contents_flags & CF_HAS_HEADING, 0);

        // Verify verse bayt block has 7 spans: h1, \t, h2, \n, h3, \t, h4
        let vbase = 6 * BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[vbase], BLK_VERSE_BAYT);
        assert_eq!(arena.blocks_u32[vbase + 7], 7);
        assert_eq!(arena.blocks_u32[vbase + 9], 1); // style="verse"
    }

    #[test]
    fn parses_kokoro_compact_ruby_chapter_completely_in_rust() {
        let md = concat!(
            "## 一 {indent=\"5\" id=\"kami-1\"}\n\n",
            "{私|わたくし}はその人を常に先生と呼んでいた。{頭文字|かしらもじ}。\n",
        );
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES | OPT_GFM, &mut arena));
        assert_eq!(arena.block_count(), 2);
        assert_eq!(arena.ts_inline_blocks, 0);
        assert_eq!(arena.rust_inline_blocks, 2);
        // Block 0: heading plain identity
        assert_eq!(arena.blocks_u32[0], BLK_HEADING);
        assert_ne!(arena.blocks_u32[1] & BFLAG_PLAIN_IDENTITY, 0);
        assert_eq!(arena.blocks_u32[11], 2); // level 2
        // Block 1: paragraph with 4 spans (私 mono, はその人を常に先生と呼んでいた。, 頭文字 group, 。)
        let pbase = BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[pbase], BLK_PARAGRAPH);
        assert_eq!(arena.blocks_u32[pbase + 1] & BFLAG_TS_INLINE, 0);
        assert_eq!(arena.blocks_u32[pbase + 7], 4);
    }

    #[test]
    fn parses_lists_display_math_and_directives() {
        let md = concat!(
            ":::toc\n\n",
            "1. First item\n",
            "  - Nested bullet\n",
            "  - [x] Done task\n\n",
            "Intro paragraph\n",
            "$$E = mc^2$$\n",
            "Continuing paragraph.\n",
        );
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES | OPT_GFM, &mut arena));
        assert_ne!(arena.contents_flags & CF_HAS_TOC, 0);
        assert_ne!(arena.contents_flags & CF_HAS_MATH_DISPLAY, 0);
        // toc + 3 list items + intro para + mathDisplay + continuing para = 7
        assert_eq!(arena.block_count(), 7);
        // Continuing paragraph has BFLAG_CONTINUES_PARA
        let cont = 6 * BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[cont], BLK_PARAGRAPH);
        assert_ne!(arena.blocks_u32[cont + 1] & BFLAG_CONTINUES_PARA, 0);
    }

    #[test]
    fn reports_unclosed_containers_and_stray_fences() {
        let md = ":::toc\n:::\n\n:::callout{title=\"Note\"}\nHello\n";
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES, &mut arena));
        // Issues: 1 strayFence (after :::toc) + 1 unclosedContainer (callout)
        assert_eq!(arena.issue_count(), 2);
        assert_eq!(arena.issues_u32[0], ISSUE_STRAY_FENCE);
        assert_eq!(arena.issues_u32[ISSUE_STRIDE], ISSUE_UNCLOSED_CONTAINER);
    }

    #[test]
    fn only_a_matching_composed_fence_interrupts_the_current_paragraph() {
        let md = ":::::page{template=\"one\"}\r\n😀\r\n::::\r\nInside.\r\n:::::\r\nAfter.\r\n:::::\r\nEnd.";
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(!parser.parse(md, OPT_FENCES, &mut arena));
        assert!(parser.parse_extended(md, OPT_FENCES, &mut arena, |lines, i| {
            let raw = lines[i].slice(md);
            (blocks::is_page_fence(raw) || raw == ":::::").then_some(i + 1)
        }));
        let rows = arena.blocks_u32.as_chunks::<BLOCK_STRIDE>().0;
        assert_eq!(
            rows.iter().map(|b| b[0]).collect::<Vec<_>>(),
            [BLK_EXTENSION, BLK_PARAGRAPH, BLK_EXTENSION, BLK_PARAGRAPH]
        );
        assert_eq!(rows[1][3], md.split("\r\n:::::\r\nAfter").next().unwrap().encode_utf16().count() as u32);
        assert_eq!(rows[3][3], md.encode_utf16().count() as u32);
    }

    #[test]
    fn handles_astral_characters_utf16_offsets_exactly() {
        let md = "# 😀 Title\n\n😀 plain text\n";
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES, &mut arena));
        assert_eq!(arena.block_count(), 2);
        // Line 0: "# 😀 Title" => UTF-16 len = 2 + 2 + 6 = 10
        assert_eq!(arena.blocks_u32[2], 0);
        assert_eq!(arena.blocks_u32[3], 10);
        assert_eq!(arena.blocks_u32[4], 2); // content starts after "# "
        assert_eq!(arena.blocks_u32[5], 10);
        // Line 2: "😀 plain text" starts at UTF-16 offset 12 (10 + '\n' + '\n'), len = 13 -> end = 25
        let p = BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[p + 2], 12);
        assert_eq!(arena.blocks_u32[p + 3], 25);
    }

    #[test]
    fn colon_in_prose_stays_plain_while_directive_colon_triggers_ts() {
        let md = "قال: هذا نص عربي.\n\nSee :ref{id=\"fig-1\"} here.\n\nLink http://example.com\n";
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES | OPT_GFM, &mut arena));
        assert_eq!(arena.block_count(), 3);
        // Block 0: Arabic colon followed by space -> PlainIdentity!
        assert_ne!(arena.blocks_u32[1] & BFLAG_PLAIN_IDENTITY, 0);
        // Block 1: `:ref{...}` -> TS inline
        assert_ne!(arena.blocks_u32[BLOCK_STRIDE + 1] & BFLAG_TS_INLINE, 0);
        // Block 2: `:/` -> TS inline
        assert_ne!(arena.blocks_u32[2 * BLOCK_STRIDE + 1] & BFLAG_TS_INLINE, 0);
    }

    #[test]
    fn parses_gfm_thematic_break_footnotes_and_arabic_ordered_lists() {
        let md = concat!(
            "---\n\n",
            "١. البند الأول\n",
            "  - [ ] مهمة\n\n",
            "[^note1]: Footnote body text.\n\n",
            "> Quoted line\n",
        );
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES | OPT_GFM, &mut arena));
        assert_eq!(arena.block_count(), 5);
        // Block 0: GFM thematic break
        assert_eq!(arena.blocks_u32[0], BLK_DIRECTIVE);
        assert_ne!(arena.blocks_u32[1] & BFLAG_GFM_BREAK, 0);
        // Block 1: Arabic-Indic ordered list item (startNumber = 1, depth = 1)
        let l1 = BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[l1], BLK_LIST_ITEM);
        assert_eq!(arena.blocks_u32[l1 + 11], 1);
        // Block 2: nested task list item (depth = 2, unchecked)
        let l2 = 2 * BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[l2], BLK_LIST_ITEM);
        assert_eq!((arena.blocks_u32[l2 + 1] >> BFLAG_LIST_DEPTH_SHIFT) & 0x7, 2);
        assert_eq!(arena.blocks_u32[l2 + 1] & BFLAG_TASK_CHECKED, 0);
        // Block 3: footnoteDef paragraph
        let fn_blk = 3 * BLOCK_STRIDE;
        assert_eq!(arena.blocks_u32[fn_blk], BLK_PARAGRAPH);
        assert_ne!(arena.blocks_u32[fn_blk + 1] & BFLAG_HAS_FN_DEF, 0);
        assert_ne!(arena.contents_flags & CF_HAS_FOOTNOTE_DEF, 0);
        // Block 4: blockquote
        assert_eq!(arena.blocks_u32[4 * BLOCK_STRIDE], BLK_BLOCKQUOTE);
    }

    #[test]
    fn parses_multiline_math_display_and_unclosed_math_issue() {
        let md = "$$\na + b\n$$\n\n$$\nx = 1";
        let mut parser = ChapterParser::new();
        let mut arena = ChapterArena::new();
        assert!(parser.parse(md, OPT_FENCES, &mut arena));
        assert_eq!(arena.block_count(), 2);
        assert_eq!(arena.issue_count(), 1);
        assert_eq!(arena.issues_u32[0], ISSUE_UNCLOSED_MATH_BLOCK);
    }
}
