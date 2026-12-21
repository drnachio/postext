//! Keep a pipe or bracket local only when the parser assigned its base
//! to this exact reading. Never infer a reading or its layout from raw
//! punctuation here. Unknown or nested syntax needs the document pass.
use crate::{Block, Inline};

pub(super) fn owned(block: &Block, raw: &str) -> bool {
    if raw.starts_with(':') && !raw.starts_with(":ruby[") {
        return false;
    }
    if !raw.starts_with('{') && !raw.contains(['[', ']', '|']) {
        return true;
    }

    // Consume the simple base of each annotated word in source order.
    // A group has one span. A paired word can have many. No allocation
    // or per-code-unit source table is needed.
    let mut bases = block.text.spans.iter().filter(|s| matches!(s.role, Inline::Ruby(..)));
    let mut tail = raw;
    let mut units = 0;
    while let Some(at) = tail.find(['{', '}', '[', ']', '|']) {
        let (prefix, token) = tail.split_at(at);
        let explicit = token.starts_with('[') && prefix.ends_with(":ruby");
        if !explicit && !token.starts_with('{') {
            return false;
        }
        let Some((body, rest)) = token[1..].split_once('}') else { return false };
        let pair = if explicit { body.split_once("]{") } else { body.split_once('|') };
        let Some((base, label)) = pair else { return false };
        if base.is_empty() || base.contains(['[', ']', '{', '|']) || label.contains(['[', ']', '{']) {
            return false;
        }
        let mut start = units + prefix.encode_utf16().count() + 1;
        let end = start + base.encode_utf16().count();
        while start < end {
            let Some(span) = bases.next() else { return false };
            let Some(range) = block.text.original_range(span.range.clone()) else { return false };
            if range.start != start || range.end > end || range.is_empty() {
                return false;
            }
            start = range.end;
        }
        units = end + body[base.len()..].encode_utf16().count() + 1;
        tail = rest;
    }
    bases.next().is_none()
}
