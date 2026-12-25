//! Lines which look like directives but survived as ordinary prose.
use crate::{BlockId, BlockKind, CancellationToken, Offset, Result, Snapshot, SourceRange};
use postext_parse::arena::{directive_name_id, is_fallback_container_name, native_container_name_id};
use std::sync::Arc;

/// Reason to inspect a line which will be printed literally.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[non_exhaustive]
pub enum MarkupKind {
    /// An opening fence has a name outside the parser vocabulary.
    UnknownDirective,
    /// An apparent embed remains in a paragraph.
    MalformedEmbed,
}

impl MarkupKind {
    /// Stable content warning kind used by the 1.x builder.
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownDirective => "unknownDirective",
            Self::MalformedEmbed => "malformedEmbed",
        }
    }
}

/// One literal source line. The engine leaves the original prose intact.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MarkupNotice {
    /// Which syntax to review.
    pub kind: MarkupKind,
    /// Name following the colons, without attributes or whitespace.
    pub name: Arc<str>,
    /// Trimmed line in the original chapter, excluding its line ending.
    pub source: SourceRange,
    /// Zero-based physical page of the line, or the next placement.
    pub page: Option<usize>,
}

// ECMAScript whitespace includes the BOM and excludes NEXT LINE.
pub(super) fn space(c: char) -> bool {
    c != '\u{85}' && postext_parse::edges::is_js_whitespace(c)
}

fn suspicious(line: &str) -> Option<(MarkupKind, &str)> {
    let tail = line.strip_prefix("::")?;
    let fence = tail.starts_with(':');
    let text = tail[usize::from(fence)..].trim_start_matches(space);
    let bytes = text.as_bytes();
    if !bytes.first()?.is_ascii_lowercase() {
        return None;
    }
    let mut end = bytes.iter().take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || **c == b'-').count();
    if !fence {
        let name = &text[..end];
        let rest = text[end..].trim_start_matches(space);
        // The optional 1.x capture at end of input consumes no character.
        // A bare name other than "resource" is therefore ordinary prose.
        return (name == "resource" || rest.starts_with('{')).then_some((MarkupKind::MalformedEmbed, name));
    }
    // The 1.x fence test ends at the last ASCII word boundary. A
    // trailing dash may be consumed before an uppercase letter.
    while end > 0 {
        let left = bytes[end - 1].is_ascii_alphanumeric();
        let right = bytes.get(end).is_some_and(|c| c.is_ascii_alphanumeric() || *c == b'_');
        if left != right {
            let name = &text[..end];
            let known = directive_name_id(name).is_some()
                || native_container_name_id(name).is_some()
                || is_fallback_container_name(name);
            return (!known).then_some((MarkupKind::UnknownDirective, name));
        }
        end -= 1;
    }
    None
}

impl Snapshot {
    /// Inspect literal fences and embeds in original paragraph source order.
    /// No parsing, composition, resource access or document serialization is required.
    pub fn markup_notices(&self) -> Vec<MarkupNotice> {
        self.markup_notices_with(&CancellationToken::new()).unwrap_or_default()
    }

    /// Cancellable form of [Self::markup_notices]. A cancelled query returns no partial list.
    pub fn markup_notices_with(&self, cancel: &CancellationToken) -> Result<Vec<MarkupNotice>> {
        cancel.check()?;
        let mut out: Vec<MarkupNotice> = Vec::new();
        for (chapter, c) in self.chapters.iter().enumerate() {
            let Some(ch) = self.document().chapter(chapter) else { continue };
            let mut placed = out.len();
            for (index, b) in c.parsed.blocks().enumerate() {
                cancel.check()?;
                let id = BlockId { chapter, index };
                let first = out.len();
                if matches!(b.kind, BlockKind::Paragraph)
                    && let Some(range) = c.parsed.range(index)
                {
                    let raw = ch.source.slice(range.bytes())?;
                    if raw.contains("::") {
                        let mut at = range.start;
                        for line in raw.split_inclusive('\n') {
                            cancel.check()?;
                            let trimmed = line.trim_matches(space);
                            if let Some((kind, name)) = suspicious(trimmed) {
                                let prefix = line.len() - line.trim_start_matches(space).len();
                                let start = at + Offset::len_of(&line[..prefix]);
                                let source = SourceRange { chapter, start, end: start + Offset::len_of(trimmed) };
                                out.push(MarkupNotice { kind, name: name.into(), source, page: None });
                            }
                            at = at + Offset::len_of(line);
                        }
                    }
                }
                if placed == out.len() {
                    continue;
                }
                // Visit each fragment once. A paragraph may span many pages.
                // A source line without a placement inherits the first later one.
                for &location in self.locations(id) {
                    cancel.check()?;
                    let Some(f) = self.fragment(location).filter(|f| !f.hidden && !f.floating) else { continue };
                    let end = f.lines.last().and_then(|line| self.exchange_line_source(f, line)).map(|s| s.end);
                    while placed < out.len() && (placed < first || end.is_some_and(|e| e >= out[placed].source.start)) {
                        out[placed].page = Some(location.page);
                        placed += 1;
                    }
                    if placed == out.len() {
                        break;
                    }
                }
            }
        }
        Ok(out)
    }
}
