//! Exact port of `packages/postext/src/parse/attrs.ts`:
//! directive/container/heading attribute scanning (`scanDirectiveAttrs`,
//! `parseAttrBlobStrict`, `headingAttrTokens`).

use crate::edges::{is_heading_cjk_glue_char, is_js_whitespace};
use crate::utf16::utf16_len;

/// One parsed attribute token inside an attribute blob `{...}`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AttrToken {
    /// Byte range of key in `blob` (empty when `is_id_shorthand == true`, where key is `"id"`).
    pub key_start: usize,
    pub key_end: usize,
    /// Byte range of value in `blob` (inside quotes if `quoted == true`).
    pub val_start: usize,
    pub val_end: usize,
    /// UTF-16 offset of the token start within `blob`.
    pub start_u16: u32,
    /// UTF-16 offset of the token end within `blob`.
    pub end_u16: u32,
    /// UTF-16 offset of the value text start within `blob` (inside quotes), if any.
    pub val_start_u16: u32,
    /// UTF-16 offset of the value text end within `blob` (inside quotes), if any.
    pub val_end_u16: u32,
    pub has_value: bool,
    pub quoted: bool,
    pub flag: bool,
    pub is_id_shorthand: bool,
    pub invalid_key: bool,
}

#[inline]
fn is_ascii_key_start(b: u8) -> bool {
    b.is_ascii_alphabetic() || b == b'_'
}

#[inline]
fn is_ascii_key_cont(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_' || b == b'-'
}

#[inline]
fn is_id_start(c: char) -> bool {
    c == '_' || c.is_alphabetic() || c.is_numeric()
}

#[inline]
fn is_id_cont(c: char) -> bool {
    c == '_' || c == '.' || c == ':' || c == '-' || c.is_alphabetic() || c.is_numeric()
}

#[inline]
fn is_any_key_start(c: char) -> bool {
    c == '_' || c.is_alphabetic()
}

#[inline]
fn is_any_key_cont(c: char) -> bool {
    c == '_' || c == '-' || c.is_alphabetic() || c.is_numeric()
}

/// Parses a value starting at `pos` inside `blob`.
/// Returns `(val_start, val_end, next_pos, quoted)` if a value starts at `pos`.
fn parse_value(blob: &str, pos: usize) -> Option<(usize, usize, usize, bool)> {
    let rest = &blob[pos..];
    let first = rest.chars().next()?;
    let close = match first {
        '"' => Some('"'),
        '\'' => Some('\''),
        '\u{201C}' => Some('\u{201D}'),
        '\u{300C}' => Some('\u{300D}'),
        _ => None,
    };
    if let Some(close_ch) = close {
        let open_len = first.len_utf8();
        let after_open = pos + open_len;
        if let Some(rel) = blob[after_open..].find(close_ch) {
            let val_end = after_open + rel;
            let next_pos = val_end + close_ch.len_utf8();
            return Some((after_open, val_end, next_pos, true));
        }
        // Unclosed quote falls through to bare value (`[^\s]+`) just like JS regex!
    }
    if is_js_whitespace(first) {
        return None;
    }
    let end = rest.char_indices().find(|&(_, c)| is_js_whitespace(c)).map_or(blob.len(), |(i, _)| pos + i);
    if end == pos { None } else { Some((pos, end, end, false)) }
}

/// Tries to parse `= value` (with optional whitespace around `=` or `＝`) starting at `after_key`.
/// Returns `(val_start, val_end, end_pos, quoted)`.
fn parse_equals_value(blob: &str, after_key: usize) -> Option<(usize, usize, usize, bool)> {
    let mut p = after_key;
    while p < blob.len() {
        let ch = blob[p..].chars().next()?;
        if is_js_whitespace(ch) {
            p += ch.len_utf8();
        } else {
            break;
        }
    }
    let eq = blob[p..].chars().next()?;
    if eq != '=' && eq != '\u{FF1D}' {
        return None;
    }
    p += eq.len_utf8();
    while p < blob.len() {
        let ch = blob[p..].chars().next()?;
        if is_js_whitespace(ch) {
            p += ch.len_utf8();
        } else {
            break;
        }
    }
    parse_value(blob, p)
}

/// Helper to convert byte position in `blob` to UTF-16 offset in `blob`.
#[inline]
fn blob_u16(blob: &str, byte_pos: usize, is_ascii: bool) -> u32 {
    if is_ascii { byte_pos as u32 } else { utf16_len(&blob.as_bytes()[..byte_pos]) }
}

/// Lenient attribute scanner matching `scanDirectiveAttrs(raw)` in `attrs.ts`.
pub fn scan_directive_attrs(blob: &str, out: &mut Vec<AttrToken>) {
    out.clear();
    if blob.is_empty() {
        return;
    }
    let bytes = blob.as_bytes();
    let is_ascii = bytes.iter().all(|&b| b < 0x80);
    let len = bytes.len();
    let mut i = 0usize;

    while i < len {
        let b = bytes[i];
        // `#id` shorthand: only at start of blob or immediately after whitespace.
        if b == b'#' {
            let preceded_by_ws = i == 0 || blob[..i].chars().next_back().is_some_and(is_js_whitespace);
            if preceded_by_ws {
                let mut p = i + 1;
                if let Some(first) = blob[p..].chars().next()
                    && is_id_start(first)
                {
                    p += first.len_utf8();
                    while p < len {
                        let ch = blob[p..].chars().next().unwrap();
                        if is_id_cont(ch) {
                            p += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    let start_u16 = blob_u16(blob, i, is_ascii);
                    let end_u16 = blob_u16(blob, p, is_ascii);
                    out.push(AttrToken {
                        key_start: 0,
                        key_end: 0,
                        val_start: i + 1,
                        val_end: p,
                        start_u16,
                        end_u16,
                        val_start_u16: start_u16 + 1,
                        val_end_u16: end_u16,
                        has_value: true,
                        quoted: false,
                        flag: false,
                        is_id_shorthand: true,
                        invalid_key: false,
                    });
                    i = p;
                    continue;
                }
            }
            i += 1;
            continue;
        }

        // ASCII key token
        if is_ascii_key_start(b) {
            let key_start = i;
            let mut p = i + 1;
            while p < len && is_ascii_key_cont(bytes[p]) {
                p += 1;
            }
            let key_end = p;
            if let Some((val_start, val_end, end_pos, quoted)) = parse_equals_value(blob, key_end) {
                let start_u16 = blob_u16(blob, key_start, is_ascii);
                let end_u16 = blob_u16(blob, end_pos, is_ascii);
                let val_start_u16 = blob_u16(blob, val_start, is_ascii);
                let val_end_u16 = blob_u16(blob, val_end, is_ascii);
                out.push(AttrToken {
                    key_start,
                    key_end,
                    val_start,
                    val_end,
                    start_u16,
                    end_u16,
                    val_start_u16,
                    val_end_u16,
                    has_value: true,
                    quoted,
                    flag: false,
                    is_id_shorthand: false,
                    invalid_key: false,
                });
                i = end_pos;
            } else {
                let start_u16 = blob_u16(blob, key_start, is_ascii);
                let end_u16 = blob_u16(blob, key_end, is_ascii);
                out.push(AttrToken {
                    key_start,
                    key_end,
                    val_start: key_end,
                    val_end: key_end,
                    start_u16,
                    end_u16,
                    val_start_u16: start_u16,
                    val_end_u16: end_u16,
                    has_value: false,
                    quoted: false,
                    flag: true,
                    is_id_shorthand: false,
                    invalid_key: false,
                });
                i = key_end;
            }
            continue;
        }

        // Advance past non-matching char
        let ch = blob[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
}

/// Strict attribute blob parser matching `parseAttrBlobStrict(raw)` in `attrs.ts`.
/// Returns `true` if the entire blob parsed cleanly (tokens written into `out`),
/// or `false` if any syntax was not a valid token.
pub fn parse_attr_blob_strict(blob: &str, out: &mut Vec<AttrToken>) -> bool {
    out.clear();
    let bytes = blob.as_bytes();
    let is_ascii = bytes.iter().all(|&b| b < 0x80);
    let len = bytes.len();
    let mut at = 0usize;

    let skip_ws = |p: &mut usize| {
        while *p < len {
            let ch = blob[*p..].chars().next().unwrap();
            if is_js_whitespace(ch) {
                *p += ch.len_utf8();
            } else {
                break;
            }
        }
    };

    skip_ws(&mut at);
    while at < len {
        let tok: AttrToken;
        if bytes[at] == b'#' {
            let mut p = at + 1;
            let Some(first) = blob[p..].chars().next() else {
                out.clear();
                return false;
            };
            if !is_id_start(first) {
                out.clear();
                return false;
            }
            p += first.len_utf8();
            while p < len {
                let ch = blob[p..].chars().next().unwrap();
                if is_id_cont(ch) {
                    p += ch.len_utf8();
                } else {
                    break;
                }
            }
            let start_u16 = blob_u16(blob, at, is_ascii);
            let end_u16 = blob_u16(blob, p, is_ascii);
            tok = AttrToken {
                key_start: 0,
                key_end: 0,
                val_start: at + 1,
                val_end: p,
                start_u16,
                end_u16,
                val_start_u16: start_u16 + 1,
                val_end_u16: end_u16,
                has_value: true,
                quoted: false,
                flag: false,
                is_id_shorthand: true,
                invalid_key: false,
            };
            at = p;
        } else {
            // Check foreign key (`ANY_KEY = VALUE` with non-ASCII key) first, matching attrs.ts lines 133-141.
            let mut foreign_matched = None;
            if let Some(first) = blob[at..].chars().next()
                && is_any_key_start(first)
            {
                let mut kp = at + first.len_utf8();
                let mut has_non_ascii = !first.is_ascii();
                while kp < len {
                    let ch = blob[kp..].chars().next().unwrap();
                    if is_any_key_cont(ch) {
                        if !ch.is_ascii() {
                            has_non_ascii = true;
                        }
                        kp += ch.len_utf8();
                    } else {
                        break;
                    }
                }
                if has_non_ascii && let Some(eq) = parse_equals_value(blob, kp) {
                    foreign_matched = Some((kp, eq));
                }
            }

            if let Some((key_end, (val_start, val_end, end_pos, quoted))) = foreign_matched {
                let start_u16 = blob_u16(blob, at, is_ascii);
                let end_u16 = blob_u16(blob, end_pos, is_ascii);
                let val_start_u16 = blob_u16(blob, val_start, is_ascii);
                let val_end_u16 = blob_u16(blob, val_end, is_ascii);
                tok = AttrToken {
                    key_start: at,
                    key_end,
                    val_start,
                    val_end,
                    start_u16,
                    end_u16,
                    val_start_u16,
                    val_end_u16,
                    has_value: true,
                    quoted,
                    flag: false,
                    is_id_shorthand: false,
                    invalid_key: true,
                };
                at = end_pos;
            } else if is_ascii_key_start(bytes[at]) {
                let key_start = at;
                let mut kp = at + 1;
                while kp < len && is_ascii_key_cont(bytes[kp]) {
                    kp += 1;
                }
                if let Some((val_start, val_end, end_pos, quoted)) = parse_equals_value(blob, kp) {
                    let start_u16 = blob_u16(blob, key_start, is_ascii);
                    let end_u16 = blob_u16(blob, end_pos, is_ascii);
                    let val_start_u16 = blob_u16(blob, val_start, is_ascii);
                    let val_end_u16 = blob_u16(blob, val_end, is_ascii);
                    tok = AttrToken {
                        key_start,
                        key_end: kp,
                        val_start,
                        val_end,
                        start_u16,
                        end_u16,
                        val_start_u16,
                        val_end_u16,
                        has_value: true,
                        quoted,
                        flag: false,
                        is_id_shorthand: false,
                        invalid_key: false,
                    };
                    at = end_pos;
                } else {
                    let start_u16 = blob_u16(blob, key_start, is_ascii);
                    let end_u16 = blob_u16(blob, kp, is_ascii);
                    tok = AttrToken {
                        key_start,
                        key_end: kp,
                        val_start: kp,
                        val_end: kp,
                        start_u16,
                        end_u16,
                        val_start_u16: start_u16,
                        val_end_u16: end_u16,
                        has_value: false,
                        quoted: false,
                        flag: true,
                        is_id_shorthand: false,
                        invalid_key: false,
                    };
                    at = kp;
                }
            } else {
                out.clear();
                return false;
            }
        }

        let before = at;
        skip_ws(&mut at);
        if at < len && at == before && !tok.quoted {
            out.clear();
            return false;
        }
        out.push(tok);
    }

    true
}

/// Matches `HEADING_ATTRS_RE` + `headingAttrTokens` on a heading's raw content.
/// If valid trailing attributes are present, returns
/// `Some((title_end_byte, blob_start_byte, blob_end_byte))` with parsed tokens
/// in `tokens_out`.
pub fn match_heading_attrs(raw_content: &str, tokens_out: &mut Vec<AttrToken>) -> Option<(usize, usize, usize)> {
    // Trim trailing JS whitespace to check for closing `}`
    let mut end = raw_content.len();
    while end > 0 {
        let ch = raw_content[..end].chars().next_back().unwrap();
        if is_js_whitespace(ch) {
            end -= ch.len_utf8();
        } else {
            break;
        }
    }
    if end == 0 || raw_content.as_bytes()[end - 1] != b'}' {
        return None;
    }
    let close_brace = end - 1;
    // Scan backwards for opening `{` without encountering another `{` or `}`
    let mut open_brace = None;
    for (idx, b) in raw_content.as_bytes()[..close_brace].iter().enumerate().rev() {
        if *b == b'{' {
            open_brace = Some(idx);
            break;
        }
        if *b == b'}' {
            return None;
        }
    }
    let open = open_brace?;
    // Check prefix before `{`: either `\s+` or CJK glue char
    let mut title_end = open;
    let mut spaced = false;
    while title_end > 0 {
        let ch = raw_content[..title_end].chars().next_back().unwrap();
        if is_js_whitespace(ch) {
            spaced = true;
            title_end -= ch.len_utf8();
        } else {
            break;
        }
    }
    if !spaced {
        let prev = raw_content[..open].chars().next_back()?;
        if !is_heading_cjk_glue_char(prev) {
            return None;
        }
    }

    let blob = &raw_content[open + 1..close_brace];
    if !parse_attr_blob_strict(blob, tokens_out) || tokens_out.is_empty() {
        tokens_out.clear();
        return None;
    }
    if !spaced && tokens_out.iter().all(|t| t.flag) {
        tokens_out.clear();
        return None;
    }
    Some((title_end, open + 1, close_brace))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn directive_attrs_quoted_bare_flag_and_id() {
        let blob = r##"#sec-1 style="basmala" toc=false draft num＝「١」"##;
        let mut toks = Vec::new();
        scan_directive_attrs(blob, &mut toks);
        assert_eq!(toks.len(), 5);
        assert!(toks[0].is_id_shorthand);
        assert_eq!(&blob[toks[0].val_start..toks[0].val_end], "sec-1");
        assert_eq!(&blob[toks[1].key_start..toks[1].key_end], "style");
        assert_eq!(&blob[toks[1].val_start..toks[1].val_end], "basmala");
        assert!(toks[1].quoted);
        assert_eq!(&blob[toks[2].key_start..toks[2].key_end], "toc");
        assert_eq!(&blob[toks[2].val_start..toks[2].val_end], "false");
        assert!(!toks[2].quoted);
        assert_eq!(&blob[toks[3].key_start..toks[3].key_end], "draft");
        assert!(toks[3].flag);
        assert_eq!(&blob[toks[4].key_start..toks[4].key_end], "num");
        assert_eq!(&blob[toks[4].val_start..toks[4].val_end], "١");
        assert!(toks[4].quoted);
    }

    #[test]
    fn heading_attrs_cjk_glue_and_ruby_rejection() {
        let mut toks = Vec::new();
        // Compact ruby must NOT be parsed as heading attrs
        assert!(match_heading_attrs("第一回 {紅樓|hóng lóu}", &mut toks).is_none());
        // Glued flag on CJK must NOT be parsed as heading attrs
        assert!(match_heading_attrs("第一回{draft}", &mut toks).is_none());
        // Glued key=value on CJK MUST be parsed
        let m = match_heading_attrs("第一回{style=\"x\"}", &mut toks).unwrap();
        assert_eq!(&"第一回{style=\"x\"}"[..m.0], "第一回");
        assert_eq!(toks.len(), 1);
        // Spaced Arabic heading attrs
        let ar = "بسم الله الرحمن الرحيم {style=\"basmala\" toc=\"false\"}";
        let m2 = match_heading_attrs(ar, &mut toks).unwrap();
        assert_eq!(&ar[..m2.0], "بسم الله الرحمن الرحيم");
        assert_eq!(toks.len(), 2);
    }
}
