//! Exact port of `packages/postext/src/parse/edges.ts` and Unicode script
//! helpers used by heading attributes and compact ruby detection.

/// Matches `isEdge(c)` in `packages/postext/src/parse/edges.ts`:
/// space, tab, ideographic space (U+3000), LF, CR, VT, FF, BOM (U+FEFF),
/// line separator (U+2028), paragraph separator (U+2029).
#[inline]
pub fn is_edge_char(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r' | '\x0b' | '\x0c' | '\u{3000}' | '\u{FEFF}' | '\u{2028}' | '\u{2029}')
}

/// Fast byte-range trim matching `trimLine(line)` in `edges.ts`.
/// Returns `(start_byte, end_byte)` within `line`.
#[inline]
pub fn trim_line_bounds(line: &str) -> (usize, usize) {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut a = 0usize;
    while a < len {
        let b = bytes[a];
        if b == b' ' || b == b'\t' || (0x0A..=0x0D).contains(&b) {
            a += 1;
        } else if b >= 0x80 {
            let ch = line[a..].chars().next().unwrap();
            if is_edge_char(ch) {
                a += ch.len_utf8();
            } else {
                break;
            }
        } else {
            break;
        }
    }
    let mut b_end = len;
    while b_end > a {
        let b = bytes[b_end - 1];
        if b == b' ' || b == b'\t' || (0x0A..=0x0D).contains(&b) {
            b_end -= 1;
        } else if b >= 0x80 {
            let ch = line[a..b_end].chars().next_back().unwrap();
            if is_edge_char(ch) {
                b_end -= ch.len_utf8();
            } else {
                break;
            }
        } else {
            break;
        }
    }
    (a, b_end)
}

#[inline]
pub fn trim_line_start_byte(line: &str) -> usize {
    let bytes = line.as_bytes();
    let len = bytes.len();
    let mut a = 0usize;
    while a < len {
        let b = bytes[a];
        if b == b' ' || b == b'\t' || (0x0A..=0x0D).contains(&b) {
            a += 1;
        } else if b >= 0x80 {
            let ch = line[a..].chars().next().unwrap();
            if is_edge_char(ch) {
                a += ch.len_utf8();
            } else {
                break;
            }
        } else {
            break;
        }
    }
    a
}

#[inline]
pub fn trim_line(line: &str) -> &str {
    let (a, b) = trim_line_bounds(line);
    &line[a..b]
}

#[inline]
pub fn is_blank_line(line: &str) -> bool {
    let (a, b) = trim_line_bounds(line);
    a == b
}

/// JS `String.prototype.trim()` whitespace (ECMA-262 WhiteSpace + LineTerminator).
#[inline]
pub fn is_js_whitespace(c: char) -> bool {
    c.is_whitespace() || c == '\u{FEFF}'
}

#[inline]
pub fn trim_js_bounds(s: &str) -> (usize, usize) {
    let bytes = s.as_bytes();
    let len = bytes.len();
    let mut start = 0usize;
    while start < len {
        let b = bytes[start];
        if b < 0x80 {
            if b <= 0x20 && matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
                start += 1;
            } else {
                break;
            }
        } else if matches!(b, 0xC2 | 0xE1 | 0xE2 | 0xE3 | 0xEF) {
            let ch = s[start..].chars().next().unwrap();
            if is_js_whitespace(ch) {
                start += ch.len_utf8();
            } else {
                break;
            }
        } else {
            break;
        }
    }
    if start == len {
        return (start, start);
    }
    let mut end = len;
    while end > start {
        let b = bytes[end - 1];
        if b < 0x80 {
            if b <= 0x20 && matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0B | 0x0C) {
                end -= 1;
            } else {
                break;
            }
        } else {
            let ch = s[start..end].chars().next_back().unwrap();
            if is_js_whitespace(ch) {
                end -= ch.len_utf8();
            } else {
                break;
            }
        }
    }
    (start, end)
}

/// Matches `RUBY_BASE_RE` in `annotations/scan.ts`:
/// `/[\p{sc=Han}\p{sc=Hiragana}\p{sc=Katakana}\p{sc=Bopomofo}々〇]/u`
#[inline]
pub fn is_ruby_base_char(c: char) -> bool {
    let cp = c as u32;
    matches!(
        cp,
        0x2E80..=0x2EFF // CJK Radicals Supplement (Han)
            | 0x2F00..=0x2FDF // Kangxi Radicals (Han)
            | 0x3005 // 々
            | 0x3007 // 〇
            | 0x3021..=0x3029 // Hangzhou numerals (Han)
            | 0x3038..=0x303B // Han
            | 0x3041..=0x3096 // Hiragana
            | 0x309D..=0x309F // Hiragana
            | 0x30A1..=0x30FA // Katakana
            | 0x30FD..=0x30FF // Katakana
            | 0x3105..=0x312F // Bopomofo
            | 0x31A0..=0x31BF // Bopomofo Extended
            | 0x31F0..=0x31FF // Katakana Phonetic Extensions
            | 0x32D0..=0x32FE // Circled Katakana
            | 0x3300..=0x3357 // Squared Katakana
            | 0x3400..=0x4DBF // CJK Unified Ideographs Ext A
            | 0x4E00..=0x9FFF // CJK Unified Ideographs
            | 0xF900..=0xFAFF // CJK Compatibility Ideographs
            | 0xFF66..=0xFF6F // Halfwidth Katakana
            | 0xFF71..=0xFF9D // Halfwidth Katakana
            | 0x1B000..=0x1B122 // Kana Supplement / Extended-A
            | 0x1B132 | 0x1B150..=0x1B152 | 0x1B155 | 0x1B164..=0x1B167 // Small Kana Ext
            | 0x1F200 // Square Hiragana Hoka
            | 0x20000..=0x2EBEF // CJK Ext B..F
            | 0x2F800..=0x2FA1F // CJK Compatibility Ideographs Supplement
            | 0x30000..=0x323AF // CJK Ext G..I
    )
}

/// Matches the CJK lookbehind in `HEADING_ATTRS_RE`:
/// `[\p{sc=Han}\p{sc=Hira}\p{sc=Kana}\u3000-\u303F\uFF00-\uFFEF]`
#[inline]
pub fn is_heading_cjk_glue_char(c: char) -> bool {
    let cp = c as u32;
    matches!(cp, 0x3000..=0x303F | 0xFF00..=0xFFEF) || is_ruby_base_char(c)
}

/// Whether a character is a simple standalone BMP grapheme (cannot combine with
/// neighbors via ZWJ, variation selectors, combining marks, Hangul Jamo, or
/// regional indicators). Used to guarantee `base.chars().count() == graphemesOf(base).length`.
#[inline]
pub fn is_simple_standalone_grapheme(c: char) -> bool {
    let cp = c as u32;
    if cp >= 0x10000 {
        return false;
    }
    // Reject combining marks, control chars, ZWJ/ZWNJ, Hangul Jamo, variation selectors
    if cp < 0x20
        || (0x0300..=0x036F).contains(&cp)
        || (0x0483..=0x0489).contains(&cp)
        || (0x0591..=0x06FF).contains(&cp)
        || (0x0700..=0x0EFF).contains(&cp)
        || (0x1100..=0x11FF).contains(&cp)
        || (0x1AB0..=0x1AFF).contains(&cp)
        || (0x1DC0..=0x1DFF).contains(&cp)
        || (0x200C..=0x200F).contains(&cp)
        || (0x20D0..=0x20FF).contains(&cp)
        || (0x3099..=0x309A).contains(&cp) // combining kana voiced marks
        || (0xA960..=0xA97F).contains(&cp)
        || (0xD7B0..=0xD7FF).contains(&cp)
        || (0xFE00..=0xFE2F).contains(&cp)
        || (0xFF9E..=0xFF9F).contains(&cp)
    // halfwidth voiced sound marks
    {
        return false;
    }
    true
}
