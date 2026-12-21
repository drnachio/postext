//! Forced breaks in an authored part title. Keep source offsets in
//! UTF-16 for the design and the plain-text reading of the heading.
use super::{Text, text::Builder};
use std::borrow::Cow;
use unicode_script::{Script, UnicodeScript};

fn wide(c: char) -> bool {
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

/// Text runs with their local offset and, at a break, the two neighbours.
pub(crate) fn pieces(mut raw: &str, mut unit: usize, mut push: impl FnMut(&str, usize, Option<&str>)) {
    while let Some((head, tail)) = raw.split_once("\\\\") {
        let left = head.trim_end_matches([' ', '\t']);
        let right = tail.trim_start_matches([' ', '\t']);
        let gap = join(left.chars().next_back(), right.chars().next());
        push(left, unit, Some(gap));
        unit += head.encode_utf16().count() + 2 + tail.len() - right.len();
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
                b.plain(value, start + part.encode_utf16().count());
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
}
