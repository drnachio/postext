//! Fast UTF-8 byte offset <-> UTF-16 code unit offset mapping (#2407).
//!
//! JavaScript strings are UTF-16 code-unit indexed (`sourceStart`, `sourceEnd`,
//! `sourceMap`). This module computes exact UTF-16 offsets and per-line fast
//! classification flags (`ASCII`, `HAS_PIPE`, `PLAIN_SAFE`, `HAS_QUOTES`) in
//! a single branchless pass over the chapter UTF-8 bytes.

/// Counts the exact number of UTF-16 code units in valid UTF-8 `bytes`.
#[inline]
pub fn utf16_len(bytes: &[u8]) -> u32 {
    let mut i = 0;
    let len = bytes.len();
    let mut all_ascii = true;
    while i + 8 <= len {
        let word = u64::from_ne_bytes([
            bytes[i],
            bytes[i + 1],
            bytes[i + 2],
            bytes[i + 3],
            bytes[i + 4],
            bytes[i + 5],
            bytes[i + 6],
            bytes[i + 7],
        ]);
        if (word & 0x8080_8080_8080_8080) != 0 {
            all_ascii = false;
            break;
        }
        i += 8;
    }
    if all_ascii {
        while i < len {
            if bytes[i] >= 0x80 {
                all_ascii = false;
                break;
            }
            i += 1;
        }
    }
    if all_ascii {
        return len as u32;
    }

    let mut units = i as u32;
    for &b in &bytes[i..] {
        units += u32::from((b as i8) >= -64) + u32::from(b >= 0xF0);
    }
    units
}

pub const LINE_FLAG_ASCII: u8 = 1 << 0;
pub const LINE_FLAG_HAS_PIPE: u8 = 1 << 1;
/// Guaranteed safe for O(1) `PlainIdentity` inline fast path when the full
/// line (no leading/trailing whitespace trimmed) is emitted as a single-line block.
pub const LINE_FLAG_PLAIN_SAFE: u8 = 1 << 2;
pub const LINE_FLAG_HAS_QUOTES: u8 = 1 << 3;

/// ASCII lookup table: `1` for bytes that disqualify `LINE_FLAG_PLAIN_SAFE`
/// (control/whitespace < 0x20, or inline trigger chars `$ * + : < @ [ \ ] ^ _ \` { ~`).
const ASCII_TRIGGER: [u8; 128] = {
    let mut t = [0u8; 128];
    let mut i = 0usize;
    while i < 0x20 {
        t[i] = 1;
        i += 1;
    }
    t[b'$' as usize] = 1;
    t[b'*' as usize] = 1;
    t[b'+' as usize] = 1;
    t[b'<' as usize] = 1;
    t[b'@' as usize] = 1;
    t[b'[' as usize] = 1;
    t[b'\\' as usize] = 1;
    t[b']' as usize] = 1;
    t[b'^' as usize] = 1;
    t[b'_' as usize] = 1;
    t[b'`' as usize] = 1;
    t[b'{' as usize] = 1;
    t[b'~' as usize] = 1;
    t
};

/// A single raw line of the chapter, with exact UTF-8 byte bounds and UTF-16
/// code unit bounds. Trailing `\r` of CRLF lines is stripped from `byte_end`
/// and `u16_end`, matching `blockParser.ts` lines 459-468, while the next
/// line's `u16_start` still counts the `\r` and `\n`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineSpan {
    pub byte_start: u32,
    /// End byte offset of logical line content (excluding trailing `\r` and `\n`).
    pub byte_end: u32,
    pub u16_start: u32,
    /// End UTF-16 offset of logical line content (`u16_start + line_utf16_len`,
    /// excluding trailing `\r` and `\n`). Matches `lineEndOffset(k)` in TS.
    pub u16_end: u32,
    pub flags: u8,
}

impl LineSpan {
    #[inline]
    pub fn slice<'a>(&self, src: &'a str) -> &'a str {
        &src[self.byte_start as usize..self.byte_end as usize]
    }

    #[inline]
    pub fn is_ascii(&self) -> bool {
        (self.flags & LINE_FLAG_ASCII) != 0
    }

    #[inline]
    pub fn has_pipe(&self) -> bool {
        (self.flags & LINE_FLAG_HAS_PIPE) != 0
    }

    #[inline]
    pub fn is_plain_safe(&self) -> bool {
        (self.flags & LINE_FLAG_PLAIN_SAFE) != 0
    }

    #[inline]
    pub fn has_quotes(&self) -> bool {
        (self.flags & LINE_FLAG_HAS_QUOTES) != 0
    }

    /// Converts a byte offset relative to the start of this line (`0..=len`)
    /// into an absolute UTF-16 code unit offset in the chapter.
    /// O(1) at start, end, or on any ASCII line; scans from the nearer end otherwise.
    #[inline]
    pub fn u16_at(&self, src: &str, rel_byte: usize) -> u32 {
        if rel_byte == 0 {
            return self.u16_start;
        }
        let line_len = (self.byte_end - self.byte_start) as usize;
        if rel_byte == line_len {
            return self.u16_end;
        }
        if self.is_ascii() {
            return self.u16_start + rel_byte as u32;
        }
        let bs = self.byte_start as usize;
        if rel_byte <= line_len - rel_byte {
            self.u16_start + utf16_len(&src.as_bytes()[bs..bs + rel_byte])
        } else {
            self.u16_end - utf16_len(&src.as_bytes()[bs + rel_byte..bs + line_len])
        }
    }
}

/// Single-pass line indexer: splits `src` on `\n`, strips CRLF `\r`, computes
/// exact UTF-16 code-unit bounds, tracks per-line `ASCII`, `HAS_PIPE`,
/// `PLAIN_SAFE`, and `HAS_QUOTES` flags, and tracks whether `]:` appeared.
/// Returns `(total_utf16_len, has_bracket_colon)`.
pub fn index_lines(src: &str, out: &mut Vec<LineSpan>) -> (u32, bool) {
    out.clear();
    let bytes = src.as_bytes();
    let len = bytes.len();
    let mut pos = 0usize;
    let mut u16_cur = 0u32;
    let mut has_bracket_colon = false;

    loop {
        let mut end = pos;
        let mut non_ascii = false;
        let mut has_pipe = false;
        let mut has_quotes = false;
        let mut plain_ok = true;
        let mut u16_units = 0u32;
        let mut prev = 0u8;

        while end < len {
            let b = bytes[end];
            if b == b'\n' {
                break;
            }
            if b < 0x80 {
                u16_units += 1;
                if prev == b':' && (b.is_ascii_alphabetic() || b == b':' || b == b'/') {
                    plain_ok = false;
                }
                if ASCII_TRIGGER[b as usize] != 0 {
                    // Trailing '\r' right before '\n' is stripped; any other '\r' or trigger disqualifies plain_ok.
                    if b != b'\r' || (end + 1 < len && bytes[end + 1] != b'\n') {
                        plain_ok = false;
                    }
                } else if b == b' ' {
                    if end == pos || prev == b' ' {
                        plain_ok = false;
                    }
                } else if b == b':' {
                    if prev == b']' {
                        has_bracket_colon = true;
                    }
                } else if b == b'|' {
                    has_pipe = true;
                } else if b == b'"' || b == b'\'' {
                    has_quotes = true;
                }
            } else {
                non_ascii = true;
                if b >= 0xC0 {
                    u16_units += 1 + u32::from(b >= 0xF0);
                    if b == 0xEE {
                        plain_ok = false;
                    }
                } else if (prev == 0x81 && (b == 0xA3 || b == 0xA4)) || (prev == 0xBF && b == 0xBC) {
                    plain_ok = false;
                }
            }
            prev = b;
            end += 1;
        }

        let has_cr = end > pos && bytes[end - 1] == b'\r';
        let content_end = if has_cr { end - 1 } else { end };
        if content_end == pos || bytes[content_end - 1] == b' ' {
            plain_ok = false;
        }
        let content_u16 = u16_units - u32::from(has_cr);
        let mut flags = 0u8;
        if !non_ascii {
            flags |= LINE_FLAG_ASCII;
        }
        if has_pipe {
            flags |= LINE_FLAG_HAS_PIPE;
        }
        if plain_ok {
            flags |= LINE_FLAG_PLAIN_SAFE;
        }
        if has_quotes {
            flags |= LINE_FLAG_HAS_QUOTES;
        }

        out.push(LineSpan {
            byte_start: pos as u32,
            byte_end: content_end as u32,
            u16_start: u16_cur,
            u16_end: u16_cur + content_u16,
            flags,
        });

        if end >= len {
            u16_cur += u16_units;
            break;
        }
        u16_cur += u16_units + 1; // +1 for '\n'
        pos = end + 1;
    }

    (u16_cur, has_bracket_colon)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_len_ascii_arabic_cjk_astral() {
        assert_eq!(utf16_len(b""), 0);
        assert_eq!(utf16_len(b"hello world 1234567890"), 22);
        let ar = "ألف ليلة وليلة";
        assert_eq!(utf16_len(ar.as_bytes()), ar.encode_utf16().count() as u32);
        let zh = "《紅樓夢》第一回";
        assert_eq!(utf16_len(zh.as_bytes()), zh.encode_utf16().count() as u32);
        let astral = "a😀𠮷b";
        assert_eq!(utf16_len(astral.as_bytes()), 6);
        assert_eq!(utf16_len(astral.as_bytes()), astral.encode_utf16().count() as u32);
    }

    #[test]
    fn index_lines_handles_lf_crlf_and_unicode() {
        let s = "abc\r\nأهلا\n😀!\n";
        let mut lines = Vec::new();
        let (total, has_bc) = index_lines(s, &mut lines);
        assert!(!has_bc);
        assert_eq!(total, s.encode_utf16().count() as u32);
        assert_eq!(lines.len(), 4);
        assert_eq!(lines[0].slice(s), "abc");
        assert!(lines[0].is_plain_safe());
        assert_eq!((lines[0].u16_start, lines[0].u16_end), (0, 3));
        assert_eq!(lines[1].slice(s), "أهلا");
        assert!(lines[1].is_plain_safe());
        assert_eq!((lines[1].u16_start, lines[1].u16_end), (5, 9));
        assert_eq!(lines[2].slice(s), "😀!");
        assert_eq!((lines[2].u16_start, lines[2].u16_end), (10, 13));
        assert_eq!(lines[2].u16_at(s, "😀".len()), 12);
        assert_eq!(lines[3].slice(s), "");
        assert!(!lines[3].is_plain_safe());
        assert_eq!((lines[3].u16_start, lines[3].u16_end), (14, 14));
    }
}
