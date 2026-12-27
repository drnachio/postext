//! Resolve writable attribute values in a parsed container without
//! searching for its displayed title. The same text can occur in an
//! earlier property or in the body of the box.
use super::{BlockKind, ParsedChapter, edges};
use crate::{Result, Source, SourceRange};
use postext_parse::attrs::scan_directive_attrs;

impl ParsedChapter {
    /// Return the original value range of a container property.
    ///
    /// Pass the source used to parse this chapter. The result excludes
    /// quotation marks, uses absolute UTF-8 and UTF-16 offsets and selects
    /// the last occurrence, just like the parser. An omitted or implicit
    /// property, a shorthand flag or a transformed value with no verified
    /// original span has no writable address.
    pub fn container_attribute(&self, source: &Source, index: usize, key: &str) -> Result<Option<SourceRange>> {
        let Some(block) = self.block(index) else { return Ok(None) };
        let BlockKind::Begin(kind) = &block.kind else { return Ok(None) };
        let Some(value) = block.attrs.get(key) else { return Ok(None) };
        let Some(range) = self.range(index) else { return Ok(None) };
        let raw = source.slice(range.bytes())?;
        let Some((head, body)) = edges::trim_end(&raw).split_once('{') else { return Ok(None) };
        let Some(blob) = body.strip_suffix('}') else { return Ok(None) };
        let name = edges::trim(edges::trim(head).trim_start_matches(':'));
        if kind.as_ref() != name && !(kind.as_ref() == "composedPage" && name == "page") {
            return Ok(None);
        }
        let mut tokens = Vec::new();
        scan_directive_attrs(blob, &mut tokens);
        let Some(token) = tokens
            .iter()
            .rev()
            .find(|t| if t.is_id_shorthand { key == "id" } else { &blob[t.key_start..t.key_end] == key })
        else {
            return Ok(None);
        };
        if !token.has_value || token.is_id_shorthand || &blob[token.val_start..token.val_end] != value {
            return Ok(None);
        }
        let offset = range.start.utf8 + head.len() + 1;
        let start = source.at_byte(offset + token.val_start)?;
        let end = source.at_byte(offset + token.val_end)?;
        Ok(Some(SourceRange { chapter: self.number, start, end }))
    }
}
