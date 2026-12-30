//! Forced breaks in an authored part title. Keep source offsets in
//! UTF-16 for the design and the plain-text reading of the heading.
use super::{Text, text::Builder};
use crate::utf16::Utf16 as _;
use std::borrow::Cow;
use unicode_script::{Script, UnicodeScript};

pub(crate) fn wide(c: char) -> bool {
    matches!(c.script(), Script::Han | Script::Hiragana | Script::Katakana)
        || matches!(c, '\u{3000}'..='\u{303f}'|'\u{ff00}'..='\u{ffef}')
}

fn join(before: Option<char>, after: Option<char>) -> &'static str {
    let a = before.is_some_and(wide);
    let b = after.is_some_and(wide);
    let dash = |c| matches!(c, '—' | '―' | '…');
    if a && (b || after.is_some_and(dash)) || b && before.is_some_and(dash) {
        "\u{3000}"
    } else if a || b {
        ""
    } else {
        " "
    }
}

/// Keep the positions of title breaks for the page designer. In the
/// ordinary heading they occupy one UTF-16 unit, including at the seam
/// between a Latin word and a Japanese word. Parts use a different
/// convention at that seam.
pub(crate) fn continuous(text: &std::sync::Arc<str>) -> std::sync::Arc<str> {
    joined(text, true)
}

/// The title before a lettering transform, for outlines and document
/// metadata. Here the boundary between Han and Latin takes no space.
pub(crate) fn plain(text: &std::sync::Arc<str>) -> std::sync::Arc<str> {
    joined(text, false)
}

fn joined(text: &std::sync::Arc<str>, keep_width: bool) -> std::sync::Arc<str> {
    if !text.contains('\u{2028}') {
        return text.clone();
    }
    let mut value = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    let mut prior = None;
    while let Some(c) = chars.next() {
        let c = if c == '\u{2028}' {
            match join(prior, chars.peek().copied()) {
                "\u{3000}" => '\u{3000}',
                "" if !keep_width => continue,
                _ => ' ',
            }
        } else {
            c
        };
        value.push(c);
        prior = Some(c);
    }
    value.into()
}

/// Adjacent explicit breaks collapse into a single printable space.
/// The 1.x designer reinserts breaks only when the printed title has
/// the same length as the parsed title. Preserve the *original* map
/// on either side of a collapsed separator, including its final letter.
pub(crate) fn printable(text: &Text) -> Cow<'_, Text> {
    if !text.value.contains("\u{2028}\u{2028}")
        || text.spans.iter().any(|s| s.marks != Default::default() || !matches!(s.role, super::Inline::Text))
    {
        return Cow::Borrowed(text);
    }
    let mut displayed = String::with_capacity(text.value.len());
    let mut positions = Vec::with_capacity(text.units());
    let mut spans = Vec::with_capacity(text.spans.len());
    let mut previous_break = false;
    for (span, part) in text.runs() {
        let start = positions.len();
        let mut unit = span.range.start;
        for c in part.chars() {
            let end = unit + c.len_utf16();
            let hard = c == '\u{2028}';
            if !(hard && previous_break) {
                displayed.push(c);
                positions.extend((unit..end).map(|p| text.original(p).unwrap_or(p)));
            }
            previous_break = hard;
            unit = end;
        }
        if positions.len() != start {
            let mut s = span.clone();
            s.range = start..positions.len();
            spans.push(s);
        }
    }
    let mut out = text.clone();
    out.value = continuous(&displayed.into());
    out.spans = spans.into();
    out.units = positions.len();
    out.set_map(positions.into_iter());
    out.carry_boundaries(text);
    Cow::Owned(out)
}

/// The words of a title in a plain field, running title or reference.
/// The spaces around an omitted chip become a single space.
pub(crate) fn without_chips(text: &Text) -> Cow<'_, Text> {
    const CHIP: char = '\u{e1a0}';
    if !text.value.contains(CHIP) {
        return Cow::Borrowed(text);
    }
    let mut displayed = String::with_capacity(text.value.len());
    let mut positions = Vec::with_capacity(text.units());
    let mut spans = Vec::with_capacity(text.spans.len());
    let mut dropped = false;
    for (span, part) in text.runs() {
        let start = positions.len();
        let mut unit = span.range.start;
        for c in part.chars() {
            let end = unit + c.len_utf16();
            let again = dropped && c == ' ' && (displayed.is_empty() || displayed.ends_with(' '));
            if c == CHIP {
                dropped = true;
            } else if !again {
                dropped = false;
                displayed.push(c);
                positions.extend((unit..end).map(|p| text.original(p).unwrap_or(p)));
            }
            unit = end;
        }
        if positions.len() != start {
            let mut s = span.clone();
            s.range = start..positions.len();
            spans.push(s);
        }
    }
    let mut out = text.clone();
    out.value = displayed.into();
    out.spans = spans.into();
    out.units = positions.len();
    out.set_map(positions.into_iter());
    out.carry_boundaries(text);
    Cow::Owned(out)
}

/// Drop only delimiters at the outside of a title. Return the original
/// start so an opening pair never becomes a selectable title character.
pub(super) fn trimmed(mut raw: &str, mut at: usize) -> (&str, usize) {
    while let Some(rest) = raw.strip_prefix("\\\\") {
        let next = rest.trim_start_matches([' ', '\t']);
        at += raw.len() - next.len();
        raw = next;
    }
    while let Some(rest) = raw.strip_suffix("\\\\") {
        raw = rest.trim_end_matches([' ', '\t']);
    }
    (raw, at)
}

/// Text runs with their local offset and, at a break, the two neighbours.
pub(crate) fn pieces(mut raw: &str, mut unit: usize, mut push: impl FnMut(&str, usize, Option<&str>)) {
    while let Some((head, tail)) = raw.split_once("\\\\") {
        let left = head.trim_end_matches([' ', '\t']);
        let right = tail.trim_start_matches([' ', '\t']);
        let gap = join(left.chars().next_back(), right.chars().next());
        push(left, unit, Some(gap));
        unit += head.utf16_len() + 2 + tail.len() - right.len();
        raw = right;
    }
    push(raw, unit, None);
}

/// A running mark and the generated contents row use a single space.
pub(crate) fn running(raw: &str) -> Cow<'_, str> {
    if !raw.contains("\\\\") {
        return Cow::Borrowed(raw);
    }
    let mut value = String::with_capacity(raw.len());
    pieces(raw, 0, |part, _, gap| {
        value.push_str(part);
        if gap.is_some() {
            value.push(' ');
        }
    });
    Cow::Owned(value)
}

impl Text {
    pub(crate) fn part_title(raw: &str, at: usize) -> Self {
        if !raw.contains("\\\\") {
            return Self::plain(raw, at);
        }
        let mut b = Builder::new(raw.len());
        pieces(raw, at, |part, start, gap| {
            b.plain(part, start);
            if let Some(value) = gap {
                b.plain(value, start + part.utf16_len());
            }
        });
        b.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn plain_text_and_running_marks_keep_different_spacing() {
        let source = "𠀀  \\\\   岸\\\\1990\\\\west";
        let text = Text::part_title(source, 7);
        assert_eq!(&*text.value, "𠀀　岸1990 west");
        assert_eq!(text.original(3), Some(16));
        assert_eq!(text.original(4), Some(19));
        assert_eq!(text.original(9), Some(25));
        assert_eq!(running(source), "𠀀 岸 1990 west");
        assert_eq!(&*Text::part_title("川\\\\——序", 0).value, "川　——序");
        assert_eq!(&*Text::part_title("출발\\\\도착", 0).value, "출발 도착");
    }

    #[test]
    fn a_title_cut_in_lines_is_continuous_in_the_contents() {
        for (lines, row) in [("春\u{2028}曉", "春　曉"), ("River\u{2028}Song", "River Song")] {
            assert_eq!(&*Text::plain(lines, 0).contents_title(&[]).value, row);
        }
    }
}
