use crate::sequence::Sequence;
use crate::utf16::Utf16 as _;
use crate::{Error, Result};
use std::borrow::Cow;
use std::ops::{Add, Range};
use std::sync::Arc;

/// One scalar boundary measured in UTF-8 bytes and UTF-16 code units.
#[derive(Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Offset {
    /// Byte offset, as used to slice Rust strings.
    pub utf8: usize,
    /// Code-unit offset, as used by the web editor.
    pub utf16: usize,
}

impl Offset {
    /// Beginning of the text.
    pub const ZERO: Self = Self { utf8: 0, utf16: 0 };

    /// Length in both units. Line endings and combining marks are retained.
    pub fn len_of(text: &str) -> Self {
        Self { utf8: text.len(), utf16: if text.is_ascii() { text.len() } else { text.utf16_len() } }
    }
}

impl Add for Offset {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self { utf8: self.utf8 + rhs.utf8, utf16: self.utf16 + rhs.utf16 }
    }
}

/// A caller-supplied position in the original UTF-8 chapter source.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Hash, Ord, PartialOrd)]
pub struct Position {
    /// Zero-based chapter.
    pub chapter: usize,
    /// Byte offset at a Unicode scalar boundary.
    pub byte: usize,
}

impl Position {
    /// Create a position. The document validates it on use.
    pub const fn new(chapter: usize, byte: usize) -> Self {
        Self { chapter, byte }
    }
}

/// A half-open source range within a single chapter.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct SourceRange {
    /// Zero-based source chapter.
    pub chapter: usize,
    /// Inclusive start.
    pub start: Offset,
    /// Exclusive end.
    pub end: Offset,
}

impl SourceRange {
    pub(crate) fn units(self, document: &crate::Document, units: Range<usize>) -> Option<Self> {
        if units.start > units.end || units.end > self.end.utf16 - self.start.utf16 {
            return None;
        }
        let source = &document.chapter(self.chapter)?.source;
        let start = source.at_utf16(self.start.utf16 + units.start).ok()?;
        let end = source.at_utf16(self.start.utf16 + units.end).ok()?;
        Some(Self { chapter: self.chapter, start, end })
    }

    /// The original UTF-8 byte range.
    pub fn bytes(self) -> Range<usize> {
        self.start.utf8..self.end.utf8
    }

    /// The original UTF-16 code-unit range.
    pub fn utf16(self) -> Range<usize> {
        self.start.utf16..self.end.utf16
    }
}

// Bounded leaf scans make all offset conversions logarithmic in the book size.
const CHUNK: usize = 2048;

#[derive(Clone, Debug)]
struct Chunk {
    data: Arc<str>,
    range: Range<usize>,
}

impl Chunk {
    fn text(&self) -> &str {
        &self.data[self.range.clone()]
    }
}

/// Persistent Unicode source. Cloning shares every character. An edit replaces
/// only the touched leaves and the paths to them, including both offset indices.
#[derive(Clone, Debug)]
pub struct Source {
    chunks: Sequence<Chunk>,
    original: Option<Arc<str>>,
}

/// The start of the character at a byte, or the end of the text.
pub(crate) fn boundary(text: &str, at: usize) -> usize {
    (0..=at.min(text.len())).rev().find(|&n| text.is_char_boundary(n)).unwrap_or(0)
}

impl Source {
    /// Preserve the source exactly, including a BOM or CRLF.
    pub fn new(text: impl Into<Arc<str>>) -> Self {
        let data = text.into();
        let mut start = 0;
        let chunks = Sequence::from_items(std::iter::from_fn(|| {
            if start == data.len() {
                return None;
            }
            let end = boundary(&data, start + CHUNK);
            let range = start..end;
            start = end;
            let len = Offset::len_of(&data[range.clone()]);
            Some((Chunk { data: data.clone(), range }, len))
        }));
        Self { chunks, original: Some(data) }
    }

    /// Source length in both units.
    pub fn len(&self) -> Offset {
        self.chunks.extent()
    }

    /// Whether this chapter has no characters.
    pub fn is_empty(&self) -> bool {
        self.len().utf8 == 0
    }

    /// Borrow an unedited chapter or materialize the current text on demand.
    pub fn text(&self) -> Cow<'_, str> {
        if let Some(text) = &self.original {
            return Cow::Borrowed(text);
        }
        let mut result = String::with_capacity(self.len().utf8);
        for chunk in self.chunks.iter() {
            result.push_str(chunk.text());
        }
        Cow::Owned(result)
    }

    /// Convert a byte offset. Splitting a UTF-8 sequence is an error.
    pub fn at_byte(&self, byte: usize) -> Result<Offset> {
        if byte == self.len().utf8 {
            return Ok(self.len());
        }
        let (_, pos, chunk) = self.chunks.locate(|_, end| byte < end.utf8).ok_or(Error::InvalidPosition)?;
        let text = chunk.text().get(..byte - pos.utf8).ok_or(Error::InvalidPosition)?;
        Ok(pos + Offset::len_of(text))
    }

    /// Convert a web offset. Splitting a surrogate pair is an error.
    pub fn at_utf16(&self, units: usize) -> Result<Offset> {
        if units == self.len().utf16 {
            return Ok(self.len());
        }
        let (_, pos, chunk) = self.chunks.locate(|_, end| units < end.utf16).ok_or(Error::InvalidPosition)?;
        let local = units - pos.utf16;
        let text = chunk.text();
        let bytes = if text.is_ascii() { local } else { byte_of(text, local).ok_or(Error::InvalidPosition)? };
        Ok(Offset { utf8: pos.utf8 + bytes, utf16: units })
    }

    /// The line starting at a block, including any attributes beyond
    /// its visible text. Only visit chunks up to the first line feed.
    pub(crate) fn opening(&self, mut range: SourceRange) -> Result<SourceRange> {
        let (first, mut skip) = self.leaf(range.start.utf8)?;
        range.end = range.start;
        for i in first..self.chunks.len() {
            let text = &self.chunk(i)[skip..];
            let line = text.split_once('\n').map_or(text, |(line, _)| line);
            range.end = range.end + Offset::len_of(line);
            if line.len() < text.len() {
                break;
            }
            skip = 0;
        }
        Ok(range)
    }

    /// Borrow contiguous bytes or collect just the requested range.
    pub fn slice(&self, bytes: Range<usize>) -> Result<Cow<'_, str>> {
        if let Some(original) = &self.original {
            return original.get(bytes).map(Cow::Borrowed).ok_or(Error::InvalidPosition);
        }
        let (first, last, head, tail) = self.bounds(bytes.clone())?;
        if first == last {
            return Ok(Cow::Borrowed(&self.chunk(first)[head..tail]));
        }
        let mut result = String::with_capacity(bytes.len());
        result.push_str(&self.chunk(first)[head..]);
        for i in first + 1..last {
            result.push_str(self.chunk(i));
        }
        result.push_str(&self.chunk(last)[..tail]);
        Ok(Cow::Owned(result))
    }

    fn chunk(&self, index: usize) -> &str {
        self.chunks.get(index).map_or("", Chunk::text)
    }

    fn leaf(&self, byte: usize) -> Result<(usize, usize)> {
        if byte == self.len().utf8 {
            let last = self.chunks.len().saturating_sub(1);
            return Ok((last, self.chunk(last).len()));
        }
        let (index, pos, chunk) = self.chunks.locate(|_, end| byte < end.utf8).ok_or(Error::InvalidPosition)?;
        let offset = byte - pos.utf8;
        if !chunk.text().is_char_boundary(offset) {
            return Err(Error::InvalidPosition);
        }
        Ok((index, offset))
    }

    fn bounds(&self, bytes: Range<usize>) -> Result<(usize, usize, usize, usize)> {
        if bytes.start > bytes.end {
            return Err(Error::InvalidPosition);
        }
        let (first, head) = self.leaf(bytes.start)?;
        let (last, tail) = self.leaf(bytes.end)?;
        Ok((first, last, head, tail))
    }

    /// Return a new revision without mutating earlier snapshots.
    pub fn replace(&self, bytes: Range<usize>, text: &str) -> Result<Self> {
        let (first, last, head, tail) = self.bounds(bytes)?;
        let mut changed = self.chunk(first)[..head].to_owned();
        changed.push_str(text);
        changed.push_str(&self.chunk(last)[tail..]);
        let insert = Self::new(changed);
        let chunks = self.chunks.splice(first..(last + 1).min(self.chunks.len()), insert.chunks);
        Ok(Self { chunks, original: None })
    }
}

pub(crate) fn byte_of(text: &str, units: usize) -> Option<usize> {
    // Pass the parts that begin before the unit without decoding them.
    let (mut at, mut from) = (0, 0);
    for part in text.as_bytes().as_chunks::<64>().0 {
        let next = at + part.iter().map(|b| u8::from(b & 0xc0 != 0x80) + u8::from(*b >= 0xf0)).sum::<u8>() as usize;
        if next > units {
            break;
        }
        (at, from) = (next, from + part.len());
    }
    while !text.is_char_boundary(from) {
        from += 1;
    }
    for (byte, ch) in text[from..].char_indices().map(|(i, c)| (from + i, c)) {
        if units == at {
            return Some(byte);
        }
        at += ch.len_utf16();
        if units < at {
            return None;
        }
    }
    (at == units).then_some(text.len())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn opening_line_can_cross_a_chunk_in_an_edited_source() {
        let text = "a".repeat(CHUNK - 5) + "\n# 🦉 {name=Doe}\r\nNext\nLast";
        let src = Source::new(text.as_str()).replace(1..2, "字").unwrap();
        let start = src.at_byte(CHUNK - 2).unwrap();
        let range = SourceRange { chapter: 4, start, end: start };
        let line = src.opening(range).unwrap();
        assert_eq!(src.slice(line.bytes()).unwrap(), "# 🦉 {name=Doe}\r");
        assert_eq!(line.end.utf16, line.start.utf16 + "# 🦉 {name=Doe}\r".utf16_len());
        assert_eq!(line.chapter, 4);
        let last = src.at_byte(src.len().utf8 - 4).unwrap();
        assert_eq!(src.opening(SourceRange { start: last, ..range }).unwrap().end, src.len());
        let empty = SourceRange { start: src.len(), end: src.len(), ..range };
        assert_eq!(src.opening(empty).unwrap(), empty);
    }

    #[test]
    fn exact_boundaries_and_original_line_endings() {
        let input = "a".repeat(CHUNK - 1) + "📖e\u{301}\r\nאב日本";
        let src = Source::new(input.as_str());
        for (byte, _) in input.char_indices() {
            let offset = src.at_byte(byte).unwrap();
            assert_eq!(offset.utf16, input[..byte].utf16_len());
            assert_eq!(src.at_utf16(offset.utf16).unwrap(), offset);
        }
        assert_eq!(src.at_byte(CHUNK), Err(Error::InvalidPosition));
        assert_eq!(src.at_utf16(CHUNK), Err(Error::InvalidPosition));
        let next = src.replace(CHUNK - 2..CHUNK + 3, "á").unwrap();
        assert_eq!(next.slice(CHUNK - 2..CHUNK + 1).unwrap(), "áe");
        assert_eq!(src.text(), input);
        assert!(src.replace(0..usize::MAX, "").is_err());
    }

    #[test]
    fn random_edit_sequence_matches_a_flat_string() {
        let mut plain = "naïve 🙂 e\u{301} 中文\r\n".repeat(900);
        let mut source = Source::new(plain.as_str());
        for i in 0..800 {
            let mut start = i * 1567 % (plain.len() + 1);
            while !plain.is_char_boundary(start) {
                start -= 1;
            }
            let mut end = (start + i % 22).min(plain.len());
            while !plain.is_char_boundary(end) {
                end += 1;
            }
            let add = ["", "hi", "🌿\n", "குறள்"][i % 4];
            source = source.replace(start..end, add).unwrap();
            plain.replace_range(start..end, add);
            assert_eq!(source.len(), Offset::len_of(&plain));
            assert_eq!(source.at_utf16(plain[..start].utf16_len()).unwrap().utf8, start);
            assert_eq!(source.text(), plain);
        }
        let deleted = source.replace(0..plain.len(), "").unwrap();
        assert!(deleted.is_empty());
        assert_eq!(deleted.replace(0..0, "x").unwrap().text(), "x");
    }
}
