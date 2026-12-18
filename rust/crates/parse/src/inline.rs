//! Fast single-pass inline analyzer & compact-ruby parser (#2407).
//!
//! Tier 1: O(N) single-pass plain-text check (`is_plain_inline_slice`) matching
//!         `isPlainInlineRun` in `verse.ts` — emits zero spans/sourceMap copies.
//! Tier 2: Single-pass compact ruby (`{base|reading}` / `{base|r1|r2}`) parser
//!         with exact UTF-16 `sourceMap` and mono/group ruby classification
//!         matching `annotations/scan.ts` + `annotations/apply.ts`.
//! Tier 3: Any richer inline syntax (math `$...$`, `:ref`, `:chip`, links,
//!         emphasis, escapes, footnotes, etc.) cleanly signals `NeedsTs` for
//!         that individual block so JS runs the exact TS inline pipeline.

use crate::arena::{CF_HAS_BACKTICK, CF_HAS_QUOTES, ChapterArena, SFLAG_RUBY, SFLAG_RUBY_GROUP, SFLAG_RUBY_RT_IN_POOL};
use crate::edges::{is_js_whitespace, is_ruby_base_char, is_simple_standalone_grapheme};
use crate::utf16::utf16_len;

/// Result of classifying/parsing a single inline slice `[src_u16_start, src_u16_end)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InlineOutcome {
    /// Pure plain text identical to `markdown.slice(src_u16_start, src_u16_end)`
    /// with 1-to-1 identity `sourceMap`. No spans or `smap` entries written.
    PlainIdentity,
    /// Fully parsed in Rust (e.g. compact ruby `{base|reading}`): spans were
    /// appended to `arena.spans_u32` and UTF-16 source offsets to `arena.smap_u32`.
    ParsedSpans { span_start: u32, span_count: u32, smap_start: u32 },
    /// Contains inline constructs handled by TS (`$`, `*`, `_`, `[`, `:name[`, etc.).
    NeedsTs,
}

/// Scans `slice` for plain-text eligibility (exact match to `isPlainInlineRun`
/// in `verse.ts`), also tracking whether `{` (candidate compact ruby), quotes,
/// or backticks appear.
///
/// Returns `(can_be_plain, has_brace, has_quotes, has_backtick)`.
/// When `can_be_plain` is true and `has_brace` is false, the slice is guaranteed
/// to be a `PlainIdentity` run.
/// When `can_be_plain` is true and `has_brace` is true, the slice contains NO
/// inline triggers other than `{`, making it eligible for the fast compact-ruby pass!
#[inline]
fn scan_inline_triggers(slice: &str, plus_underline: bool) -> (bool, bool, bool, bool) {
    let bytes = slice.as_bytes();
    let len = bytes.len();
    if len == 0 {
        return (false, false, false, false);
    }

    let mut prev_space = false;
    let mut has_brace = false;
    let mut has_quotes = false;
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        if b <= 0x20 {
            if b == 0x20 {
                if i == 0 || i == len - 1 || prev_space {
                    return (false, false, has_quotes, false);
                }
                prev_space = true;
            } else if matches!(b, 0x09 | 0x0A | 0x0C | 0x0D) {
                return (false, false, has_quotes, false);
            } else {
                prev_space = false;
            }
            i += 1;
            continue;
        }
        prev_space = false;

        if b < 0x80 {
            match b {
                b'"' | b'\'' => has_quotes = true,
                b'`' => {
                    return (false, false, has_quotes, true);
                }
                b'{' => has_brace = true,
                b'$' | b'*' | b'<' | b'@' | b'[' | b'\\' | b'^' | b'_' | b'~' => {
                    return (false, false, has_quotes, false);
                }
                b'+' if plus_underline => {
                    return (false, false, has_quotes, false);
                }
                b':' => {
                    if i + 1 < len {
                        let nx = bytes[i + 1];
                        if nx.is_ascii_alphabetic() || nx == b':' || nx == b'/' {
                            return (false, false, has_quotes, false);
                        }
                    }
                }
                b']' if i + 1 < len && bytes[i + 1] == b'(' => {
                    return (false, false, has_quotes, false);
                }
                _ => {}
            }
            i += 1;
        } else {
            // Fast check for special Unicode triggers:
            // - U+2063 (E2 81 A3), U+2064 (E2 81 A4)
            // - U+E100..=U+E27F (EE 84 80 ..= EE 89 BF)
            // - U+FFFC (EF BF BC)
            // All Arabic (D8..DB) and standard CJK Han (E4..E9) skip this immediately!
            if b == 0xE2 && i + 2 < len && bytes[i + 1] == 0x81 && (bytes[i + 2] == 0xA3 || bytes[i + 2] == 0xA4) {
                return (false, false, has_quotes, false);
            }
            if b == 0xEE && i + 2 < len && (0x84..=0x89).contains(&bytes[i + 1]) {
                return (false, false, has_quotes, false);
            }
            if b == 0xEF && i + 2 < len && bytes[i + 1] == 0xBF && bytes[i + 2] == 0xBC {
                return (false, false, has_quotes, false);
            }
            i += 1;
        }
    }

    (true, has_brace, has_quotes, false)
}

/// Scans an arbitrary text slice (even when delegated to TS inline) for
/// `contentsFlags` signals (`has_backtick`, `has_quotes`).
#[inline]
pub fn scan_text_flags(slice: &str, contents_flags: &mut u32) {
    let mut need_bt = (*contents_flags & CF_HAS_BACKTICK) == 0;
    let mut need_q = (*contents_flags & CF_HAS_QUOTES) == 0;
    if !need_bt && !need_q {
        return;
    }
    for &b in slice.as_bytes() {
        if need_bt && b == b'`' {
            *contents_flags |= CF_HAS_BACKTICK;
            need_bt = false;
            if !need_q {
                return;
            }
        } else if need_q && (b == b'"' || b == b'\'') {
            *contents_flags |= CF_HAS_QUOTES;
            need_q = false;
            if !need_bt {
                return;
            }
        }
    }
}

/// Parses a single-line inline slice (whose exact source range in `markdown` is
/// `[u16_start, u16_start + utf16_len(slice))`) using Tier 1 (plain identity)
/// or Tier 2 (compact ruby `{base|reading}`).
pub fn parse_inline_slice(
    arena: &mut ChapterArena,
    slice: &str,
    u16_start: u32,
    plus_underline: bool,
) -> InlineOutcome {
    let (can_be_plain, has_brace, has_quotes, has_backtick) = scan_inline_triggers(slice, plus_underline);
    if has_quotes {
        arena.contents_flags |= CF_HAS_QUOTES;
    }
    if has_backtick {
        arena.contents_flags |= CF_HAS_BACKTICK;
    }
    if !can_be_plain {
        // Complete scan for quotes/backtick since scan_inline_triggers may have exited early.
        scan_text_flags(slice, &mut arena.contents_flags);
        return InlineOutcome::NeedsTs;
    }
    if !has_brace {
        return InlineOutcome::PlainIdentity;
    }

    // Tier 2: compact ruby fast path (`{base|reading}` / `{base|r1|r2}`).
    // Remember rollback checkpoints in case any `{` is non-ruby or complex.
    let saved_spans = arena.spans_u32.len();
    let saved_smap = arena.smap_u32.len();
    let saved_strings = arena.strings_u8.len();
    let span_start = arena.span_count();
    let smap_start = arena.smap_u32.len() as u32;

    if parse_compact_ruby_only(arena, slice, u16_start) {
        let span_count = arena.span_count() - span_start;
        if span_count > 0 {
            return InlineOutcome::ParsedSpans { span_start, span_count, smap_start };
        }
    }

    // Roll back any partial writes and delegate this block to TS inline.
    arena.spans_u32.truncate(saved_spans);
    arena.smap_u32.truncate(saved_smap);
    arena.strings_u8.truncate(saved_strings);
    InlineOutcome::NeedsTs
}

/// Parses a slice that contains ONLY plain text + compact ruby `{base|reading}`
/// groups (already guaranteed to contain no other inline trigger characters and
/// no collapsible whitespace issues outside braces).
///
/// Returns `true` if every `{` was cleanly parsed into spans + `sourceMap`;
/// returns `false` on any ambiguous/edge case so the caller rolls back to TS.
fn parse_compact_ruby_only(arena: &mut ChapterArena, slice: &str, u16_start: u32) -> bool {
    let bytes = slice.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;
    let mut cur_u16 = u16_start;
    let mut ruby_id = 0u32;

    while pos < len {
        // Find next `{`
        let next_brace = bytes[pos..].iter().position(|&b| b == b'{').map(|rel| pos + rel);
        let seg_end = next_brace.unwrap_or(len);

        if seg_end > pos {
            let seg = &slice[pos..seg_end];
            // Check for edge space right next to ruby brace that could collide with
            // a leading/trailing space inside a ruby base.
            let seg_u16_len = utf16_len(seg.as_bytes());
            arena.push_span(0, cur_u16, cur_u16 + seg_u16_len, 0, 0, 0);
            arena.smap_u32.reserve(seg_u16_len as usize);
            for k in 0..seg_u16_len {
                arena.smap_u32.push(cur_u16 + k);
            }
            cur_u16 += seg_u16_len;
        }

        let Some(open) = next_brace else {
            break;
        };

        // Parse compact ruby `{base|reading...}` starting at `open`.
        // Note: `slice` has no `\` and no `\n` (guaranteed by scan_inline_triggers).
        let mut bar = None;
        let mut close = None;
        for (idx, &b) in bytes.iter().enumerate().skip(open + 1) {
            if b == b'{' {
                return false;
            }
            if b == b'|' && bar.is_none() {
                bar = Some(idx);
            } else if b == b'}' {
                close = Some(idx);
                break;
            }
        }
        let (Some(bar_idx), Some(close_idx)) = (bar, close) else {
            return false;
        };
        if bar_idx <= open + 1 || close_idx <= bar_idx + 1 {
            return false;
        }

        let base = &slice[open + 1..bar_idx];
        let reading_raw = &slice[bar_idx + 1..close_idx];

        // Reject whitespace edge cases inside `base` (leading/trailing space or
        // double space across ruby boundary) — rare, delegate cleanly to TS.
        if base.starts_with(' ') || base.ends_with(' ') || base.contains("  ") {
            return false;
        }
        // Reject if any char in `base` isn't a simple standalone BMP grapheme
        // or if `base` contains no ruby base char (Han/Kana/Bopomofo/々/〇).
        let mut has_ruby_char = false;
        let mut base_char_count = 0usize;
        for ch in base.chars() {
            if !is_simple_standalone_grapheme(ch) {
                return false;
            }
            if is_ruby_base_char(ch) {
                has_ruby_char = true;
            }
            base_char_count += 1;
        }
        if !has_ruby_char || base_char_count == 0 {
            return false;
        }

        let base_u16_start = cur_u16 + 1; // skip '{'
        let base_u16_len = base_char_count as u32; // all chars are BMP standalone graphemes => 1 UTF-16 unit each!
        let reading_u16_start = base_u16_start + base_u16_len + 1; // skip '|'
        let reading_u16_len = utf16_len(reading_raw.as_bytes());
        let after_close_u16 = reading_u16_start + reading_u16_len + 1; // skip '}'

        ruby_id += 1;

        // Classify mono vs group ruby (exact match to `monoReadings` / `groupReading` in `apply.ts`).
        let has_pipe = reading_raw.as_bytes().contains(&b'|');
        let mut mono_ranges: small_ranges::SmallRanges = small_ranges::SmallRanges::new();
        let is_mono = if has_pipe {
            let mut ok = true;
            let mut seg_start = 0usize;
            for (idx, &b) in reading_raw.as_bytes().iter().enumerate() {
                if b == b'|' {
                    let (ts, te) = trim_js_sub(reading_raw, seg_start, idx);
                    if ts == te {
                        ok = false;
                        break;
                    }
                    if !mono_ranges.push((ts, te)) {
                        return false;
                    }
                    seg_start = idx + 1;
                }
            }
            if ok {
                let (ts, te) = trim_js_sub(reading_raw, seg_start, reading_raw.len());
                if ts == te || !mono_ranges.push((ts, te)) {
                    ok = false;
                }
            }
            ok && mono_ranges.len() == base_char_count
        } else {
            // Single reading without `|`: split on whitespace (exact match to `entry.readings[0].split(/\s+/)`)
            let (ts, te) = trim_js_sub(reading_raw, 0, reading_raw.len());
            if ts == te {
                false
            } else {
                let trimmed = &reading_raw[ts..te];
                let mut ok = true;
                let mut p = 0usize;
                while p < trimmed.len() {
                    // Skip whitespace
                    while p < trimmed.len() {
                        let ch = trimmed[p..].chars().next().unwrap();
                        if is_js_whitespace(ch) {
                            p += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let wstart = p;
                    while p < trimmed.len() {
                        let ch = trimmed[p..].chars().next().unwrap();
                        if is_js_whitespace(ch) {
                            break;
                        }
                        p += ch.len_utf8();
                    }
                    if p > wstart && !mono_ranges.push((ts + wstart, ts + p)) {
                        ok = false;
                        break;
                    }
                }
                ok && mono_ranges.len() == base_char_count
            }
        };

        if is_mono {
            for k in 0..base_char_count {
                let (rs, re) = mono_ranges.get(k);
                let rt_u16_s = reading_u16_start + utf16_len(&reading_raw.as_bytes()[..rs]);
                let rt_u16_e = rt_u16_s + utf16_len(&reading_raw.as_bytes()[rs..re]);
                let ch_u16 = base_u16_start + k as u32;
                arena.push_span(SFLAG_RUBY, ch_u16, ch_u16 + 1, rt_u16_s, rt_u16_e, ruby_id);
                arena.smap_u32.push(ch_u16);
            }
        } else {
            // Group ruby: `groupReading` = raw.replace(/\|/g, ' ').replace(/\s+/g, ' ').trim()
            let (ts, te) = trim_js_sub(reading_raw, 0, reading_raw.len());
            if ts == te {
                // Empty reading after trim: emit plain base span without ruby
                arena.push_span(0, base_u16_start, base_u16_start + base_u16_len, 0, 0, 0);
            } else {
                let trimmed = &reading_raw[ts..te];
                let needs_collapse = has_pipe
                    || trimmed.as_bytes().windows(2).any(|w| w[0] == b' ' && w[1] == b' ')
                    || trimmed.chars().any(|c| is_js_whitespace(c) && c != ' ');
                if !needs_collapse {
                    let rt_u16_s = reading_u16_start + utf16_len(&reading_raw.as_bytes()[..ts]);
                    let rt_u16_e = rt_u16_s + utf16_len(trimmed.as_bytes());
                    arena.push_span(
                        SFLAG_RUBY | SFLAG_RUBY_GROUP,
                        base_u16_start,
                        base_u16_start + base_u16_len,
                        rt_u16_s,
                        rt_u16_e,
                        ruby_id,
                    );
                } else {
                    let mut collapsed = String::with_capacity(trimmed.len());
                    let mut in_sp = true;
                    for ch in trimmed.chars() {
                        if ch == '|' || is_js_whitespace(ch) {
                            if !in_sp {
                                collapsed.push(' ');
                                in_sp = true;
                            }
                        } else {
                            collapsed.push(ch);
                            in_sp = false;
                        }
                    }
                    if collapsed.ends_with(' ') {
                        collapsed.pop();
                    }
                    if collapsed.is_empty() {
                        arena.push_span(0, base_u16_start, base_u16_start + base_u16_len, 0, 0, 0);
                    } else {
                        let (off, plen) = arena.push_pool_str(&collapsed);
                        arena.push_span(
                            SFLAG_RUBY | SFLAG_RUBY_GROUP | SFLAG_RUBY_RT_IN_POOL,
                            base_u16_start,
                            base_u16_start + base_u16_len,
                            off,
                            plen,
                            ruby_id,
                        );
                    }
                }
            }
            arena.smap_u32.reserve(base_u16_len as usize);
            for k in 0..base_u16_len {
                arena.smap_u32.push(base_u16_start + k);
            }
        }

        cur_u16 = after_close_u16;
        pos = close_idx + 1;
    }

    true
}

#[inline]
fn trim_js_sub(s: &str, start: usize, end: usize) -> (usize, usize) {
    let sub = &s[start..end];
    let (a, b) = crate::edges::trim_js_bounds(sub);
    (start + a, start + b)
}

/// Tiny stack-allocated list of up to 16 `(usize, usize)` ranges to avoid heap
/// allocation on every ruby annotation.
mod small_ranges {
    pub struct SmallRanges {
        buf: [(usize, usize); 16],
        len: usize,
    }
    impl SmallRanges {
        #[inline]
        pub fn new() -> Self {
            Self { buf: [(0, 0); 16], len: 0 }
        }
        #[inline]
        pub fn push(&mut self, item: (usize, usize)) -> bool {
            if self.len >= self.buf.len() {
                return false;
            }
            self.buf[self.len] = item;
            self.len += 1;
            true
        }
        #[inline]
        pub fn len(&self) -> usize {
            self.len
        }
        #[inline]
        pub fn get(&self, idx: usize) -> (usize, usize) {
            self.buf[idx]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::arena::SPAN_STRIDE;

    #[test]
    fn plain_ascii_arabic_cjk_fast_path() {
        let mut arena = ChapterArena::new();
        assert_eq!(parse_inline_slice(&mut arena, "Hello world.", 0, false), InlineOutcome::PlainIdentity);
        assert_eq!(
            parse_inline_slice(&mut arena, "الحمد لله رب العالمين، والصلاة والسلام.", 10, false),
            InlineOutcome::PlainIdentity
        );
        assert_eq!(
            parse_inline_slice(&mut arena, "《紅樓夢》小說本名《石頭記》。", 20, false),
            InlineOutcome::PlainIdentity
        );
        assert_eq!(parse_inline_slice(&mut arena, "Hello *world*", 0, false), InlineOutcome::NeedsTs);
        assert_eq!(parse_inline_slice(&mut arena, "two  spaces", 0, false), InlineOutcome::NeedsTs);
    }

    #[test]
    fn dollar_in_image_alt_text_goes_to_ts() {
        // #2430: TS reads an image's `$` as text (`mathFreeRanges`); Rust
        // must hand every such run over, never read it as plain or math.
        let mut arena = ChapterArena::new();
        for line in [
            "![Costs at $85/hr rework.](fig.svg)",
            "See ![from $5 to $10](fig.svg) here.",
            "A [list](https://x.org/$5) link.",
        ] {
            assert_eq!(parse_inline_slice(&mut arena, line, 0, false), InlineOutcome::NeedsTs);
        }
    }

    #[test]
    fn compact_ruby_mono_and_group_and_source_map() {
        let mut arena = ChapterArena::new();
        let line = "{私|わたくし}は{頭文字|かしらもじ}と{東京|とう|きょう}。";
        let out = parse_inline_slice(&mut arena, line, 100, false);
        let InlineOutcome::ParsedSpans { span_start, span_count, smap_start } = out else {
            panic!("expected ParsedSpans, got {out:?}");
        };
        assert_eq!(span_start, 0);
        // Spans: 私(mono id=1), は(plain), 頭文字(group id=2), と(plain), 東(mono id=3), 京(mono id=3), 。(plain)
        assert_eq!(span_count, 7);
        assert_eq!(smap_start, 0);
        // Check span 0 (私): mono ruby (SFLAG_RUBY, NOT group), id=1
        assert_eq!(arena.spans_u32[0], SFLAG_RUBY);
        assert_eq!(arena.spans_u32[1], 101); // '{' is at 100, '私' at 101
        assert_eq!(arena.spans_u32[2], 102);
        assert_eq!(arena.spans_u32[5], 1);
        // Check span 2 (頭文字): group ruby (SFLAG_RUBY | SFLAG_RUBY_GROUP), id=2
        let s2 = 2 * SPAN_STRIDE;
        assert_eq!(arena.spans_u32[s2], SFLAG_RUBY | SFLAG_RUBY_GROUP);
        assert_eq!(arena.spans_u32[s2 + 5], 2);
        // Check span 4 & 5 (東, 京): mono ruby sharing id=3
        let s4 = 4 * SPAN_STRIDE;
        let s5 = 5 * SPAN_STRIDE;
        assert_eq!(arena.spans_u32[s4], SFLAG_RUBY);
        assert_eq!(arena.spans_u32[s4 + 5], 3);
        assert_eq!(arena.spans_u32[s5], SFLAG_RUBY);
        assert_eq!(arena.spans_u32[s5 + 5], 3);
        // Total plain chars: 私(1) + は(1) + 頭文字(3) + と(1) + 東(1) + 京(1) + 。(1) = 9
        assert_eq!(arena.smap_u32.len(), 9);
        assert_eq!(arena.smap_u32[0], 101); // 私
        assert_eq!(arena.smap_u32[1], 108); // は (after '{私|わたくし}' len=8)
    }
}
