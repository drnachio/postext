//! Shared staging conversion for the browser and the Node accelerator.
//! Native Rust callers can keep the smaller UTF-8 token vector alone.
use super::{Language, Token};

/// Reusable scratch space for the code-token staging ABI.
#[derive(Default)]
pub struct TokenBuffer {
    tokens: Vec<Token>,
    words: Vec<u32>,
}

impl TokenBuffer {
    /// Read a language name immediately followed by the UTF-8 listing.
    /// The output is a count followed by (exclusive UTF-16 end, kind)
    /// pairs. Zero records denote a recognized but empty listing.
    /// Return `None` for invalid inputs or an unrecognized language.
    pub fn classify(&mut self, bytes: &[u8], name_len: usize, byte_len: usize) -> Option<&[u32]> {
        let input = bytes.get(..byte_len)?;
        let (name, code) = input.split_at_checked(name_len)?;
        let language = Language::from_name(std::str::from_utf8(name).ok()?)?;
        let source = std::str::from_utf8(code).ok()?;
        u32::try_from(source.len()).ok()?;
        language.scan(source, &mut self.tokens);
        self.words.clear();
        self.words.reserve(1 + self.tokens.len() * 2);
        self.words.push(self.tokens.len() as u32);
        let mut start = 0;
        let mut utf16 = 0;
        for token in &self.tokens {
            let part = &source[start..token.end];
            utf16 += if part.is_ascii() { part.len() } else { part.encode_utf16().count() };
            self.words.extend([utf16 as u32, token.kind as u32]);
            start = token.end;
        }
        Some(&self.words)
    }
}
