use super::super::{capitals, chip::upright};
use super::{Chip, Composer, InlineWord, Label, Part};
use crate::utf16::Utf16 as _;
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

// The label painter and the source view use the same UTF-16 indices.
// One-to-one case mapping can still change byte indices (e.g. dotless i).
// Rebase only the private word's runs, before it enters the reusable label.
fn preserve_spelling(line: &mut Arc<crate::Line>, text: &str) -> Result<()> {
    let line = Arc::make_mut(line);
    let runs = Arc::make_mut(&mut line.runs);
    if !text.is_ascii() {
        let map = line
            .text
            .char_indices()
            .map(|(i, _)| i)
            .chain([line.text.len()])
            .zip(text.char_indices().map(|(i, _)| i).chain([text.len()]))
            .collect::<Vec<_>>();
        let source =
            |at| map.binary_search_by_key(&at, |&(i, _)| i).map(|n| map[n].1).map_err(|_| Error::InvalidPosition);
        for run in runs.iter_mut() {
            run.text = source(run.text.start)?..source(run.text.end)?;
        }
    }
    for run in runs {
        run.small_caps = true;
    }
    line.text = Arc::from(text);
    Ok(())
}

pub(super) fn label(
    composer: &mut Composer,
    style: &ParagraphStyle,
    c: &InlineCodeStyle,
    raw: &str,
    marks: &crate::markup::Marks,
) -> Result<Label> {
    let (bold, italic) = (marks.bold, marks.italic);
    let caps = !style.uppercase && (style.small_caps || marks.small_caps);
    let size = c.size.pixels(style.text.size);
    if crate::style::extent(size) != Some(size) {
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
    let mut parts: Vec<Part> = vec![];
    let mut byte = 0;
    let mut at = 0;
    let mut add = |s: &str, body: bool, gap: bool, small: bool| -> Result<f64> {
        inner.text.size = if small { size * capitals::RATIO } else { size };
        if body {
            inner.text.same_family(&style.text);
        } else {
            inner.text.set_family(&c.family);
        }
        inner.text.weight = if !gap && (bold || c.bold) { style.text.bold_weight } else { style.text.weight };
        inner.text.italic = style.text.italic || (!gap && (italic || c.italic));
        inner.text.tracking = if gap { 0. } else { style.text.tracking };
        let painted = if small { capitals::cased(s) } else { std::borrow::Cow::Borrowed(s) };
        let Some(mut line) = composer.shaped_mark(&painted, &inner, 1e8, !gap)? else {
            return Err(Error::Layout("empty inline example".into()));
        };
        if small {
            preserve_spelling(&mut line, s)?;
        }
        if style.writing.vertical() {
            upright::stand(&mut line, crate::paragraph::cjk::region(style));
        }
        // The break cost uses the code face at full size. The painted
        // space inherits the previous word's face, emphasis and size.
        // Shape in that face so the glyph ID still belongs to the run.
        let width = line.advance;
        if gap
            && let Some(previous) = parts.last().and_then(|p| p.line.runs.last())
            && let Some(face) = composer.worker.fonts.get(previous.font)
            && line.runs.first().is_some_and(|r| {
                r.font != previous.font
                    || r.size != previous.size
                    || r.weight != previous.weight
                    || r.italic != previous.italic
            })
        {
            inner.text.family = face.descriptor().family.clone();
            inner.text.size = previous.size;
            inner.text.weight = previous.weight;
            inner.text.italic = previous.italic;
            line = composer
                .shaped_mark(s, &inner, 1e8, false)?
                .ok_or_else(|| Error::Layout("empty inline space".into()))?;
        }
        parts.push(Part { byte, at, line, width });
        at += s.utf16_len();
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
            let mut measure = |word: &str, small| {
                natural += add(word, body, false, small)?;
                Ok(())
            };
            if caps { capitals::groups(part, &mut measure) } else { measure(part, false) }
        })?;
        let len = s.utf16_len() as u32;
        let mut next = start + len;
        width += gap + (natural + edges);
        let join = if let Some(after) = iter.peek() {
            let space = &raw[word.end..after.start];
            let w = if space.is_empty() { 0. } else { add(space, false, true, false)? };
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
        rule: None,
        ink: c.color,
        readings: vec![],
        plain_swatch: false,
        named_swatch: false,
        picture: None,
        alt: None,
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
