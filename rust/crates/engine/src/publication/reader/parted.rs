//! The words of a drawn line, cut for the reader.
use super::{N, opening::Piece};
use crate::{GlyphRun, Result, markup::Text, paragraph::Line, source::byte_of, utf16::Utf16 as _};
use std::borrow::Cow;
use std::fmt::Write;

/// The runs of a line, one for each run of the text. Words joined to a link
/// are shaped with it, so one run of glyphs can have the letters of both.
pub(super) fn parted<'a>(
    l: &Line,
    runs: Vec<&'a GlyphRun>,
    text: &Text,
    whole: impl Fn(&GlyphRun) -> bool,
) -> Vec<Cow<'a, GlyphRun>> {
    let mut out = Vec::with_capacity(runs.len());
    // Places in the line, in bytes and units, and what the units count from.
    let (mut byte, mut unit) = (0, 0);
    let first = l.plain.start.saturating_sub(usize::from(l.repeated_hyphen));
    for r in runs {
        unit += l.text.get(byte..r.text.start).map_or(0, |s| s.utf16_len());
        byte = byte.max(r.text.start);
        let end = (first + unit + l.text[r.text.clone()].utf16_len()).min(l.plain.end);
        let start = first + unit;
        // A run of a word joined to others names the first run of the word.
        let at = text.spans.partition_point(|s| s.range.end <= start);
        let spans = text.spans.get(at..).unwrap_or_default();
        let named = r.span.map(|j| j as usize);
        let exact = named.is_none_or(|j| j > at || j == at && spans.first().is_none_or(|s| s.range.end >= end));
        let glyphs = &l.glyphs[r.glyphs.clone()];
        // The words that the book makes, as those of an index, come from no
        // place of the manuscript.
        let made = |r: &GlyphRun| {
            byte_of(&text.value, start).is_some_and(|b| text.value[b..].starts_with(&l.text[r.text.clone()]))
        };
        let source = || glyphs.iter().min_by_key(|g| g.cluster).map(|g| g.source_start as usize);
        if exact
            || spans.is_empty()
            || r.chip.is_some()
            || r.equation.is_some()
            || whole(r)
            || (source() != text.original(start) && !(source() == Some(0) && made(r)))
        {
            out.push(Cow::Borrowed(r));
            continue;
        }
        let (mut from, mut unit) = (r.text.start, start);
        for (n, span) in spans.iter().enumerate() {
            let last = span.range.end >= end || n + 1 == spans.len();
            let to = if last {
                Some(r.text.end)
            } else {
                byte_of(&l.text[from..r.text.end], span.range.end - unit).map(|b| from + b)
            };
            let Some(to) = to else { break };
            let stop = if last { usize::MAX } else { span.range.end };
            if to > from {
                let mut part = r.clone();
                part.text = from..to;
                part.span = Some((at + n) as u32);
                let inside = glyphs
                    .iter()
                    .filter(|g| first + (g.cluster as usize) < stop && first + g.cluster_end as usize > unit);
                let (a, b) = inside.fold((f64::MAX, f64::MIN), |(a, b), g| (a.min(g.pen), b.max(g.pen + g.advance)));
                if a <= b {
                    (part.start, part.advance) = (a, b - a);
                }
                out.push(Cow::Owned(part));
            }
            if last {
                break;
            }
            (from, unit) = (to, span.range.end);
        }
    }
    out
}

// An aligned field has a physical origin even when the previous field
// uses another font. Preserve DOM order for selection and let the SVG
// supply the visible ink. Clip a detached opening to its own slice.
pub(super) fn field(out: &mut String, piece: &Piece<'_>, runs: &[Cow<'_, GlyphRun>], separator: bool) -> Result<()> {
    let b = piece.bounds;
    let origin = piece.line.origin();
    if let [run] = runs
        && run.chip.is_some()
        && let Some(ink) = run.ink
        && b.width > 0.
        && b.height > 0.
    {
        let area = ink.translate(origin);
        write!(
            out,
            r#"<span class="pt-object" style="position:absolute;left:{}%;top:{}%;width:{}%;height:{}%;">"#,
            N((area.x - b.x) * 100. / b.width),
            N((area.y - b.y) * 100. / b.height),
            N(area.width * 100. / b.width),
            N(area.height * 100. / b.height)
        )?;
        return Ok(());
    }
    if piece.line.line.writing.vertical() && b.height > 0. {
        let top = runs.iter().map(|r| origin.y + r.start).fold(b.bottom(), f64::min).max(b.y);
        let bottom = runs.iter().map(|r| origin.y + r.start + r.advance).fold(b.y, f64::max).min(b.bottom());
        write!(
            out,
            r#"<span class="pt-field" style="position:absolute;left:0;top:{}%;height:{}%;">"#,
            N((top - b.y) * 100. / b.height),
            N((bottom - top).max(0.) * 100. / b.height)
        )?;
        return Ok(());
    }
    let x = origin.x;
    let left = runs.iter().map(|r| x + r.start).fold(b.right(), f64::min).max(b.x);
    let right = runs.iter().map(|r| x + r.start + r.advance).fold(b.x, f64::max).min(b.right());
    let percent = |n: f64| N(n * 100. / b.width);
    // Keep the literal tab in the text, with no browser-defined advance.
    let tab = if separator { "tab-size:0;" } else { "" };
    write!(
        out,
        r#"<span class="pt-field" style="position:absolute;left:{}%;width:{}%;top:0;{tab}">"#,
        percent(left - b.x),
        percent((right - left).max(0.))
    )?;
    Ok(())
}
