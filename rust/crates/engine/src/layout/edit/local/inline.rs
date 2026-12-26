//! A direct link owns its literal label and address. A field owns the
//! replacement range already recognized by the parser. Keep all other
//! brackets and cross-block constructs on the full chapter path.
use crate::utf16::Utf16 as _;
use crate::{Block, Inline, source::byte_of};
use std::ops::Range;

pub(super) fn owned(block: &Block, raw: &str) -> bool {
    if (raw.contains('[') || raw.contains(":swatch{"))
        && block.text.spans.iter().any(|s| matches!(s.role, Inline::Object(..) | Inline::Link(_)))
    {
        controls(block, raw).is_some()
    } else {
        super::readings::owned(block, raw)
    }
}

fn ordinary(value: &str) -> bool {
    !value.contains(['[', ']', '{', '}', '|'])
}

fn controls(block: &Block, raw: &str) -> Option<()> {
    // Convert consecutive UTF-16 boundaries on the remaining tail.
    // Avoid a source map or repeated scans of the whole paragraph.
    let mut tail = raw;
    let mut units = 0;
    for (span, word) in block.text.runs() {
        let range = match &span.role {
            Inline::Object(..) => span.replacement.clone()?,
            Inline::Mark(name) if &**name == "tab" => span.replacement.clone()?,
            Inline::Link(href) => {
                let label = block.text.original_range(span.range.clone())?;
                let start = label.start.checked_sub(1)?;
                let end = label.end.checked_add(3 + href.utf16_len())?;
                start..end
            }
            // Never make a link nested in a reading local.
            Inline::Ruby(..) => return None,
            _ => continue,
        };
        let Range { start, end } = range;
        let (prefix, rest) = tail.split_at(byte_of(tail, start.checked_sub(units)?)?);
        if !ordinary(prefix) || (units == 0 && prefix.starts_with(':')) {
            return None;
        }
        let (token, rest) = rest.split_at(byte_of(rest, end.checked_sub(start)?)?);
        match &span.role {
            Inline::Link(href) => {
                // Nested syntax and reference-style destinations are
                // deliberately excluded. Compare the parser's own label
                // and destination without trying to resolve the URL.
                if !ordinary(word)
                    || !ordinary(href)
                    || href.contains(['(', ')'])
                    || token.strip_prefix('[')?.strip_prefix(word)?.strip_prefix("](")?.strip_suffix(')')? != &**href
                {
                    return None;
                }
            }
            Inline::Object(kind, label) if &**kind == "chip" => {
                let attrs = token.strip_prefix(":chip[")?.strip_prefix(&**label)?.strip_prefix(']')?;
                if !ordinary(label) || !attributes(attrs) {
                    return None;
                }
            }
            Inline::Object(kind, _) if &**kind == "swatch" => {
                if !attributes(token.strip_prefix(":swatch")?) {
                    return None;
                }
            }
            Inline::Mark(name) if &**name == "tab" => {
                if !attributes(token.strip_prefix(":tab")?) {
                    return None;
                }
            }
            _ => return None,
        }
        units = end;
        tail = rest;
    }
    ordinary(tail).then_some(())
}

fn attributes(source: &str) -> bool {
    source.is_empty() || source.strip_prefix('{').and_then(|v| v.strip_suffix('}')).is_some_and(ordinary)
}
