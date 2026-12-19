use super::ink::{Context, Ink, LineSpec, Piece};
use super::{Line, Widths};
use crate::{Alignment, Error, Result, Typesetter};
use postext_measure::rich::{NativeBreaks, RichParagraphMeasurer, RichParams, tokenize::is_breaking_space_u16};
use std::sync::Arc;

pub(super) fn set(
    worker: &mut Typesetter,
    rich: &mut RichParagraphMeasurer,
    ink: &mut Ink,
    ctx: &Context<'_>,
    widths: &Widths<'_>,
    lines: &mut Vec<Arc<Line>>,
) -> Result<Option<bool>> {
    let p = ctx.style;
    let input = ctx.input;
    let space = ctx.faces.space;
    let ragged = p.align != Alignment::Justify;
    let (preset, count, length) = p.kashida.unwrap_or_default();
    let options = RichParams {
        fonts: &ctx.faces.specs,
        face_reads_script_mask: 0,
        widths: &widths.sizes,
        indents: &widths.indents,
        uniform_from: Some((widths.sizes.len() - 1) as u32),
        avoid_hyphen_at_lines: widths.avoid,
        hyphen_dict: None,
        hyphen_left_min: 2,
        hyphen_right_min: 2,
        hyphen_min_word_len: 5,
        should_hyphenate: false,
        greedy: !p.optimal,
        ragged,
        base_rtl: p.rtl,
        arabic_numbers: p.text.language.starts_with("ar"),
        script_context_enabled: true,
        has_measure_lang: !p.text.shaping_language().is_empty(),
        own_pieces: !p.text.shaping_language().is_empty(),
        fallback_script: 0,
        slash_breaks: true,
        kashida_enabled: p.kashida.is_some() && !ragged,
        kashida_preset: preset,
        kashida_per_word: count,
        kashida_max_length_px: length,
        letter_spacing_px: p.text.tracking,
        word_spacing_px: p.text.word_spacing,
        normal_space_width: if ragged { 0.0 } else { space },
        space_width: space,
        max_stretch_ratio: if ragged { 1.0 } else { p.max_space },
        min_shrink_ratio: if ragged { 1.0 } else { p.min_space },
        runt_penalty: p.runt.0,
        runt_min_width: if p.runt.0 > 0.0 { p.runt.1 * space } else { 0.0 },
        runt_graded: p.runt.2,
        looseness: widths.looseness,
        tracking_per_char: if ragged { 0.0 } else { p.justify_tracking },
        ragged_stretch: if ragged { 3.0 * p.text.size } else { 0.0 },
        hyphenation_zone: p.zone,
        ladder_run: if p.ladder.1 > 0.0 { p.ladder.0 } else { 0 },
        ladder_demerits: p.ladder.1,
        last_word_demerits: p.last_word_cost,
        extra_hyphen_penalty: p.hyphen_cost,
    };
    let Some(measured) = rich.measure_native(
        &mut worker.registry,
        &mut worker.words,
        &input.units,
        &input.spans,
        &options,
        NativeBreaks {
            points: &input.breaks,
            fixed: &input.fixed,
            label: input.label.map(|(at, right)| (at, right, p.indent)),
            stacked: &input.stacked,
            separate_pieces: p.text.host_shaping
                && !p.rtl
                && ctx.text.spans.len() == 1
                && ctx
                    .text
                    .spans
                    .first()
                    .is_some_and(|s| s.marks == Default::default() && s.role == crate::Inline::Text),
        },
    ) else {
        return Ok(None);
    };
    let mut at = 0;
    let mut pieces: Vec<Piece> = Vec::new();
    for (i, line) in measured.lines.iter().enumerate() {
        pieces.clear();
        while at < input.units.len() && is_breaking_space_u16(input.units[at]) {
            at += 1
        }
        let segments = &measured.segments[line.seg_start..line.seg_start + line.seg_count];
        for (j, seg) in segments.iter().enumerate() {
            let hyphen = seg.text_in_out && j + 1 == segments.len() && line.hyphenated && !line.hard_hyphen;
            let k = seg.kashida_start as usize;
            let additions = &measured.kashida[k..k + seg.kashida_count as usize];
            if !seg.text_in_out {
                at = seg.text_start as usize
            }
            let length = (seg.text_len as usize)
                .checked_sub(additions.len() + usize::from(hyphen))
                .ok_or_else(|| Error::Layout("invalid generated segment".into()))?;
            let end = at + length;
            if end > input.units.len() {
                return Err(Error::Layout("segment outside input".into()));
            }
            let slot = if seg.is_space { 0 } else { seg.font_slot as usize };
            let level = seg.level | u8::from(seg.rtl);
            // The solver represents every *possible* split with adjacent
            // boxes. Rejoin unbroken parts before OpenType substitution.
            if let Some(last) = pieces.last_mut()
                && !last.space
                && !seg.is_space
                && last.slot == slot
                && last.level == level
                && last.units.end == at
                && last.kashida.is_empty()
                && additions.is_empty()
                && !input.spans.iter().any(|sp| sp.start as usize == at)
            {
                last.cuts.push((last.units.len(), last.width));
                last.units.end = end;
                last.width += seg.width;
                last.hyphen = hyphen;
            } else {
                let mut piece = Piece::new(at..end, slot, level, seg.is_space, seg.width);
                piece.hyphen = hyphen;
                piece.kashida = additions.to_vec();
                pieces.push(piece);
            }
            at = end;
        }
        if pieces.is_empty() {
            continue;
        }
        let width = widths.at(i).0;
        lines.push(ink.line(
            worker,
            ctx,
            LineSpec {
                pieces: &pieces,
                width,
                indent: line.indent,
                natural: line.content_width,
                ratio: line.space_ratio,
                tracking: line.letter_spacing,
                hyphenated: line.hyphenated,
                hard: line.hard_hyphen,
                last: line.is_last_line,
            },
        )?);
    }
    Ok(Some(measured.runt))
}
