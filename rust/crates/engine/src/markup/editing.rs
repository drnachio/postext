//! The spaces and blank lines of an editing view (#1788). The print parser
//! still decides which characters are markup. Read the gaps in its source
//! map so that spaces in syntax, indentation or a fenced block stay there.
use super::{At, Block, BlockKind};
use crate::Offset;
use postext_parse::edges::is_blank_line;
use std::sync::Arc;

/// Restore spaces on the original source axes, after resolving rewrites.
/// Keep the script index aligned when inserting an empty paragraph.
pub(super) fn restore<T>(text: &str, body: Offset, blocks: &mut Vec<At>, comics: &mut [(usize, T)], breaks: bool) {
    for (at, block) in blocks.iter_mut() {
        let end = at.utf8 + block.length.utf8;
        let bank = matches!(&block.kind, BlockKind::Directive(name) if &**name == "bank");
        if !bank
            && !matches!(
                block.kind,
                BlockKind::Paragraph | BlockKind::Quote | BlockKind::Heading(_) | BlockKind::ListItem(..)
            )
        {
            continue;
        }
        let Some(mut raw) = text.get(at.utf8..end) else { continue };
        // One space separates the attributes from the title. All other
        // spaces before the opening brace belong to the title (#1856).
        if matches!(block.kind, BlockKind::Heading(_)) {
            let tail = &text[end..];
            let after = tail.trim_start_matches(' ');
            let spaces = tail.len() - after.len();
            let kept = spaces.saturating_sub(usize::from(after.starts_with('{')));
            if kept > 0 && (after.starts_with(['{', '\n', '\r']) || after.is_empty()) {
                raw = &text[at.utf8..end + kept];
                block.length = Offset::len_of(raw);
            }
        }
        let raw = if bank { raw.strip_suffix(']').unwrap_or(raw) } else { raw };
        let mut raw = raw;
        let mut last = None;
        if breaks && !block.verse && !bank {
            let trimmed = raw.trim_end_matches([' ', '\t']);
            let count = trimmed.len() - trimmed.trim_end_matches('\\').len();
            if count > 0 {
                let more = &text[at.utf8 + raw.len()..];
                let newline = if more.starts_with("\r\n") { 2 } else { usize::from(more.starts_with(['\n', '\r'])) };
                // Two backslashes also open a line at the end of the source.
                // A single space after them separates the next word.
                let double = count.is_multiple_of(2);
                if newline > 0 || double {
                    let marker = Offset::len_of(trimmed).utf16 - if double { 2 } else { 1 };
                    let mut after = Offset::len_of(raw).utf16 + newline;
                    if double && raw.len() > trimmed.len() + 1 {
                        after = marker + 3;
                    } else if newline > 0 {
                        let next = more[newline..].split(['\r', '\n']).next().unwrap_or_default();
                        let used = if is_blank_line(next) { next.len() } else { 0 };
                        raw = &text[at.utf8..at.utf8 + raw.len() + newline + used];
                        block.length = Offset::len_of(raw);
                    }
                    last = Some((marker, after));
                } else {
                    raw = trimmed;
                }
            }
        }
        if last.is_some()
            || raw.contains("\\\n")
            || raw.contains("\\\r")
            || raw.starts_with([' ', '\u{3000}'])
            || raw.ends_with([' ', '\u{3000}'])
            || raw.contains("  ")
            || raw.contains(" \n")
            || raw.contains(" \r")
            || raw.contains(" \\")
        {
            keep_spaces(block, raw, last);
            block.text.editing = true;
        }
        block.text.editing |= bank;
    }
    let mut at = body;
    let mut lines = text[body.utf8..].split('\n').peekable();
    let mut candidate = true;
    let mut index = 0;
    let mut covered = body.utf8;
    let mut empty = Vec::new();
    while let Some(line) = lines.next() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        let blank = is_blank_line(line);
        if blank && candidate && lines.peek().is_none_or(|next| is_blank_line(next)) {
            while let Some((pos, item)) = blocks.get(index).filter(|(pos, _)| pos.utf8 <= at.utf8) {
                covered = covered.max(pos.utf8 + item.length.utf8);
                index += 1;
            }
            if covered <= at.utf8 {
                let mut block = Block::new(BlockKind::Paragraph, Offset::len_of(line));
                let mut spaces = super::text::Builder::new(line.len());
                for (n, c) in line.encode_utf16().enumerate() {
                    match c {
                        32 => spaces.plain(" ", n),
                        0x3000 => spaces.plain("\u{3000}", n),
                        _ => (),
                    }
                }
                block.text = spaces.finish();
                block.text.editing = true;
                empty.push((at, block));
            }
        }
        candidate = blank && !candidate;
        at = at + Offset::len_of(line);
        if text[at.utf8..].starts_with('\r') {
            at = at + Offset { utf8: 1, utf16: 1 };
        }
        at = at + Offset { utf8: 1, utf16: 1 };
    }
    if empty.is_empty() {
        return;
    }
    for (i, _) in comics {
        *i += empty.partition_point(|(at, _)| at.utf8 < blocks[*i].0.utf8);
    }
    let mut merged = Vec::with_capacity(empty.len() + blocks.len());
    let mut extras = empty.into_iter().peekable();
    for entry in blocks.drain(..) {
        while let Some(next) = extras.next_if(|(at, _)| at.utf8 < entry.0.utf8) {
            merged.push(next);
        }
        merged.push(entry);
    }
    merged.extend(extras);
    *blocks = merged;
}

fn keep_spaces(block: &mut Block, raw: &str, last: Option<(usize, usize)>) {
    let source: Vec<_> = raw.encode_utf16().collect();
    let old = &block.text;
    let first = old.original(0).unwrap_or_default().min(source.len());
    let blank = |c: &u16| matches!(c, 32 | 0x3000);
    let mut prefix = first;
    while prefix > 0 && blank(&source[prefix - 1]) {
        prefix -= 1;
    }
    if block.verse {
        prefix = first;
    } else if block.kind == BlockKind::Paragraph && block.footnote.is_none() {
        prefix = 0;
    } else if matches!(block.kind, BlockKind::Heading(_)) {
        let hashes = source.iter().take_while(|&&u| u == 35).count();
        prefix = (hashes + 1).min(first);
    } else if prefix != 0 && !matches!(block.kind, BlockKind::Paragraph) {
        prefix = (prefix + 1).min(first);
    } else if prefix != 0 {
        prefix = first;
    }
    let mut output = String::with_capacity(raw.len());
    let mut map = Vec::with_capacity(raw.len());
    let mut boundaries = Vec::with_capacity(old.units() + 1);
    let spaces = |from: usize, to: usize, output: &mut String, map: &mut Vec<usize>| {
        for (i, &unit) in source.iter().enumerate().take(to).skip(from).take_while(|(_, c)| blank(c)) {
            output.push(if unit == 32 { ' ' } else { '\u{3000}' });
            map.push(i);
        }
    };
    spaces(prefix, first, &mut output, &mut map);
    let mut unit = 0;
    let mut previous = first;
    let mut prev = None;
    for c in old.value.chars() {
        let at = old.original(unit).unwrap_or(previous);
        if previous < at && at <= source.len() {
            if !block.verse && prev == Some(' ') && previous != 0 && source[previous - 1] == 32 {
                // A lone space before a soft return and the return itself
                // are two editable spaces. Indentation of the next line
                // does not belong to either of them.
                let lf = previous + usize::from(source[previous] == 13);
                if lf < at && source[lf] == 10 {
                    output.push(' ');
                    map.push(lf);
                } else {
                    spaces(previous, at, &mut output, &mut map);
                }
            } else if matches!(c, '\n' | '\u{2028}') {
                spaces(previous, at, &mut output, &mut map);
            }
            if prev == Some('\u{2028}') && previous != 0 && source[previous - 1] == 92 {
                // Empty forced lines can be consecutive. The print parser
                // joins them. Only explicit breaks preserve indentation.
                let mut from = previous;
                while let Some(nl) = source[from..at].iter().position(|&u| u == 10) {
                    let start = from + nl + 1;
                    spaces(start, at, &mut output, &mut map);
                    let end = start + source[start..at].iter().take_while(|c| blank(c)).count();
                    if end == at || source[end] != 92 || !source[end..at].contains(&10) {
                        break;
                    }
                    output.push('\u{2028}');
                    map.push(end);
                    from = end + 1;
                }
            }
        }
        if let Some((marker, after)) = last
            && at >= marker
            && matches!(c, '\\' | '\u{2028}')
        {
            boundaries.resize(old.units(), map.len());
            output.push('\u{2028}');
            map.push(marker);
            spaces(after, source.len(), &mut output, &mut map);
            break;
        }
        output.push(c);
        for n in 0..c.len_utf16() {
            boundaries.push(map.len());
            map.push(at + n);
        }
        previous = at + c.len_utf16();
        unit += c.len_utf16();
        prev = Some(c);
    }
    if last.is_none() && !old.value.is_empty() {
        let end = if block.verse {
            previous + source.get(previous..).unwrap_or_default().iter().take_while(|&&c| c != 10 && c != 13).count()
        } else {
            source.len()
        };
        let mut start = end.min(source.len());
        while start > previous && blank(&source[start - 1]) {
            start -= 1;
        }
        spaces(start, end, &mut output, &mut map);
    }
    if output == *old.value && last.is_none() {
        return;
    }
    boundaries.push(map.len());
    boundaries[0] = 0;
    let mut text = old.clone();
    text.units = map.len();
    text.value = output.into();
    for span in Arc::make_mut(&mut text.spans) {
        span.range = boundaries[span.range.start]..boundaries[span.range.end];
    }
    if text.spans.iter().any(|s| s.range.is_empty()) {
        text.spans = text.spans.iter().filter(|s| !s.range.is_empty()).cloned().collect();
    }
    text.set_map(map.into_iter());
    text.carry_boundaries(old);
    block.text = text;
}
