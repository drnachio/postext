//! Compose a drop cap as a separate shaped line. Only the width of
//! the first body lines changes. Their carets remain in the manuscript.
mod parts;
mod place;
mod rules;
use crate::utf16::Utf16 as _;
use crate::{
    Alignment, Composer, Error, Initial, InitialNotice, Line, Measures, Opening, Paragraph, ParagraphStyle, Result,
    markup::Text,
};
use parts::Parts;
pub(super) use place::{findings, place};
use rules::Short;
pub(super) use rules::{Passage, Rule, resolve};
use std::{num::NonZeroU32, ops::Range, sync::Arc};

fn shape(worker: &mut Composer, text: &str, style: &ParagraphStyle) -> Result<Arc<Line>> {
    worker.mark(text, style, 1e7)?.ok_or(Error::InvalidPosition)
}
fn ascent(line: &Line, size: f64) -> f64 {
    line.runs
        .iter()
        .filter_map(|r| r.ink.map(|b| line.baseline - b.y))
        .filter(|y| *y > 0.)
        .reduce(f64::max)
        .unwrap_or(0.72 * size)
}
fn sample(worker: &mut Composer, text: &str, style: &ParagraphStyle) -> Result<f64> {
    let line = shape(worker, text, style)?;
    Ok(ascent(&line, style.text.size))
}
fn plain(style: &ParagraphStyle) -> ParagraphStyle {
    let mut s = style.clone();
    s.align = Alignment::Left;
    s.first_indent = 0.;
    s.indent = 0.;
    s.inset = 0.;
    s.end_inset = None;
    s.text.tracking = 0.;
    s.uppercase = false;
    s.small_caps = false;
    s.hyphenate = false;
    s.tighten = None;
    s
}
fn letter_style(base: &ParagraphStyle, rule: &Rule) -> ParagraphStyle {
    let mut s = base.clone();
    if let Some(f) = &rule.family {
        s.text.set_family(f);
    }
    if let Some(w) = rule.weight {
        s.text.weight = w;
    }
    if let Some(c) = rule.color {
        s.text.color = c;
    }
    s.text.italic = rule.italic;
    s.text.size = 100.;
    s.text.leading = 100.;
    s
}

// Project glyph ranges of the unwrapped string back to the original
// text before the letter and punctuation were separated.
fn address(line: &mut Line, text: &Text, range: Range<usize>) -> Result<()> {
    let mut source = text.original_range(range.clone()).ok_or(Error::InvalidPosition)?;
    if range.start == 0 {
        source.start = 0;
    }
    for g in Arc::make_mut(&mut line.glyphs) {
        let start = range.start + g.source_start as usize;
        let end = range.start + g.source_end as usize;
        let r = text.original_range(start..end).ok_or(Error::InvalidPosition)?;
        g.source_start = r.start as u32;
        g.source_end = r.end as u32;
    }
    for run in Arc::make_mut(&mut line.runs) {
        let start = range.start + line.text[..run.text.start].utf16_len();
        let index = text.spans.partition_point(|s| s.range.end <= start);
        if let Some(span) = text.spans.get(index) {
            run.span = Some(index as u32);
            if let crate::Inline::Link(url) = &span.role {
                run.link_span = NonZeroU32::new(index as u32 + 1);
                run.linked = crate::style::links::authored(url);
            }
        }
    }
    line.source = source;
    line.plain = range;
    line.measure = line.advance;
    line.alignment = 0.;
    Ok(())
}

/// The first setting of a block, which its record keeps.
pub(super) fn first(
    worker: &mut Composer,
    text: &Text,
    length: usize,
    style: &ParagraphStyle,
    measures: &Measures<'_>,
    rule: Option<&Rule>,
) -> Result<Paragraph> {
    match rule {
        None => worker.text(text, length, style, measures),
        rule => set(worker, text, length, style, measures, rule),
    }
}

pub(super) fn set(
    worker: &mut Composer,
    text: &Text,
    length: usize,
    style: &ParagraphStyle,
    measures: &Measures<'_>,
    rule: Option<&Rule>,
) -> Result<Paragraph> {
    let Some(rule) = rule else { return worker.again(text, length, style, measures) };
    let decline = |worker: &mut Composer, notice: InitialNotice| -> Result<Paragraph> {
        let mut p = worker.again(text, length, style, measures)?;
        p.opening = Some(Arc::new(Opening { initial: None, notice: Some(notice) }));
        Ok(p)
    };
    if rule.boxed {
        return decline(worker, InitialNotice::InBox);
    }
    if style.writing.vertical() {
        return decline(worker, InitialNotice::VerticalText);
    }
    let parts = match Parts::from(text, rule) {
        Ok(v) => v,
        Err(why) => return decline(worker, why),
    };
    if rule.lines > 1_000_000 {
        return Err(Error::Limit("initial lines"));
    }
    let body = plain(style);
    let mut cap = letter_style(&body, rule);
    let regular = sample(worker, parts.sample, &body)?;
    let ratio = if rule.size.is_none() { sample(worker, parts.sample, &cap)? / 100. } else { 1. };
    let space = if parts.space { shape(worker, " ", &body)?.advance } else { 0. };
    let gap = style.text.leading;
    let (mut lines, mut sink) = (rule.lines, rule.sink);
    let mut note = None;
    let mut words = rule.lead.and_then(|l| l.words);
    let mut hanging = if let Some(raw) = parts.hanging {
        let mut a = shape(worker, raw, &body)?;
        address(Arc::make_mut(&mut a), text, 0..parts.plain.start)?;
        Some(a)
    } else {
        None
    };
    loop {
        let target = regular + (lines - 1) as f64 * gap;
        let size = rule.size.unwrap_or(target / ratio);
        if !size.is_finite() || size <= 0. || size > 1e8 {
            return Err(Error::Limit("initial size"));
        }
        cap.text.size = size;
        cap.text.leading = size;
        let mut letter = shape(worker, parts.text, &cap)?;
        let height = if parts.text == parts.sample {
            ascent(&letter, size)
        } else if rule.size.is_some() {
            sample(worker, parts.sample, &cap)?
        } else {
            ratio * size
        };
        let rise = (height - (sink - 1) as f64 * gap - regular).max(0.);
        let room = letter.advance + rule.gap;
        let mut indents = Vec::with_capacity((sink + 1).max(measures.indents.len()));
        let mut inset = 0.;
        for i in 0..(sink + 1).max(measures.indents.len()) {
            let base = measures.indents.get(i.min(measures.indents.len().saturating_sub(1))).copied();
            let extra = base.map_or(0., |before| before - if i == 0 { style.first_indent } else { style.indent });
            if i == 0 {
                inset = extra;
            }
            indents.push(if i < sink {
                extra + room + if i == 0 { space } else { 0. }
            } else {
                base.unwrap_or(style.indent)
            });
        }
        let widths = Measures {
            widths: measures.widths,
            indents: &indents,
            avoid_hyphens: measures.avoid_hyphens,
            looseness: measures.looseness,
            whole_words: measures.whole_words,
        };
        let lead = rule.lead.and_then(|l| words.map(|n| (n, l.small, l.upper)));
        let (stripped, indices) = text.beside_initial(parts.removed.clone(), lead)?;
        let mut p = worker.again(&stripped, length, style, &widths)?;
        let Some(first) = p.lines.first() else { return decline(worker, InitialNotice::EmptyBody) };
        if rule.lead.is_some() && words.is_none() {
            let hyphen = usize::from(first.hyphenated && p.lines.len() > 1);
            words = Some(first.text.split_whitespace().count().saturating_sub(hyphen).max(1));
            continue;
        }
        if p.lines.len() < sink && note.is_none() {
            match rule.short {
                Short::Skip => return decline(worker, InitialNotice::Skip),
                Short::Shrink => {
                    lines = p.lines.len();
                    sink = sink.min(lines);
                    note = Some(InitialNotice::Shrink(lines));
                    continue;
                }
                Short::Reserve => note = Some(InitialNotice::Reserve),
            }
        }
        let l = Arc::make_mut(&mut letter);
        address(l, text, parts.plain.clone())?;
        l.offset = style.inset + inset;
        if let Some(h) = hanging.as_mut() {
            let h = Arc::make_mut(h);
            h.offset = l.offset - h.advance;
        }
        let exchange_plain = parts.removed.start..parts.plain.end;
        let mut exchange_source = text.original_range(exchange_plain.clone()).ok_or(Error::InvalidPosition)?;
        if exchange_plain.start == 0 {
            exchange_source.start = 0;
        }
        let original = |n: usize| if n < parts.removed.start { n } else { n + parts.removed.len() };
        let remap = indices.iter().enumerate().any(|(i, &source)| i != source);
        for (i, line) in Arc::make_mut(&mut p.lines).iter_mut().enumerate() {
            let body = Arc::make_mut(line);
            if i == 0 && parts.removed.start == 0 {
                body.source.start = text.original(parts.removed.end).ok_or(Error::InvalidPosition)?;
            }
            body.plain = original(body.plain.start)..original(body.plain.end);
            body.map_inline_offsets(original);
            if remap {
                for run in Arc::make_mut(&mut body.runs) {
                    if let Some(n) = &mut run.span {
                        *n = *indices.get(*n as usize).ok_or(Error::InvalidPosition)? as u32;
                    }
                    if let Some(n) = run.link_span {
                        let index = *indices.get(n.get() as usize - 1).ok_or(Error::InvalidPosition)?;
                        run.link_span = NonZeroU32::new(index as u32 + 1);
                    }
                }
            }
        }
        let initial = Initial {
            letter,
            unavailable_family: worker
                .fonts()
                .select(&cap.text.family, cap.text.weight, cap.text.italic)
                .is_none()
                .then(|| cap.text.family.clone()),
            hanging,
            lines,
            sink,
            reserve: if rule.short == Short::Reserve { sink } else { 0 },
            rise,
            room,
            word: parts.word.into(),
            word_rest: parts.rest,
            exchange_source,
            exchange_plain,
        };
        p.depth = p.depth.max(initial.reserve as f64 * gap) + rise;
        p.opening = Some(Arc::new(Opening { initial: Some(initial), notice: note }));
        return Ok(p);
    }
}
