use super::{Chip, Composer, InlineWord, Label, Part};
use crate::{Alignment, Color, Error, InlineBoxKind, InlineCodeStyle, ParagraphStyle, Result, WritingMode};
use std::ops::Range;
use std::sync::Arc;
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};
use unicode_script::{Script, UnicodeScript};

// Byte intervals of indivisible words. Interior spaces are fixed joins.
// Opening and closing spaces stay inside the first and last boxes.
fn words(raw: &str) -> Vec<Range<usize>> {
    use GeneralCategoryGroup::{Letter, Number};
    let mut result = vec![];
    let mut at = 0;
    let end = raw.trim_end().len();
    let mut previous_letter_or_number = false;
    let mut chars = raw.char_indices().peekable();
    let mut leading = true;
    while let Some((i, c)) = chars.next() {
        if i >= end {
            break;
        }
        if leading && c.is_whitespace() {
            continue;
        }
        leading = false;
        if c == ' ' {
            result.push(at..i);
            while chars.next_if(|&(_, v)| v == ' ').is_some() {}
            at = chars.peek().map_or(end, |v| v.0);
        } else if c == '-'
            && previous_letter_or_number
            && chars.peek().is_some_and(|(_, v)| v.general_category_group() == Letter)
        {
            result.push(at..i + 1);
            at = i + 1;
        }
        previous_letter_or_number = matches!(c.general_category_group(), Letter | Number);
    }
    result.push(at..raw.len());
    result
}

fn text_face(c: char) -> bool {
    matches!(c,'\u{3000}'..='\u{303f}'|'\u{ff00}'..='\u{ffef}')
        || matches!(
            c.script(),
            Script::Arabic
                | Script::Hebrew
                | Script::Syriac
                | Script::Thaana
                | Script::Han
                | Script::Hiragana
                | Script::Katakana
                | Script::Hangul
                | Script::Bopomofo
        )
}

fn split_faces(mut s: &str, other: bool, mut set: impl FnMut(&str, bool) -> Result<()>) -> Result<()> {
    if !other || s.is_ascii() {
        return set(s, false);
    }
    while let Some(c) = s.chars().next() {
        let body = text_face(c);
        let end = s
            .find(|v: char| v.general_category_group() != GeneralCategoryGroup::Mark && text_face(v) != body)
            .unwrap_or(s.len());
        set(&s[..end], body)?;
        s = &s[end..];
    }
    Ok(())
}

pub(super) fn label(
    composer: &mut Composer,
    style: &ParagraphStyle,
    c: &InlineCodeStyle,
    raw: &str,
    bold: bool,
    italic: bool,
) -> Result<Label> {
    let size = c.size.pixels(style.text.size);
    if !(0.01..=1e6).contains(&size) {
        return Err(Error::Limit("inline code size"));
    }
    let border = c.border.pixels(size);
    let padding = c.padding_x.pixels(size);
    let y = c.padding_y.pixels(size) + border;
    let edges = 2. * (padding + border);
    let mut inner = style.clone();
    inner.text.size = size;
    inner.text.leading = size;
    inner.text.word_spacing = 0.;
    inner.writing = WritingMode::Horizontal;
    inner.align = Alignment::Left;
    inner.small_caps = false;
    inner.uppercase = false;
    inner.rtl = false;
    inner.hyphenate = false;
    inner.indent = 0.;
    inner.first_indent = 0.;
    inner.inset = 0.;
    inner.end_inset = None;
    inner.inline_code = None;
    let color = c.color.unwrap_or(if bold {
        style.text.bold_color
    } else if italic {
        style.text.italic_color
    } else {
        style.text.color
    });
    inner.text.color = color;
    inner.text.bold_color = color;
    inner.text.italic_color = color;
    let mut shaped = vec![];
    let mut parts = vec![];
    let mut byte = 0;
    let mut at = 0;
    let mut add = |s: &str, body: bool, gap: bool| -> Result<f64> {
        inner.text.family = if body { style.text.family.clone() } else { c.family.clone() };
        inner.text.weight = if !gap && (bold || c.bold) { style.text.bold_weight } else { style.text.weight };
        inner.text.italic = style.text.italic || (!gap && (italic || c.italic));
        inner.text.tracking = if gap { 0. } else { style.text.tracking };
        let Some(line) = composer.shaped_mark(s, &inner, 1e8, !gap)? else {
            return Err(Error::Layout("empty inline example".into()));
        };
        let width = line.advance;
        parts.push(Part { byte, at, line });
        at += s.encode_utf16().count();
        byte += s.len();
        Ok(width)
    };
    // Accumulate in the same order as the line solver, including
    // negative joins, so reuse preserves the exact measured width.
    let mut width = 0.;
    let mut gap = 0.;
    let mut start = 0;
    let mut iter = words(raw).into_iter().peekable();
    while let Some(word) = iter.next() {
        let s = &raw[word.clone()];
        let mut natural = 0.;
        split_faces(s, c.text_face, |part, body| {
            natural += add(part, body, false)?;
            Ok(())
        })?;
        let len = s.encode_utf16().count() as u32;
        let mut next = start + len;
        width += gap + (natural + edges);
        let join = if let Some(after) = iter.peek() {
            let space = &raw[word.end..after.start];
            let w = if space.is_empty() { 0. } else { add(space, false, true)? };
            next += space.len() as u32;
            gap = w - edges;
            Some(gap)
        } else {
            None
        };
        shaped.push(InlineWord { start, len, width: natural + edges, join });
        start = next;
    }
    let ascent = size * 0.8 + y;
    let descent = size * 0.25 + y;
    let frame = Chip {
        kind: InlineBoxKind::Label,
        style: Arc::from(crate::style::listing::FRAME),
        attrs: Default::default(),
        field: None,
        label: None,
        size,
        width,
        ascent,
        descent,
        left: 0.,
        right: 0.,
        padding,
        border,
        radius: c.radius.pixels(size).min((ascent + descent) * 0.5),
        background: c.background,
        stroke: if border > 0. { c.stroke } else { Color::CLEAR },
        gap: 0.,
        paths: Default::default(),
        plain_swatch: false,
        named_swatch: false,
    };
    Ok(Label { parts, words: shaped, frame: super::border(frame, width) })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn edges_and_hyphens() {
        for (s, expected) in [
            (" echo  --watch ", vec![" echo", "--watch "]),
            ("v2-beta--rc -x", vec!["v2-", "beta--rc", "-x"]),
            ("p-2 東京-注", vec!["p-2", "東京-", "注"]),
            ("é-à", vec!["é-", "à"]),
            ("   ", vec!["   "]),
        ] {
            assert_eq!(words(s).into_iter().map(|r| &s[r]).collect::<Vec<_>>(), expected)
        }
    }
}
